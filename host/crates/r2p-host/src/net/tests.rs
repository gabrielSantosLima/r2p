use std::sync::Arc;
use std::time::{Duration, Instant};

use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use p256::pkcs8::EncodePublicKey;
use r2p_core::gamepad::GamepadState;
use r2p_core::pairing::{self, PairingTranscript, ProofRole};
use r2p_core::session::PermissionKind;
use r2p_gamepad_windows::{GamepadBackend, GamepadEvent, GamepadStatus};
use r2p_protocol::v1 as proto;
use rustls::RootCertStore;
use rustls::pki_types::{CertificateDer, ServerName};
use sha2::{Digest, Sha256};
use tempfile::TempDir;
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

use super::framing::{read_frame, write_frame};
use super::server::{
    HostCommand, ServerConfig, ServerHandle, ServerShared, ServerUiState, run_server_with,
};

struct TestServer {
    handle: ServerHandle,
    _dir: TempDir,
    port: u16,
    cert_der: Vec<u8>,
}

impl TestServer {
    fn snapshot(&self) -> ServerUiState {
        self.handle.snapshot()
    }

    fn send(&self, command: HostCommand) {
        self.handle.send(command);
    }
}

async fn spawn_server(heartbeat_ms: u32, timeout_ms: u64) -> TestServer {
    spawn_server_inner(heartbeat_ms, timeout_ms, None).await.0
}

async fn spawn_server_inner(
    heartbeat_ms: u32,
    timeout_ms: u64,
    gamepad: Option<Box<dyn GamepadBackend>>,
) -> (TestServer, Option<mpsc::UnboundedSender<GamepadEvent>>) {
    let dir = tempfile::tempdir().expect("temp dir");
    let identity_dir = dir.path().join("identity");
    let shared = Arc::new(ServerShared::for_test(None));
    let (commands, command_rx) = mpsc::unbounded_channel();
    let config = ServerConfig {
        host_name: "Test Host".to_owned(),
        listen_port: 0,
        identity_dir: identity_dir.clone(),
        trust_path: dir.path().join("trusted_devices.json"),
        heartbeat_interval_ms: heartbeat_ms,
        client_timeout_ms: timeout_ms,
        enable_mdns: false,
    };
    let (ready_tx, ready_rx) = oneshot::channel();
    let shared_clone = Arc::clone(&shared);
    let (event_tx, event_rx) = if gamepad.is_some() {
        let (tx, rx) = mpsc::unbounded_channel();
        (Some(tx), Some(rx))
    } else {
        (None, None)
    };
    tokio::spawn(async move {
        let _ = run_server_with(
            config,
            shared_clone,
            command_rx,
            Some(ready_tx),
            gamepad,
            event_rx,
        )
        .await;
    });
    let port = ready_rx
        .await
        .expect("ready channel")
        .expect("server should bind");
    let cert_der = std::fs::read(identity_dir.join("cert.der")).expect("cert file");
    (
        TestServer {
            handle: ServerHandle { commands, shared },
            _dir: dir,
            port,
            cert_der,
        },
        event_tx,
    )
}

#[derive(Default)]
struct FakeGamepad {
    ensures: std::sync::Mutex<Vec<u8>>,
    resets: std::sync::Mutex<Vec<u8>>,
    removed: std::sync::Mutex<Vec<u8>>,
    states: std::sync::Mutex<Vec<(u8, GamepadState)>>,
    restarts: std::sync::Mutex<u32>,
}

impl FakeGamepad {
    fn ensures(&self) -> Vec<u8> {
        self.ensures.lock().expect("ensures").clone()
    }
    fn resets(&self) -> Vec<u8> {
        self.resets.lock().expect("resets").clone()
    }
    fn removed(&self) -> Vec<u8> {
        self.removed.lock().expect("removed").clone()
    }
    fn last_state(&self) -> Option<(u8, GamepadState)> {
        self.states.lock().expect("states").last().copied()
    }
}

impl GamepadBackend for FakeGamepad {
    fn ensure_slot(&self, slot: u8) {
        self.ensures.lock().expect("ensures").push(slot);
    }
    fn submit(&self, slot: u8, state: GamepadState) {
        self.states.lock().expect("states").push((slot, state));
    }
    fn reset(&self, slot: u8) {
        self.resets.lock().expect("resets").push(slot);
    }
    fn remove_slot(&self, slot: u8) {
        self.removed.lock().expect("removed").push(slot);
    }
    fn restart(&self) {
        *self.restarts.lock().expect("restarts") += 1;
    }
    fn install_service(&self) {}
    fn status(&self) -> GamepadStatus {
        GamepadStatus {
            helper_running: !self.ensures().is_empty()
                && self.removed().len() < self.ensures().len(),
            physical_mask: 0,
            controllers: self.ensures(),
            error: None,
            ..Default::default()
        }
    }
}

struct SharedFakeGamepad(Arc<FakeGamepad>);

impl GamepadBackend for SharedFakeGamepad {
    fn ensure_slot(&self, slot: u8) {
        self.0.ensure_slot(slot);
    }
    fn submit(&self, slot: u8, state: GamepadState) {
        self.0.submit(slot, state);
    }
    fn reset(&self, slot: u8) {
        self.0.reset(slot);
    }
    fn remove_slot(&self, slot: u8) {
        self.0.remove_slot(slot);
    }
    fn restart(&self) {
        self.0.restart();
    }
    fn install_service(&self) {
        self.0.install_service();
    }
    fn status(&self) -> GamepadStatus {
        self.0.status()
    }
}

#[allow(deprecated)] // ring provider keeps test builds lightweight.
async fn tls_connect(server: &TestServer) -> TlsStream<TcpStream> {
    let mut roots = RootCertStore::empty();
    roots
        .add(CertificateDer::from(server.cert_der.clone()))
        .expect("add root cert");
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("tls versions")
        .with_root_certificates(roots)
        .with_no_client_auth();
    let connector = TlsConnector::from(Arc::new(config));
    let tcp = TcpStream::connect(("127.0.0.1", server.port))
        .await
        .expect("tcp connect");
    let server_name = ServerName::try_from("r2p-host").expect("server name");
    connector
        .connect(server_name, tcp)
        .await
        .expect("tls connect")
}

fn random_bytes(len: usize) -> Vec<u8> {
    use rand::RngCore;

    let mut bytes = vec![0u8; len];
    rand::rng().fill_bytes(&mut bytes);
    bytes
}

fn cert_fingerprint(cert_der: &[u8]) -> [u8; 32] {
    let digest = Sha256::digest(cert_der);
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

fn generate_client_key() -> (SigningKey, Vec<u8>) {
    loop {
        let bytes = random_bytes(32);
        if let Ok(key) = SigningKey::from_slice(&bytes) {
            let public = key
                .verifying_key()
                .to_public_key_der()
                .expect("public key der")
                .as_bytes()
                .to_vec();
            return (key, public);
        }
    }
}

fn wrap(message: proto::control_envelope::Message) -> proto::ControlEnvelope {
    proto::ControlEnvelope {
        message: Some(message),
    }
}

fn device_info(device_id: &str, display_name: &str) -> proto::DeviceInfo {
    proto::DeviceInfo {
        device_id: device_id.to_owned(),
        display_name: display_name.to_owned(),
        platform: "android".to_owned(),
        app_version: "0.1.0".to_owned(),
        protocol_version: Some(r2p_protocol::protocol_version()),
    }
}

fn capabilities() -> proto::Capabilities {
    proto::Capabilities {
        screen_stream: false,
        audio_stream: false,
        gamepad: false,
        max_gamepad_slots: 0,
        video_codecs: Vec::new(),
        audio_codecs: Vec::new(),
    }
}

async fn read_env(stream: &mut TlsStream<TcpStream>) -> proto::ControlEnvelope {
    tokio::time::timeout(Duration::from_secs(3), read_frame(stream))
        .await
        .expect("frame timeout")
        .expect("frame io")
        .expect("frame present")
}

async fn wait_for<F>(mut predicate: F) -> bool
where
    F: FnMut() -> bool,
{
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if predicate() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    false
}

async fn wait_for_pin(server: &TestServer) -> String {
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if let Some(pending) = server.snapshot().pending_pairing {
            return pending.pin;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("pending pairing did not appear");
}

async fn pair_client(
    server: &TestServer,
    device_id: &str,
    name: &str,
    pin_override: Option<&str>,
) -> (SigningKey, proto::PairingResult) {
    let (key, public_key) = generate_client_key();
    let mut stream = tls_connect(server).await;
    let client_nonce = random_bytes(32);
    let request = proto::PairingRequest {
        device: Some(device_info(device_id, name)),
        public_key: public_key.clone(),
        client_nonce: client_nonce.clone(),
    };
    write_frame(
        &mut stream,
        &wrap(proto::control_envelope::Message::PairingRequest(request)),
    )
    .await
    .expect("send pairing request");

    let pending = match read_env(&mut stream).await.message {
        Some(proto::control_envelope::Message::PairingPending(pending)) => pending,
        other => panic!("expected PairingPending, got {other:?}"),
    };
    let pin = match pin_override {
        Some(pin) => pin.to_owned(),
        None => wait_for_pin(server).await,
    };
    let fingerprint = cert_fingerprint(&server.cert_der);
    let key_bytes = pairing::pairing_key(
        &pin,
        &pending.pairing_id,
        &client_nonce,
        &pending.host_nonce,
    );
    let transcript = PairingTranscript {
        client_nonce: &client_nonce,
        host_nonce: &pending.host_nonce,
        client_public_key: &public_key,
        host_cert_fingerprint: &fingerprint,
        device_id,
    };
    let proof = pairing::pairing_proof(&key_bytes, ProofRole::Client, &transcript);
    let confirm = proto::PairingConfirm {
        pairing_id: pending.pairing_id.clone(),
        proof: proof.to_vec(),
    };
    write_frame(
        &mut stream,
        &wrap(proto::control_envelope::Message::PairingConfirm(confirm)),
    )
    .await
    .expect("send pairing confirm");

    let result = match read_env(&mut stream).await.message {
        Some(proto::control_envelope::Message::PairingResult(result)) => result,
        other => panic!("expected PairingResult, got {other:?}"),
    };
    if result.approved {
        assert_eq!(result.host_cert_fingerprint, fingerprint);
        assert_eq!(result.host_id, pending.host_id);
        assert_eq!(result.host_name, pending.host_name);
        assert!(!result.host_public_key.is_empty());
        let expected_host_proof = pairing::pairing_proof(&key_bytes, ProofRole::Host, &transcript);
        assert_eq!(result.host_proof, expected_host_proof.to_vec());
    }
    (key, result)
}

async fn connect_session(
    server: &TestServer,
    device_id: &str,
    key: &SigningKey,
) -> (TlsStream<TcpStream>, proto::SessionState) {
    let mut stream = tls_connect(server).await;
    let client_nonce = random_bytes(32);
    let hello = proto::ClientHello {
        device: Some(device_info(device_id, "Phone")),
        capabilities: Some(capabilities()),
        client_nonce: client_nonce.clone(),
    };
    write_frame(
        &mut stream,
        &wrap(proto::control_envelope::Message::ClientHello(hello)),
    )
    .await
    .expect("send hello");

    let host_hello = match read_env(&mut stream).await.message {
        Some(proto::control_envelope::Message::HostHello(hello)) => hello,
        other => panic!("expected HostHello, got {other:?}"),
    };
    let challenge = match read_env(&mut stream).await.message {
        Some(proto::control_envelope::Message::AuthChallenge(challenge)) => challenge,
        other => panic!("expected AuthChallenge, got {other:?}"),
    };
    let transcript = pairing::auth_transcript(
        &host_hello.host_id,
        device_id,
        &host_hello.host_nonce,
        &client_nonce,
        &challenge.nonce,
    );
    let signature: Signature = key.sign(&transcript);
    let response = proto::AuthResponse {
        signature: signature.to_der().as_bytes().to_vec(),
    };
    write_frame(
        &mut stream,
        &wrap(proto::control_envelope::Message::AuthResponse(response)),
    )
    .await
    .expect("send auth response");

    let state = match read_env(&mut stream).await.message {
        Some(proto::control_envelope::Message::SessionState(state)) => state,
        other => panic!("expected SessionState, got {other:?}"),
    };
    (stream, state)
}

async fn session_handshake_error(
    server: &TestServer,
    device_id: &str,
    key: &SigningKey,
) -> proto::Error {
    let mut stream = tls_connect(server).await;
    let client_nonce = random_bytes(32);
    let hello = proto::ClientHello {
        device: Some(device_info(device_id, "Phone")),
        capabilities: Some(capabilities()),
        client_nonce: client_nonce.clone(),
    };
    write_frame(
        &mut stream,
        &wrap(proto::control_envelope::Message::ClientHello(hello)),
    )
    .await
    .expect("send hello");

    let first = read_env(&mut stream).await;
    match first.message {
        Some(proto::control_envelope::Message::Error(error)) => error,
        Some(proto::control_envelope::Message::HostHello(host_hello)) => {
            let challenge = match read_env(&mut stream).await.message {
                Some(proto::control_envelope::Message::AuthChallenge(challenge)) => challenge,
                other => panic!("expected AuthChallenge, got {other:?}"),
            };
            let transcript = pairing::auth_transcript(
                &host_hello.host_id,
                device_id,
                &host_hello.host_nonce,
                &client_nonce,
                &challenge.nonce,
            );
            let signature: Signature = key.sign(&transcript);
            write_frame(
                &mut stream,
                &wrap(proto::control_envelope::Message::AuthResponse(
                    proto::AuthResponse {
                        signature: signature.to_der().as_bytes().to_vec(),
                    },
                )),
            )
            .await
            .expect("send auth response");
            match read_env(&mut stream).await.message {
                Some(proto::control_envelope::Message::Error(error)) => error,
                other => panic!("expected Error, got {other:?}"),
            }
        }
        other => panic!("expected Error or HostHello, got {other:?}"),
    }
}

async fn read_until_session_state<F>(
    stream: &mut TlsStream<TcpStream>,
    mut predicate: F,
) -> proto::SessionState
where
    F: FnMut(&proto::SessionState) -> bool,
{
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for SessionState"
        );
        let envelope = tokio::time::timeout(Duration::from_millis(500), read_frame(stream))
            .await
            .unwrap_or_else(|_| panic!("session read timeout"))
            .expect("session read io")
            .expect("session frame");
        if let Some(proto::control_envelope::Message::SessionState(state)) = envelope.message
            && predicate(&state)
        {
            return state;
        }
    }
}

async fn read_until_ack(stream: &mut TlsStream<TcpStream>, sequence: u64) -> proto::HeartbeatAck {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for HeartbeatAck"
        );
        let envelope = tokio::time::timeout(Duration::from_millis(500), read_frame(stream))
            .await
            .unwrap_or_else(|_| panic!("ack read timeout"))
            .expect("ack read io")
            .expect("ack frame");
        if let Some(proto::control_envelope::Message::HeartbeatAck(ack)) = envelope.message
            && ack.sequence == sequence
        {
            return ack;
        }
    }
}

async fn read_until_disconnect(
    stream: &mut TlsStream<TcpStream>,
) -> Option<proto::DisconnectNotice> {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if Instant::now() >= deadline {
            return None;
        }
        let next = tokio::time::timeout(Duration::from_millis(500), read_frame(stream)).await;
        match next {
            Ok(Ok(Some(envelope))) => {
                if let Some(proto::control_envelope::Message::DisconnectNotice(notice)) =
                    envelope.message
                {
                    return Some(notice);
                }
            }
            Ok(Ok(None)) | Ok(Err(_)) => return None,
            Err(_) => {}
        }
    }
}

fn client_permissions(state: &proto::SessionState) -> &proto::ClientPermissions {
    state.permissions.as_ref().expect("permissions")
}

async fn read_until_media_offer(stream: &mut TlsStream<TcpStream>) -> proto::MediaOffer {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for MediaOffer"
        );
        let envelope = tokio::time::timeout(Duration::from_millis(500), read_frame(stream))
            .await
            .unwrap_or_else(|_| panic!("media offer read timeout"))
            .expect("media offer read io")
            .expect("media offer frame");
        if let Some(proto::control_envelope::Message::MediaOffer(offer)) = envelope.message {
            return offer;
        }
    }
}

#[tokio::test]
async fn pairing_and_trusted_session_round_trip() {
    let server = spawn_server(500, 1_500).await;
    let (key, result) = pair_client(&server, "device-a", "Phone A", None).await;
    assert!(result.approved, "pairing should succeed: {}", result.reason);

    let snapshot = server.snapshot();
    assert_eq!(snapshot.trusted_devices.len(), 1);
    assert_eq!(snapshot.trusted_devices[0].device_id, "device-a");
    assert!(!snapshot.trusted_devices[0].permissions.any_input());
    assert!(!snapshot.trusted_devices[0].connected);

    let (mut stream, state) = connect_session(&server, "device-a", &key).await;
    assert_eq!(state.clients.len(), 1);
    assert!(!client_permissions(&state).mouse);
    assert!(!client_permissions(&state).keyboard);
    assert!(!client_permissions(&state).gamepad);
    assert!(!state.inputs_paused);
    assert!(wait_for(|| server.snapshot().clients.len() == 1).await);
    assert!(server.snapshot().trusted_devices[0].connected);

    let heartbeat = proto::Heartbeat {
        sequence: 1,
        client_time_ms: 123,
    };
    write_frame(
        &mut stream,
        &wrap(proto::control_envelope::Message::Heartbeat(heartbeat)),
    )
    .await
    .expect("send heartbeat");
    let ack = read_until_ack(&mut stream, 1).await;
    assert_eq!(ack.sequence, 1);
    assert!(ack.host_recv_time_ms > 0);

    drop(stream);
    assert!(wait_for(|| server.snapshot().clients.is_empty()).await);

    let (_stream2, state2) = connect_session(&server, "device-a", &key).await;
    assert_eq!(state2.clients.len(), 1);
    assert!(wait_for(|| server.snapshot().clients.len() == 1).await);
}

#[tokio::test]
async fn invalid_pin_and_unpaired_device_are_rejected() {
    let server = spawn_server(500, 1_500).await;

    let (_key, result) = pair_client(&server, "device-bad", "Bad Phone", Some("000000")).await;
    assert!(!result.approved);
    assert_eq!(result.reason, "invalid_pin");
    assert!(server.snapshot().trusted_devices.is_empty());
    assert!(server.snapshot().pending_pairing.is_none());

    let (key, _public) = generate_client_key();
    let error = session_handshake_error(&server, "device-unpaired", &key).await;
    assert_eq!(error.code, "not_paired");

    let (_key_a, result) = pair_client(&server, "device-a", "Phone A", None).await;
    assert!(result.approved);
    let (key_wrong, _public) = generate_client_key();
    let error = session_handshake_error(&server, "device-a", &key_wrong).await;
    assert_eq!(error.code, "auth_failed");
}

#[tokio::test]
async fn reject_pending_pairing_returns_rejected() {
    let server = spawn_server(500, 1_500).await;
    let (_key, public_key) = generate_client_key();
    let mut stream = tls_connect(&server).await;
    let request = proto::PairingRequest {
        device: Some(device_info("device-reject", "Rejected Phone")),
        public_key,
        client_nonce: random_bytes(32),
    };
    write_frame(
        &mut stream,
        &wrap(proto::control_envelope::Message::PairingRequest(request)),
    )
    .await
    .expect("send request");

    let pending = match read_env(&mut stream).await.message {
        Some(proto::control_envelope::Message::PairingPending(pending)) => pending,
        other => panic!("expected PairingPending, got {other:?}"),
    };
    assert!(wait_for(|| server.snapshot().pending_pairing.is_some()).await);
    server.send(HostCommand::RejectPairing {
        pairing_id: pending.pairing_id.clone(),
    });

    let result = match read_env(&mut stream).await.message {
        Some(proto::control_envelope::Message::PairingResult(result)) => result,
        other => panic!("expected PairingResult, got {other:?}"),
    };
    assert!(!result.approved);
    assert_eq!(result.reason, "rejected");
    assert!(wait_for(|| server.snapshot().pending_pairing.is_none()).await);
    assert!(server.snapshot().trusted_devices.is_empty());
}

#[tokio::test]
async fn multi_client_permissions_inputs_reconnect_and_kick() {
    let server = spawn_server(500, 1_500).await;
    let (key_a, result_a) = pair_client(&server, "device-a", "Phone A", None).await;
    assert!(result_a.approved);
    let (key_b, result_b) = pair_client(&server, "device-b", "Phone B", None).await;
    assert!(result_b.approved);

    let (mut stream_a, _state_a) = connect_session(&server, "device-a", &key_a).await;
    let (mut stream_b, state_b) = connect_session(&server, "device-b", &key_b).await;
    assert!(wait_for(|| server.snapshot().clients.len() == 2).await);
    assert_eq!(state_b.clients.len(), 2);
    let state_a = read_until_session_state(&mut stream_a, |state| state.clients.len() == 2).await;
    let client_a_id = state_a.session_id.clone();
    let client_b_id = state_b.session_id.clone();
    assert_ne!(client_a_id, client_b_id);

    server.send(HostCommand::SetPermission {
        client_id: client_a_id.clone(),
        kind: PermissionKind::Keyboard,
        allowed: true,
    });
    let state_a = read_until_session_state(&mut stream_a, |state| {
        state.permissions.as_ref().is_some_and(|p| p.keyboard)
    })
    .await;
    assert!(client_permissions(&state_a).keyboard);
    let state_b = read_until_session_state(&mut stream_b, |state| {
        state.clients.iter().any(|client| {
            client.client_id == client_a_id
                && client.permissions.as_ref().is_some_and(|p| p.keyboard)
        })
    })
    .await;
    assert!(!client_permissions(&state_b).keyboard);

    let key_down = proto::InputMessage {
        sequence: 1,
        payload: Some(proto::input_message::Payload::Key(proto::KeyEvent {
            code: "KeyA".to_owned(),
            pressed: true,
            modifiers: Vec::new(),
        })),
    };
    write_frame(
        &mut stream_a,
        &wrap(proto::control_envelope::Message::Input(key_down)),
    )
    .await
    .expect("send key down");
    assert!(
        wait_for(|| {
            server
                .snapshot()
                .clients
                .iter()
                .any(|client| client.client_id == client_a_id && client.held_input_count == 1)
        })
        .await
    );

    // Granting keyboard to B takes ownership and releases A's held key.
    server.send(HostCommand::SetPermission {
        client_id: client_b_id.clone(),
        kind: PermissionKind::Keyboard,
        allowed: true,
    });
    let state_a = read_until_session_state(&mut stream_a, |state| {
        state.permissions.as_ref().is_some_and(|p| !p.keyboard)
    })
    .await;
    assert!(!client_permissions(&state_a).keyboard);
    assert!(
        wait_for(|| {
            server
                .snapshot()
                .clients
                .iter()
                .all(|client| client.held_input_count == 0)
        })
        .await
    );
    let state_b = read_until_session_state(&mut stream_b, |state| {
        state.permissions.as_ref().is_some_and(|p| p.keyboard)
            && state.clients.iter().any(|client| {
                client.client_id == client_a_id
                    && client.permissions.as_ref().is_some_and(|p| !p.keyboard)
            })
    })
    .await;
    assert!(client_permissions(&state_b).keyboard);

    let key_down_b = proto::InputMessage {
        sequence: 2,
        payload: Some(proto::input_message::Payload::Key(proto::KeyEvent {
            code: "KeyB".to_owned(),
            pressed: true,
            modifiers: Vec::new(),
        })),
    };
    write_frame(
        &mut stream_b,
        &wrap(proto::control_envelope::Message::Input(key_down_b)),
    )
    .await
    .expect("send key down b");
    assert!(
        wait_for(|| {
            server
                .snapshot()
                .clients
                .iter()
                .any(|client| client.client_id == client_b_id && client.held_input_count == 1)
        })
        .await
    );

    server.send(HostCommand::SetMuted {
        client_id: client_b_id.clone(),
        muted: true,
    });
    let _ = read_until_session_state(&mut stream_b, |state| {
        state
            .clients
            .iter()
            .any(|client| client.client_id == client_b_id && client.muted)
    })
    .await;
    assert!(
        wait_for(|| {
            server
                .snapshot()
                .clients
                .iter()
                .all(|client| client.held_input_count == 0)
        })
        .await
    );

    server.send(HostCommand::SetInputsPaused(true));
    let paused_a = read_until_session_state(&mut stream_a, |state| state.inputs_paused).await;
    assert!(paused_a.inputs_paused);
    let paused_b = read_until_session_state(&mut stream_b, |state| state.inputs_paused).await;
    assert!(paused_b.inputs_paused);
    server.send(HostCommand::SetInputsPaused(false));
    let _ = read_until_session_state(&mut stream_a, |state| !state.inputs_paused).await;

    let heartbeat = proto::Heartbeat {
        sequence: 9,
        client_time_ms: 0,
    };
    write_frame(
        &mut stream_a,
        &wrap(proto::control_envelope::Message::Heartbeat(heartbeat)),
    )
    .await
    .expect("send heartbeat");
    let ack = read_until_ack(&mut stream_a, 9).await;
    assert_eq!(ack.sequence, 9);

    // Disconnect and reconnect as a trusted device.
    drop(stream_a);
    assert!(wait_for(|| server.snapshot().clients.len() == 1).await);
    let (mut stream_a2, state_a2) = connect_session(&server, "device-a", &key_a).await;
    assert_eq!(state_a2.clients.len(), 2);
    let _ = read_until_session_state(&mut stream_b, |state| state.clients.len() == 2).await;
    assert!(wait_for(|| server.snapshot().clients.len() == 2).await);

    // Kick B; the client is notified and can reconnect because it is still trusted.
    server.send(HostCommand::Kick {
        client_id: client_b_id.clone(),
    });
    let notice = read_until_disconnect(&mut stream_b).await;
    assert_eq!(notice.expect("disconnect notice").reason, "kicked");
    assert!(wait_for(|| server.snapshot().clients.len() == 1).await);
    let (mut stream_b2, _state_b2) = connect_session(&server, "device-b", &key_b).await;
    assert!(wait_for(|| server.snapshot().clients.len() == 2).await);
    let _ = read_until_session_state(&mut stream_a2, |state| state.clients.len() == 2).await;

    // Revoke B; the client is kicked and future sessions are rejected.
    server.send(HostCommand::RevokeDevice {
        device_id: "device-b".to_owned(),
    });
    let notice = read_until_disconnect(&mut stream_b2).await;
    assert_eq!(notice.expect("disconnect notice").reason, "revoked");
    assert!(wait_for(|| server.snapshot().clients.len() == 1).await);
    assert_eq!(server.snapshot().trusted_devices.len(), 1);
    let error = session_handshake_error(&server, "device-b", &key_b).await;
    assert_eq!(error.code, "not_paired");
}

#[tokio::test]
async fn media_offer_and_feedback_are_exchanged() {
    let server = spawn_server(500, 1_500).await;
    let (key, result) = pair_client(&server, "device-media", "Media Phone", None).await;
    assert!(result.approved);
    let (mut stream, _state) = connect_session(&server, "device-media", &key).await;

    let offer = read_until_media_offer(&mut stream).await;
    assert_eq!(offer.media_key.len(), 32);
    assert_eq!(offer.video_width, 1920);
    assert_eq!(offer.video_height, 1080);
    assert_eq!(offer.video_fps, 60);
    assert_eq!(offer.audio_sample_rate, 48_000);
    assert_eq!(offer.audio_channels, 2);
    assert!(offer.udp_port > 0);

    let feedback = proto::MediaFeedback {
        rtt_ms: 12,
        packet_loss_permille: 3,
        decoded_fps: 58,
        target_bitrate: 6_000_000,
        request_keyframe: false,
    };
    write_frame(
        &mut stream,
        &wrap(proto::control_envelope::Message::MediaFeedback(feedback)),
    )
    .await
    .expect("send media feedback");

    assert!(
        wait_for(|| {
            let snapshot = server.snapshot();
            snapshot.media_decoded_fps == 58
                && snapshot.media_rtt_ms == 12
                && snapshot.media_loss_permille == 3
        })
        .await
    );
    assert!(!server.snapshot().media_active);
}

#[tokio::test]
async fn gamepad_mode_routes_input_rumble_and_releases_on_disconnect() {
    let fake = Arc::new(FakeGamepad::default());
    let (server, event_tx) = spawn_server_inner(
        500,
        1_500,
        Some(Box::new(SharedFakeGamepad(Arc::clone(&fake)))),
    )
    .await;
    let event_tx = event_tx.expect("event sender");
    let (key, result) = pair_client(&server, "device-gamepad", "Game Phone", None).await;
    assert!(result.approved);
    let (mut stream, _state) = connect_session(&server, "device-gamepad", &key).await;
    assert!(wait_for(|| server.snapshot().clients.len() == 1).await);

    event_tx
        .send(GamepadEvent::Hello {
            physical_mask: 0b0001,
        })
        .expect("hello event");
    tokio::time::sleep(Duration::from_millis(50)).await;

    server.send(HostCommand::SetPermission {
        client_id: server.snapshot().clients[0].client_id.clone(),
        kind: PermissionKind::Gamepad,
        allowed: true,
    });
    assert!(
        wait_for(|| {
            server.snapshot().clients.first().is_some_and(|client| {
                client.permissions.gamepad && client.permissions.gamepad_slot == 2
            })
        })
        .await
    );
    assert!(
        fake.ensures().is_empty(),
        "controller starts in gamepad mode"
    );

    write_frame(
        &mut stream,
        &wrap(proto::control_envelope::Message::InputModeChange(
            proto::InputModeChange {
                mode: proto::InputMode::Gamepad as i32,
            },
        )),
    )
    .await
    .expect("send gamepad mode");
    assert!(wait_for(|| fake.ensures() == vec![2]).await);

    let input = proto::InputMessage {
        sequence: 1,
        payload: Some(proto::input_message::Payload::Gamepad(
            proto::GamepadState {
                slot: 99,
                axes: vec![0.5, -0.25, 1.5, -2.0],
                buttons: u32::MAX,
                dpad: u32::MAX,
                left_trigger: 2.0,
                right_trigger: -1.0,
            },
        )),
    };
    write_frame(
        &mut stream,
        &wrap(proto::control_envelope::Message::Input(input)),
    )
    .await
    .expect("send gamepad state");
    assert!(
        wait_for(|| {
            fake.last_state().is_some_and(|(slot, state)| {
                slot == 2
                    && state.buttons == r2p_core::gamepad::buttons::ALL
                    && state.dpad == r2p_core::gamepad::dpad::ALL
                    && state.left_x == 0.5
                    && state.left_y == -0.25
                    && state.right_x == 1.0
                    && state.right_y == -1.0
                    && state.left_trigger == 1.0
                    && state.right_trigger == 0.0
            })
        })
        .await
    );

    event_tx
        .send(GamepadEvent::Rumble {
            slot: 2,
            left: 0.5,
            right: 0.25,
        })
        .expect("rumble event");
    let deadline = Instant::now() + Duration::from_secs(3);
    let rumble = loop {
        assert!(Instant::now() < deadline, "timed out waiting for rumble");
        let envelope = read_env(&mut stream).await;
        if let Some(proto::control_envelope::Message::GamepadRumble(rumble)) = envelope.message {
            break rumble;
        }
    };
    assert_eq!(rumble.slot, 2);
    assert!((rumble.left_motor - 0.5).abs() < 0.001);
    assert!((rumble.right_motor - 0.25).abs() < 0.001);
    assert_eq!(rumble.duration_ms, 250);

    server.send(HostCommand::SetMuted {
        client_id: server.snapshot().clients[0].client_id.clone(),
        muted: true,
    });
    assert!(wait_for(|| fake.resets().contains(&2)).await);
    server.send(HostCommand::SetMuted {
        client_id: server.snapshot().clients[0].client_id.clone(),
        muted: false,
    });
    assert!(wait_for(|| !server.snapshot().clients[0].muted).await);

    let resets_before_pause = fake.resets().len();
    server.send(HostCommand::SetInputsPaused(true));
    assert!(wait_for(|| fake.resets().len() > resets_before_pause).await);
    server.send(HostCommand::SetInputsPaused(false));
    assert!(wait_for(|| !server.snapshot().inputs_paused).await);

    write_frame(
        &mut stream,
        &wrap(proto::control_envelope::Message::InputModeChange(
            proto::InputModeChange {
                mode: proto::InputMode::Desktop as i32,
            },
        )),
    )
    .await
    .expect("send desktop mode");
    assert!(wait_for(|| fake.removed() == vec![2]).await);

    write_frame(
        &mut stream,
        &wrap(proto::control_envelope::Message::InputModeChange(
            proto::InputModeChange {
                mode: proto::InputMode::Gamepad as i32,
            },
        )),
    )
    .await
    .expect("send gamepad mode again");
    assert!(wait_for(|| fake.ensures() == vec![2, 2]).await);

    drop(stream);
    assert!(wait_for(|| server.snapshot().clients.is_empty()).await);
    assert!(wait_for(|| fake.removed() == vec![2, 2]).await);
}

#[tokio::test]
async fn silent_client_times_out_and_is_removed() {
    let server = spawn_server(200, 600).await;
    let (key, result) = pair_client(&server, "device-silent", "Silent Phone", None).await;
    assert!(result.approved);
    let (mut stream, _state) = connect_session(&server, "device-silent", &key).await;
    assert!(wait_for(|| server.snapshot().clients.len() == 1).await);

    let notice = read_until_disconnect(&mut stream).await;
    assert_eq!(notice.expect("timeout notice").reason, "timeout");
    assert!(wait_for(|| server.snapshot().clients.is_empty()).await);
}
