use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mdns_sd::{ServiceDaemon, ServiceInfo};
use p256::ecdsa::signature::Verifier;
use p256::ecdsa::{Signature, VerifyingKey};
use p256::pkcs8::DecodePublicKey;
use r2p_core::HostConfig;
use r2p_core::gamepad::{GamepadState, MAX_GAMEPAD_SLOTS};
use r2p_core::pairing::{self, PAIRING_TTL_SECONDS, PairingTranscript, ProofRole};
use r2p_core::session::{
    ClientSession, HeldInput, HeldInputs, InputMode, PermissionKind, ReleasedInputs,
    SessionRegistry,
};
use r2p_core::trust::{Permissions, TrustStore, TrustedDevice};
use r2p_gamepad_windows::{GamepadBackend, GamepadEvent, GamepadService, GamepadStatus};
use r2p_protocol::v1 as proto;
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, oneshot};
use tokio_rustls::TlsAcceptor;
use tokio_rustls::server::TlsStream;
use uuid::Uuid;

use super::framing::{read_frame, write_frame};
use super::identity::{HostIdentity, load_or_create};
use super::media::MediaService;

pub const SERVICE_TYPE: &str = "_r2p._tcp.local.";
pub const DEFAULT_HEARTBEAT_MS: u32 = 2_000;

const PAIRING_TIMEOUT_SECS: u64 = 10;
const MAX_FAILED_PAIRINGS: u32 = 5;
const PAIRING_BLOCK_MS: u64 = 60_000;

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub host_name: String,
    pub listen_port: u16,
    pub identity_dir: PathBuf,
    pub trust_path: PathBuf,
    pub heartbeat_interval_ms: u32,
    pub client_timeout_ms: u64,
    pub enable_mdns: bool,
}

impl ServerConfig {
    pub fn from_host_config(config: &HostConfig) -> Self {
        Self {
            host_name: config.display_name.clone(),
            listen_port: config.listen_port,
            identity_dir: r2p_core::paths::config_dir().join("identity"),
            trust_path: r2p_core::paths::config_dir().join("trusted_devices.json"),
            heartbeat_interval_ms: DEFAULT_HEARTBEAT_MS,
            client_timeout_ms: u64::from(DEFAULT_HEARTBEAT_MS) * 3,
            enable_mdns: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingPairingView {
    pub pairing_id: String,
    pub device_id: String,
    pub device_name: String,
    pub platform: String,
    pub address: String,
    pub pin: String,
    pub expires_in_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientView {
    pub client_id: String,
    pub device_id: String,
    pub display_name: String,
    pub platform: String,
    pub address: String,
    pub permissions: Permissions,
    pub muted: bool,
    pub connected_secs: u64,
    pub last_seen_secs_ago: u64,
    pub held_input_count: usize,
    pub input_mode: InputMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustedDeviceView {
    pub device_id: String,
    pub display_name: String,
    pub platform: String,
    pub permissions: Permissions,
    pub connected: bool,
    pub last_seen_ms: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerUiState {
    pub listening: bool,
    pub listen_addr: String,
    pub host_id: String,
    pub host_name: String,
    pub error: Option<String>,
    pub pending_pairing: Option<PendingPairingView>,
    pub clients: Vec<ClientView>,
    pub trusted_devices: Vec<TrustedDeviceView>,
    pub inputs_paused: bool,
    pub media_active: bool,
    pub media_endpoints: usize,
    pub media_bitrate_bps: u32,
    pub media_decoded_fps: u32,
    pub media_loss_permille: u32,
    pub media_rtt_ms: u32,
    pub media_frames_sent: u64,
    pub media_packets_sent: u64,
    pub media_error: Option<String>,
    pub gamepad: GamepadStatus,
}

#[derive(Debug, Clone)]
pub enum HostCommand {
    SetPermission {
        client_id: String,
        kind: PermissionKind,
        allowed: bool,
    },
    SetMuted {
        client_id: String,
        muted: bool,
    },
    SetInputsPaused(bool),
    Kick {
        client_id: String,
    },
    RevokeDevice {
        device_id: String,
    },
    RejectPairing {
        pairing_id: String,
    },
    UpdateDisplayName(String),
    SetGamepadSlot {
        client_id: String,
        slot: u8,
    },
    RestartGamepadHelper,
    InstallGamepadService,
}

pub struct ServerShared {
    ui: Mutex<ServerUiState>,
    repaint: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl ServerShared {
    #[cfg(test)]
    pub(crate) fn for_test(repaint: Option<Arc<dyn Fn() + Send + Sync>>) -> Self {
        Self {
            ui: Mutex::new(ServerUiState::default()),
            repaint,
        }
    }

    pub fn snapshot(&self) -> ServerUiState {
        self.ui
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    pub fn publish(&self, state: ServerUiState) {
        if let Ok(mut guard) = self.ui.lock() {
            *guard = state;
        }
        if let Some(repaint) = &self.repaint {
            repaint();
        }
    }
}

#[derive(Clone)]
pub struct ServerHandle {
    pub(crate) commands: mpsc::UnboundedSender<HostCommand>,
    pub(crate) shared: Arc<ServerShared>,
}

impl ServerHandle {
    pub fn snapshot(&self) -> ServerUiState {
        self.shared.snapshot()
    }

    pub fn send(&self, command: HostCommand) {
        let _ = self.commands.send(command);
    }
}

struct ClientRuntime {
    tx: mpsc::UnboundedSender<ConnectionOut>,
}

#[allow(clippy::large_enum_variant)]
enum ConnectionOut {
    Message(proto::ControlEnvelope),
    Close,
}

struct PendingPairing {
    pairing_id: String,
    pin: String,
    request: proto::PairingRequest,
    host_nonce: Vec<u8>,
    expires_at: u64,
    address: SocketAddr,
    reject_tx: oneshot::Sender<()>,
}

struct MdnsRegistration {
    daemon: ServiceDaemon,
    fullname: String,
}

#[derive(Debug, Clone, Copy)]
struct RateLimit {
    failures: u32,
    blocked_until_ms: u64,
}

struct ServerCore {
    config: ServerConfig,
    identity: HostIdentity,
    trust: TrustStore,
    registry: SessionRegistry,
    pending: Option<PendingPairing>,
    clients: HashMap<String, ClientRuntime>,
    mdns: Option<MdnsRegistration>,
    rate_limits: HashMap<IpAddr, RateLimit>,
    listen_port: u16,
    media: Option<MediaService>,
    gamepads: Box<dyn GamepadBackend>,
    active_gamepads: BTreeSet<u8>,
}

impl ServerCore {
    fn ui_snapshot(&self) -> ServerUiState {
        let now = now_ms();
        let pending_pairing = self.pending.as_ref().map(|pending| {
            let device = pending.request.device.clone().unwrap_or_default();
            PendingPairingView {
                pairing_id: pending.pairing_id.clone(),
                device_id: device.device_id,
                device_name: device.display_name,
                platform: device.platform,
                address: pending.address.to_string(),
                pin: pending.pin.clone(),
                expires_in_secs: pending.expires_at.saturating_sub(now).div_ceil(1000),
            }
        });

        let clients = self
            .registry
            .clients()
            .map(|client| ClientView {
                client_id: client.client_id.clone(),
                device_id: client.device_id.clone(),
                display_name: client.display_name.clone(),
                platform: client.platform.clone(),
                address: client.address.clone(),
                permissions: client.permissions,
                muted: client.muted,
                connected_secs: now.saturating_sub(client.connected_at_ms) / 1000,
                last_seen_secs_ago: now.saturating_sub(client.last_seen_ms) / 1000,
                held_input_count: client.held_inputs.len(),
                input_mode: client.input_mode,
            })
            .collect();

        let mut trusted_devices: Vec<TrustedDeviceView> = self
            .trust
            .devices()
            .iter()
            .map(|device| TrustedDeviceView {
                device_id: device.device_id.clone(),
                display_name: device.display_name.clone(),
                platform: device.platform.clone(),
                permissions: device.permissions,
                connected: self
                    .registry
                    .clients()
                    .any(|client| client.device_id == device.device_id),
                last_seen_ms: device.last_seen_ms,
            })
            .collect();
        trusted_devices.sort_by(|a, b| {
            a.display_name
                .to_lowercase()
                .cmp(&b.display_name.to_lowercase())
                .then_with(|| a.device_id.cmp(&b.device_id))
        });

        let media = self
            .media
            .as_ref()
            .map(MediaService::ui_view)
            .unwrap_or_default();

        ServerUiState {
            listening: true,
            listen_addr: format!("0.0.0.0:{}", self.listen_port),
            host_id: self.identity.host_id.clone(),
            host_name: self.config.host_name.clone(),
            error: None,
            pending_pairing,
            clients,
            trusted_devices,
            inputs_paused: self.registry.inputs_paused(),
            media_active: media.active,
            media_endpoints: media.endpoints,
            media_bitrate_bps: media.bitrate_bps,
            media_decoded_fps: media.decoded_fps,
            media_loss_permille: media.loss_permille,
            media_rtt_ms: media.rtt_ms,
            media_frames_sent: media.frames_sent,
            media_packets_sent: media.packets_sent,
            media_error: media.error,
            gamepad: self.gamepads.status(),
        }
    }

    fn desired_gamepad_slots(&self) -> BTreeMap<u8, String> {
        let mut desired = BTreeMap::new();
        for client in self.registry.clients() {
            let slot = client.permissions.gamepad_slot;
            if client.permissions.gamepad
                && (1..=MAX_GAMEPAD_SLOTS).contains(&slot)
                && client.input_mode == InputMode::Gamepad
                && self
                    .registry
                    .gamepad_slot_owner(slot)
                    .is_some_and(|owner| owner.client_id == client.client_id)
            {
                desired.insert(slot, client.client_id.clone());
            }
        }
        desired
    }

    fn reconcile_gamepads(&mut self) {
        let desired = self.desired_gamepad_slots();
        let active: Vec<u8> = self.active_gamepads.iter().copied().collect();
        for slot in active {
            if !desired.contains_key(&slot) {
                self.gamepads.remove_slot(slot);
                self.active_gamepads.remove(&slot);
            }
        }
        for &slot in desired.keys() {
            if !self.active_gamepads.contains(&slot) {
                self.gamepads.ensure_slot(slot);
                self.active_gamepads.insert(slot);
            }
        }
    }

    fn reset_gamepad_for_client(&self, client_id: &str) {
        if let Some(client) = self.registry.get(client_id) {
            let slot = client.permissions.gamepad_slot;
            if slot > 0 && self.active_gamepads.contains(&slot) {
                self.gamepads.reset(slot);
            }
        }
    }

    fn reset_all_gamepads(&self) {
        for slot in &self.active_gamepads {
            self.gamepads.reset(*slot);
        }
    }

    fn persist_connected_permissions(&mut self) {
        let mut changed = false;
        let permissions: Vec<(String, Permissions)> = self
            .registry
            .clients()
            .map(|client| (client.device_id.clone(), client.permissions))
            .collect();
        for (device_id, permissions) in permissions {
            if self.trust.set_permissions(&device_id, permissions) {
                changed = true;
            }
        }
        if changed && let Err(err) = self.trust.save() {
            tracing::error!(event = "trust_save_error", error = %err);
        }
    }

    fn send_gamepad_rumble(&self, slot: u8, left: f32, right: f32) {
        let Some(owner) = self.registry.gamepad_slot_owner(slot) else {
            return;
        };
        if !owner.permissions.gamepad || owner.muted {
            return;
        }
        let client_id = owner.client_id.clone();
        if let Some(runtime) = self.clients.get(&client_id) {
            let _ = runtime.tx.send(ConnectionOut::Message(wrap_message(
                proto::control_envelope::Message::GamepadRumble(proto::GamepadRumble {
                    slot: u32::from(slot),
                    left_motor: left.clamp(0.0, 1.0),
                    right_motor: right.clamp(0.0, 1.0),
                    duration_ms: 250,
                }),
            )));
        }
    }

    fn handle_gamepad_event(&mut self, event: GamepadEvent, shared: &ServerShared) {
        match event {
            GamepadEvent::Hello { physical_mask } => {
                self.registry.set_reserved_gamepad_slots(physical_mask);
                self.persist_connected_permissions();
                self.broadcast_session_state();
                self.reconcile_gamepads();
                tracing::info!(event = "gamepad_helper_ready", physical_mask);
            }
            GamepadEvent::SlotReady { slot } => {
                tracing::info!(event = "gamepad_slot_ready", slot);
            }
            GamepadEvent::SlotRemoved { slot } => {
                tracing::info!(event = "gamepad_slot_removed", slot);
            }
            GamepadEvent::Rumble { slot, left, right } => {
                self.send_gamepad_rumble(slot, left, right);
            }
            GamepadEvent::Error { slot, message } => {
                tracing::warn!(event = "gamepad_helper_error", slot = ?slot, error = %message);
            }
            GamepadEvent::HelperExited => {
                self.active_gamepads.clear();
                tracing::info!(event = "gamepad_helper_exited");
            }
        }
        self.publish(shared);
    }

    fn publish(&self, shared: &ServerShared) {
        shared.publish(self.ui_snapshot());
    }

    fn broadcast_session_state(&mut self) {
        let paused = self.registry.inputs_paused();
        let summaries: Vec<proto::ClientSummary> =
            self.registry.clients().map(client_summary).collect();
        let targets: Vec<(String, mpsc::UnboundedSender<ConnectionOut>)> = self
            .clients
            .iter()
            .map(|(id, runtime)| (id.clone(), runtime.tx.clone()))
            .collect();

        for (client_id, tx) in targets {
            let Some(client) = self.registry.get(&client_id) else {
                continue;
            };
            let state = proto::SessionState {
                session_id: client_id.clone(),
                permissions: Some(permissions_to_proto(client.permissions)),
                clients: summaries.clone(),
                inputs_paused: paused,
            };
            let _ = tx.send(ConnectionOut::Message(wrap_message(
                proto::control_envelope::Message::SessionState(state),
            )));
        }
    }

    fn apply_command(&mut self, command: HostCommand, shared: &ServerShared) {
        match command {
            HostCommand::SetPermission {
                client_id,
                kind,
                allowed,
            } => match self.registry.set_permission(&client_id, kind, allowed) {
                Ok(update) => {
                    if update.changed {
                        if let Some(client) = self.registry.get(&client_id) {
                            let permissions = client.permissions;
                            let device_id = client.device_id.clone();
                            self.trust.set_permissions(&device_id, permissions);
                            if let Err(err) = self.trust.save() {
                                tracing::error!(event = "trust_save_error", error = %err);
                            }
                        }
                        log_released(&update.released);
                        if kind == PermissionKind::Gamepad
                            || !update.ownership_revoked_from.is_empty()
                        {
                            self.persist_connected_permissions();
                        }
                        if kind == PermissionKind::Gamepad {
                            self.reconcile_gamepads();
                        }
                        self.broadcast_session_state();
                        tracing::info!(
                            event = "permission_changed",
                            client_id = %client_id,
                            kind = ?kind,
                            allowed,
                            revoked_from = ?update.ownership_revoked_from
                        );
                    }
                }
                Err(err) => {
                    tracing::warn!(event = "permission_change_failed", client_id = %client_id, error = %err);
                }
            },
            HostCommand::SetMuted { client_id, muted } => {
                match self.registry.set_muted(&client_id, muted) {
                    Ok(released) => {
                        if !released.is_empty() {
                            log_released_one(&client_id, &released);
                        }
                        if muted {
                            self.reset_gamepad_for_client(&client_id);
                        }
                        self.broadcast_session_state();
                        tracing::info!(event = "client_muted_changed", client_id = %client_id, muted);
                    }
                    Err(err) => {
                        tracing::warn!(event = "mute_change_failed", client_id = %client_id, error = %err);
                    }
                }
            }
            HostCommand::SetInputsPaused(paused) => {
                let released = self.registry.set_inputs_paused(paused);
                log_released(&released);
                if paused {
                    self.reset_all_gamepads();
                }
                self.broadcast_session_state();
                tracing::info!(event = "inputs_paused_changed", paused);
            }
            HostCommand::Kick { client_id } => {
                if let Some(runtime) = self.clients.remove(&client_id) {
                    let _ = runtime.tx.send(ConnectionOut::Message(wrap_message(
                        proto::control_envelope::Message::DisconnectNotice(
                            proto::DisconnectNotice {
                                reason: "kicked".to_owned(),
                            },
                        ),
                    )));
                    let _ = runtime.tx.send(ConnectionOut::Close);
                }
                if let Some(media) = self.media.as_mut() {
                    media.remove_endpoint(&client_id);
                }
                if let Some((session, released)) = self.registry.remove_client(&client_id) {
                    if !released.is_empty() {
                        log_released_one(&session.client_id, &released);
                    }
                    self.trust.update_last_seen(&session.device_id, now_ms());
                    self.persist_connected_permissions();
                    let _ = self.trust.save();
                    self.reconcile_gamepads();
                    self.broadcast_session_state();
                    tracing::info!(event = "client_kicked", client_id = %client_id, device_id = %session.device_id);
                }
            }
            HostCommand::RevokeDevice { device_id } => {
                let removed = self.trust.remove(&device_id);
                if removed.is_some()
                    && let Err(err) = self.trust.save()
                {
                    tracing::error!(event = "trust_save_error", error = %err);
                }
                let connected_ids: Vec<String> = self
                    .registry
                    .clients()
                    .filter(|client| client.device_id == device_id)
                    .map(|client| client.client_id.clone())
                    .collect();
                for client_id in connected_ids {
                    if let Some(runtime) = self.clients.remove(&client_id) {
                        let _ = runtime.tx.send(ConnectionOut::Message(wrap_message(
                            proto::control_envelope::Message::DisconnectNotice(
                                proto::DisconnectNotice {
                                    reason: "revoked".to_owned(),
                                },
                            ),
                        )));
                        let _ = runtime.tx.send(ConnectionOut::Close);
                    }
                    if let Some(media) = self.media.as_mut() {
                        media.remove_endpoint(&client_id);
                    }
                    if let Some((session, released)) = self.registry.remove_client(&client_id)
                        && !released.is_empty()
                    {
                        log_released_one(&session.client_id, &released);
                    }
                }
                self.persist_connected_permissions();
                self.reconcile_gamepads();
                self.broadcast_session_state();
                tracing::info!(event = "device_revoked", device_id = %device_id);
            }
            HostCommand::RejectPairing { pairing_id } => {
                if let Some(pending) = self.pending.take() {
                    if pending.pairing_id == pairing_id {
                        let _ = pending.reject_tx.send(());
                        tracing::info!(event = "pairing_rejected_by_host", pairing_id = %pairing_id);
                    } else {
                        self.pending = Some(pending);
                    }
                }
            }
            HostCommand::UpdateDisplayName(name) => {
                let trimmed = name.trim().to_owned();
                if !trimmed.is_empty() && trimmed != self.config.host_name {
                    self.config.host_name = trimmed;
                    self.reregister_mdns();
                    tracing::info!(event = "host_name_updated", host_name = %self.config.host_name);
                }
            }
            HostCommand::SetGamepadSlot { client_id, slot } => {
                match self.registry.set_gamepad_slot(&client_id, slot) {
                    Ok(()) => {
                        self.persist_connected_permissions();
                        for active_slot in &self.active_gamepads {
                            self.gamepads.reset(*active_slot);
                        }
                        self.reconcile_gamepads();
                        self.broadcast_session_state();
                        tracing::info!(event = "gamepad_slot_changed", client_id = %client_id, slot);
                    }
                    Err(err) => {
                        tracing::warn!(event = "gamepad_slot_change_failed", client_id = %client_id, slot, error = %err);
                    }
                }
            }
            HostCommand::RestartGamepadHelper => {
                self.active_gamepads.clear();
                self.gamepads.restart();
                self.reconcile_gamepads();
                tracing::info!(event = "gamepad_helper_restart_requested");
            }
            HostCommand::InstallGamepadService => {
                self.gamepads.install_service();
                tracing::info!(event = "gamepad_service_install_requested");
            }
        }
        self.publish(shared);
    }

    fn reregister_mdns(&mut self) {
        let Some(mdns) = self.mdns.as_mut() else {
            return;
        };
        let _ = mdns.daemon.unregister(&mdns.fullname);
        match register_with_daemon(
            &mdns.daemon,
            &self.config.host_name,
            &self.identity.host_id,
            self.listen_port,
        ) {
            Ok(fullname) => {
                mdns.fullname = fullname;
            }
            Err(err) => {
                tracing::warn!(event = "mdns_reregister_error", error = %err);
            }
        }
    }
}

pub fn start_server(
    config: ServerConfig,
    repaint: Option<Arc<dyn Fn() + Send + Sync>>,
) -> ServerHandle {
    let shared = Arc::new(ServerShared {
        ui: Mutex::new(ServerUiState {
            host_name: config.host_name.clone(),
            ..Default::default()
        }),
        repaint,
    });
    let (commands, command_rx) = mpsc::unbounded_channel();
    let thread_shared = Arc::clone(&shared);

    let spawn_result = std::thread::Builder::new()
        .name("r2p-server".to_owned())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(err) => {
                    let mut state = thread_shared.snapshot();
                    state.error = Some(format!("failed to start async runtime: {err}"));
                    thread_shared.publish(state);
                    return;
                }
            };

            runtime.block_on(async move {
                if let Err(err) =
                    run_server(config, Arc::clone(&thread_shared), command_rx, None).await
                {
                    tracing::error!(event = "server_error", error = %err);
                    let mut state = thread_shared.snapshot();
                    state.listening = false;
                    state.error = Some(err);
                    thread_shared.publish(state);
                }
            });
        });

    if let Err(err) = spawn_result {
        let mut state = shared.snapshot();
        state.error = Some(format!("failed to spawn server thread: {err}"));
        shared.publish(state);
    }

    ServerHandle { commands, shared }
}

pub(crate) async fn run_server(
    config: ServerConfig,
    shared: Arc<ServerShared>,
    commands: mpsc::UnboundedReceiver<HostCommand>,
    ready: Option<oneshot::Sender<Result<u16, String>>>,
) -> Result<(), String> {
    run_server_with(config, shared, commands, ready, None, None).await
}

pub(crate) async fn run_server_with(
    config: ServerConfig,
    shared: Arc<ServerShared>,
    mut commands: mpsc::UnboundedReceiver<HostCommand>,
    mut ready: Option<oneshot::Sender<Result<u16, String>>>,
    gamepads: Option<Box<dyn GamepadBackend>>,
    gamepad_events: Option<mpsc::UnboundedReceiver<GamepadEvent>>,
) -> Result<(), String> {
    let (gamepad_event_tx, mut gamepad_event_rx) = match gamepad_events {
        Some(rx) => (None, rx),
        None => {
            let (tx, rx) = mpsc::unbounded_channel();
            (Some(tx), rx)
        }
    };
    let gamepads: Box<dyn GamepadBackend> = match gamepads {
        Some(backend) => backend,
        None => {
            let tx = gamepad_event_tx
                .clone()
                .ok_or_else(|| "gamepad service requires an event channel".to_owned())?;
            Box::new(GamepadService::start(move |event| {
                let _ = tx.send(event);
            }))
        }
    };
    let _keep_gamepad_tx = gamepad_event_tx;

    let identity = match load_or_create(&config.identity_dir) {
        Ok(identity) => identity,
        Err(err) => {
            if let Some(tx) = ready.take() {
                let _ = tx.send(Err(err.clone()));
            }
            return Err(err);
        }
    };

    let trust = match TrustStore::load(&config.trust_path) {
        Ok(trust) => trust,
        Err(err) => {
            let message = err.to_string();
            if let Some(tx) = ready.take() {
                let _ = tx.send(Err(message.clone()));
            }
            return Err(message);
        }
    };

    let listener = match TcpListener::bind(("0.0.0.0", config.listen_port)).await {
        Ok(listener) => listener,
        Err(err) => {
            let message = format!("failed to bind control port {}: {err}", config.listen_port);
            if let Some(tx) = ready.take() {
                let _ = tx.send(Err(message.clone()));
            }
            return Err(message);
        }
    };
    let listen_port = listener
        .local_addr()
        .map_err(|err| format!("failed to read listen address: {err}"))?
        .port();

    let mdns = if config.enable_mdns {
        match ServiceDaemon::new() {
            Ok(daemon) => match register_with_daemon(
                &daemon,
                &config.host_name,
                &identity.host_id,
                listen_port,
            ) {
                Ok(fullname) => Some(MdnsRegistration { daemon, fullname }),
                Err(err) => {
                    tracing::warn!(event = "mdns_register_error", error = %err);
                    None
                }
            },
            Err(err) => {
                tracing::warn!(event = "mdns_daemon_error", error = %err);
                None
            }
        }
    } else {
        None
    };

    let media = match MediaService::new() {
        Ok(media) => Some(media),
        Err(err) => {
            tracing::error!(event = "media_service_error", error = %err);
            None
        }
    };

    let core = Arc::new(Mutex::new(ServerCore {
        config,
        identity,
        trust,
        registry: SessionRegistry::new(),
        pending: None,
        clients: HashMap::new(),
        mdns,
        rate_limits: HashMap::new(),
        listen_port,
        media,
        gamepads,
        active_gamepads: BTreeSet::new(),
    }));

    {
        let guard = core
            .lock()
            .map_err(|_| "server state poisoned".to_owned())?;
        guard.publish(&shared);
    }
    tracing::info!(event = "server_listening", port = listen_port);

    if let Some(tx) = ready.take() {
        let _ = tx.send(Ok(listen_port));
    }

    let mut gamepad_events_open = true;
    loop {
        tokio::select! {
            event = gamepad_event_rx.recv(), if gamepad_events_open => {
                match event {
                    Some(event) => {
                        let mut guard = core.lock().map_err(|_| "server state poisoned".to_owned())?;
                        guard.handle_gamepad_event(event, &shared);
                    }
                    None => gamepad_events_open = false,
                }
            }
            accepted = listener.accept() => {
                match accepted {
                    Ok((stream, addr)) => {
                        let _ = stream.set_nodelay(true);
                        let acceptor = {
                            let guard = core.lock().map_err(|_| "server state poisoned".to_owned())?;
                            TlsAcceptor::from(Arc::clone(&guard.identity.server_config))
                        };
                        let connection_core = Arc::clone(&core);
                        let connection_shared = Arc::clone(&shared);
                        tokio::spawn(async move {
                            handle_connection(acceptor, stream, addr, connection_core, connection_shared).await;
                        });
                    }
                    Err(err) => {
                        tracing::warn!(event = "accept_error", error = %err);
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                }
            }
            command = commands.recv() => {
                match command {
                    Some(command) => {
                        let mut guard = core.lock().map_err(|_| "server state poisoned".to_owned())?;
                        guard.apply_command(command, &shared);
                    }
                    None => break,
                }
            }
        }
    }

    if let Some(mdns) = core
        .lock()
        .ok()
        .and_then(|guard| guard.mdns.as_ref().map(|m| m.daemon.clone()))
    {
        let _ = mdns.shutdown();
    }
    if let Ok(guard) = core.lock() {
        for slot in &guard.active_gamepads {
            guard.gamepads.reset(*slot);
        }
    }
    Ok(())
}

async fn handle_connection(
    acceptor: TlsAcceptor,
    stream: TcpStream,
    addr: SocketAddr,
    core: Arc<Mutex<ServerCore>>,
    shared: Arc<ServerShared>,
) {
    let tls_stream = match tokio::time::timeout(
        Duration::from_secs(PAIRING_TIMEOUT_SECS),
        acceptor.accept(stream),
    )
    .await
    {
        Ok(Ok(stream)) => stream,
        Ok(Err(err)) => {
            tracing::debug!(event = "tls_handshake_failed", address = %addr, error = %err);
            return;
        }
        Err(_) => {
            tracing::debug!(event = "tls_handshake_timeout", address = %addr);
            return;
        }
    };

    let mut stream = tls_stream;
    let first = match tokio::time::timeout(
        Duration::from_secs(PAIRING_TIMEOUT_SECS),
        read_frame(&mut stream),
    )
    .await
    {
        Ok(Ok(Some(envelope))) => envelope,
        Ok(Ok(None)) => return,
        Ok(Err(err)) => {
            tracing::debug!(event = "first_frame_error", address = %addr, error = %err);
            return;
        }
        Err(_) => return,
    };

    match first.message {
        Some(proto::control_envelope::Message::PairingRequest(request)) => {
            handle_pairing(stream, addr, request, core, shared).await;
        }
        Some(proto::control_envelope::Message::ClientHello(hello)) => {
            handle_session(stream, addr, hello, core, shared).await;
        }
        _ => {
            let _ = write_frame(
                &mut stream,
                &error_envelope(
                    "unexpected_message",
                    "Expected PairingRequest or ClientHello",
                ),
            )
            .await;
        }
    }
}

async fn handle_pairing(
    mut stream: TlsStream<TcpStream>,
    addr: SocketAddr,
    request: proto::PairingRequest,
    core: Arc<Mutex<ServerCore>>,
    shared: Arc<ServerShared>,
) {
    let device = request.device.clone().unwrap_or_default();
    let device_id = device.device_id.trim().to_owned();
    if device_id.is_empty()
        || device.display_name.trim().is_empty()
        || request.public_key.is_empty()
        || request.client_nonce.len() < 16
    {
        let _ = write_frame(
            &mut stream,
            &error_envelope(
                "invalid_request",
                "Pairing request is missing required fields",
            ),
        )
        .await;
        return;
    }
    if VerifyingKey::from_public_key_der(&request.public_key).is_err() {
        let _ = write_frame(
            &mut stream,
            &error_envelope(
                "invalid_key",
                "Client public key is not a valid EC P-256 key",
            ),
        )
        .await;
        return;
    }

    enum StartPairing {
        Started {
            pairing_id: String,
            host_nonce: Vec<u8>,
            reject_rx: oneshot::Receiver<()>,
            host_id: String,
            host_name: String,
        },
        RateLimited,
        Busy,
    }

    let start = {
        let mut guard = match core.lock() {
            Ok(guard) => guard,
            Err(_) => return,
        };
        let now = now_ms();
        if guard
            .rate_limits
            .get(&addr.ip())
            .is_some_and(|limit| limit.blocked_until_ms > now)
        {
            StartPairing::RateLimited
        } else {
            let replaceable = guard.pending.as_ref().is_some_and(|pending| {
                now > pending.expires_at
                    || pending
                        .request
                        .device
                        .as_ref()
                        .is_some_and(|device| device.device_id == device_id)
            });
            if guard.pending.is_some() && !replaceable {
                StartPairing::Busy
            } else {
                if let Some(old) = guard.pending.take() {
                    let _ = old.reject_tx.send(());
                }
                let pairing_id = Uuid::new_v4().to_string();
                let pin = pairing::generate_pin();
                let host_nonce = random_bytes(32);
                let (reject_tx, reject_rx) = oneshot::channel();
                guard.pending = Some(PendingPairing {
                    pairing_id: pairing_id.clone(),
                    pin,
                    request: request.clone(),
                    host_nonce: host_nonce.clone(),
                    expires_at: now + PAIRING_TTL_SECONDS * 1000,
                    address: addr,
                    reject_tx,
                });
                let host_id = guard.identity.host_id.clone();
                let host_name = guard.config.host_name.clone();
                guard.publish(&shared);
                StartPairing::Started {
                    pairing_id,
                    host_nonce,
                    reject_rx,
                    host_id,
                    host_name,
                }
            }
        }
    };

    let (pairing_id, host_nonce, mut reject_rx, host_id, host_name) = match start {
        StartPairing::Started {
            pairing_id,
            host_nonce,
            reject_rx,
            host_id,
            host_name,
        } => (pairing_id, host_nonce, reject_rx, host_id, host_name),
        StartPairing::RateLimited => {
            let _ = write_frame(
                &mut stream,
                &error_envelope("rate_limited", "Too many failed pairing attempts"),
            )
            .await;
            return;
        }
        StartPairing::Busy => {
            let _ = write_frame(
                &mut stream,
                &error_envelope("pairing_busy", "Another pairing request is already pending"),
            )
            .await;
            return;
        }
    };
    tracing::info!(
        event = "pairing_requested",
        device_id = %device_id,
        device_name = %device.display_name,
        address = %addr
    );

    let pending_msg = proto::PairingPending {
        pairing_id: pairing_id.clone(),
        expires_in_seconds: PAIRING_TTL_SECONDS as u32,
        host_nonce: host_nonce.clone(),
        host_id: host_id.clone(),
        host_name: host_name.clone(),
    };
    if write_frame(
        &mut stream,
        &wrap_message(proto::control_envelope::Message::PairingPending(
            pending_msg,
        )),
    )
    .await
    .is_err()
    {
        clear_pending_if(&core, &shared, &pairing_id);
        return;
    }

    #[allow(clippy::large_enum_variant)]
    enum Outcome {
        Frame(std::io::Result<Option<proto::ControlEnvelope>>),
        Rejected,
        Timeout,
    }
    let outcome = tokio::select! {
        frame = tokio::time::timeout(Duration::from_secs(PAIRING_TTL_SECONDS), read_frame(&mut stream)) => match frame {
            Ok(result) => Outcome::Frame(result),
            Err(_) => Outcome::Timeout,
        },
        _ = &mut reject_rx => Outcome::Rejected,
    };

    match outcome {
        Outcome::Rejected => {
            clear_pending_if(&core, &shared, &pairing_id);
            let _ = write_frame(
                &mut stream,
                &wrap_message(proto::control_envelope::Message::PairingResult(
                    pairing_rejected(&pairing_id, "rejected"),
                )),
            )
            .await;
            tracing::info!(event = "pairing_rejected", device_id = %device_id);
        }
        Outcome::Timeout => {
            clear_pending_if(&core, &shared, &pairing_id);
            let _ = write_frame(
                &mut stream,
                &wrap_message(proto::control_envelope::Message::PairingResult(
                    pairing_rejected(&pairing_id, "expired"),
                )),
            )
            .await;
            tracing::info!(event = "pairing_expired", device_id = %device_id);
        }
        Outcome::Frame(Ok(Some(envelope))) => match envelope.message {
            Some(proto::control_envelope::Message::PairingConfirm(confirm)) => {
                let result = {
                    let mut guard = match core.lock() {
                        Ok(guard) => guard,
                        Err(_) => return,
                    };
                    let result =
                        complete_pairing(&mut guard, addr, &device_id, &pairing_id, confirm);
                    guard.publish(&shared);
                    result
                };
                match result {
                    PairingCompletion::Approved(result) => {
                        tracing::info!(event = "pairing_approved", device_id = %device_id, address = %addr);
                        let _ = write_frame(
                            &mut stream,
                            &wrap_message(proto::control_envelope::Message::PairingResult(result)),
                        )
                        .await;
                    }
                    PairingCompletion::Rejected(reason) => {
                        tracing::info!(event = "pairing_failed", device_id = %device_id, reason = %reason, address = %addr);
                        let _ = write_frame(
                            &mut stream,
                            &wrap_message(proto::control_envelope::Message::PairingResult(
                                pairing_rejected(&pairing_id, &reason),
                            )),
                        )
                        .await;
                    }
                }
            }
            _ => {
                clear_pending_if(&core, &shared, &pairing_id);
                let _ = write_frame(
                    &mut stream,
                    &wrap_message(proto::control_envelope::Message::PairingResult(
                        pairing_rejected(&pairing_id, "unexpected_message"),
                    )),
                )
                .await;
            }
        },
        Outcome::Frame(_) => {
            clear_pending_if(&core, &shared, &pairing_id);
        }
    }
}

#[allow(clippy::large_enum_variant)]
enum PairingCompletion {
    Approved(proto::PairingResult),
    Rejected(String),
}

fn complete_pairing(
    core: &mut ServerCore,
    addr: SocketAddr,
    device_id: &str,
    pairing_id: &str,
    confirm: proto::PairingConfirm,
) -> PairingCompletion {
    let Some(pending) = core.pending.take() else {
        return PairingCompletion::Rejected("unknown_pairing".to_owned());
    };
    if pending.pairing_id != pairing_id || pending.pairing_id != confirm.pairing_id {
        core.pending = Some(pending);
        return PairingCompletion::Rejected("unknown_pairing".to_owned());
    }

    let now = now_ms();
    if now > pending.expires_at {
        return PairingCompletion::Rejected("expired".to_owned());
    }

    let key = pairing::pairing_key(
        &pending.pin,
        &pending.pairing_id,
        &pending.request.client_nonce,
        &pending.host_nonce,
    );
    let transcript = PairingTranscript {
        client_nonce: &pending.request.client_nonce,
        host_nonce: &pending.host_nonce,
        client_public_key: &pending.request.public_key,
        host_cert_fingerprint: &core.identity.cert_fingerprint,
        device_id,
    };
    let expected = pairing::pairing_proof(&key, ProofRole::Client, &transcript);
    if !pairing::verify_proof(&expected, &confirm.proof) {
        let limit = core.rate_limits.entry(addr.ip()).or_insert(RateLimit {
            failures: 0,
            blocked_until_ms: 0,
        });
        limit.failures += 1;
        if limit.failures >= MAX_FAILED_PAIRINGS {
            limit.blocked_until_ms = now + PAIRING_BLOCK_MS;
            limit.failures = 0;
        }
        return PairingCompletion::Rejected("invalid_pin".to_owned());
    }

    let host_proof = pairing::pairing_proof(&key, ProofRole::Host, &transcript);
    let device = pending.request.device.clone().unwrap_or_default();
    let trusted = TrustedDevice {
        device_id: device_id.to_owned(),
        display_name: device.display_name,
        platform: device.platform,
        app_version: device.app_version,
        public_key: pending.request.public_key.clone(),
        permissions: Permissions::default(),
        created_at_ms: now,
        last_seen_ms: now,
    };
    core.trust.upsert(trusted);
    if let Err(err) = core.trust.save() {
        tracing::error!(event = "trust_save_error", error = %err);
        return PairingCompletion::Rejected("storage_error".to_owned());
    }
    core.rate_limits.remove(&addr.ip());

    PairingCompletion::Approved(proto::PairingResult {
        pairing_id: pending.pairing_id,
        approved: true,
        reason: String::new(),
        host_public_key: core.identity.public_key_der.clone(),
        host_proof: host_proof.to_vec(),
        host_cert_fingerprint: core.identity.cert_fingerprint.to_vec(),
        host_id: core.identity.host_id.clone(),
        host_name: core.config.host_name.clone(),
    })
}

fn clear_pending_if(core: &Arc<Mutex<ServerCore>>, shared: &ServerShared, pairing_id: &str) {
    let Ok(mut guard) = core.lock() else {
        return;
    };
    let matches = guard
        .pending
        .as_ref()
        .is_some_and(|pending| pending.pairing_id == pairing_id);
    if matches {
        guard.pending = None;
        guard.publish(shared);
    }
}

async fn handle_session(
    stream: TlsStream<TcpStream>,
    addr: SocketAddr,
    hello: proto::ClientHello,
    core: Arc<Mutex<ServerCore>>,
    shared: Arc<ServerShared>,
) {
    let device = hello.device.clone().unwrap_or_default();
    let device_id = device.device_id.trim().to_owned();
    let client_nonce = hello.client_nonce.clone();
    let (mut reader, mut writer) = tokio::io::split(stream);

    if device_id.is_empty() || client_nonce.len() < 16 {
        let _ = write_frame(
            &mut writer,
            &error_envelope("invalid_request", "ClientHello is missing required fields"),
        )
        .await;
        return;
    }

    let setup = {
        let guard = match core.lock() {
            Ok(guard) => guard,
            Err(_) => return,
        };
        guard.trust.get(&device_id).cloned().map(|trusted| {
            let host_id = guard.identity.host_id.clone();
            let host_name = guard.config.host_name.clone();
            let host_nonce = random_bytes(32);
            let auth_nonce = random_bytes(32);
            let heartbeat_interval_ms = guard.config.heartbeat_interval_ms;
            let timeout_ms = guard.config.client_timeout_ms;
            let host_hello = proto::HostHello {
                host_id: host_id.clone(),
                device: Some(proto::DeviceInfo {
                    device_id: host_id.clone(),
                    display_name: host_name,
                    platform: "windows".to_owned(),
                    app_version: r2p_core::HOST_VERSION.to_owned(),
                    protocol_version: Some(r2p_protocol::protocol_version()),
                }),
                capabilities: Some(proto::Capabilities {
                    screen_stream: true,
                    audio_stream: true,
                    gamepad: true,
                    max_gamepad_slots: u32::from(MAX_GAMEPAD_SLOTS),
                    video_codecs: vec!["h264".to_owned()],
                    audio_codecs: vec!["opus".to_owned()],
                }),
                host_nonce: host_nonce.clone(),
                heartbeat_interval_ms,
            };
            let auth_challenge = proto::AuthChallenge {
                nonce: auth_nonce.clone(),
            };
            (
                trusted,
                host_id,
                host_nonce,
                auth_nonce,
                timeout_ms,
                host_hello,
                auth_challenge,
            )
        })
    };
    let Some((trusted, host_id, host_nonce, auth_nonce, timeout_ms, host_hello, auth_challenge)) =
        setup
    else {
        let _ = write_frame(
            &mut writer,
            &error_envelope("not_paired", "Device is not paired with this host"),
        )
        .await;
        return;
    };

    if write_frame(
        &mut writer,
        &wrap_message(proto::control_envelope::Message::HostHello(host_hello)),
    )
    .await
    .is_err()
    {
        return;
    }
    if write_frame(
        &mut writer,
        &wrap_message(proto::control_envelope::Message::AuthChallenge(
            auth_challenge,
        )),
    )
    .await
    .is_err()
    {
        return;
    }

    let response = tokio::time::timeout(
        Duration::from_secs(PAIRING_TIMEOUT_SECS),
        read_frame(&mut reader),
    )
    .await;
    let signature = match response {
        Ok(Ok(Some(envelope))) => match envelope.message {
            Some(proto::control_envelope::Message::AuthResponse(response)) => response.signature,
            _ => {
                let _ = write_frame(
                    &mut writer,
                    &error_envelope("auth_failed", "Expected AuthResponse"),
                )
                .await;
                return;
            }
        },
        _ => {
            let _ = write_frame(
                &mut writer,
                &error_envelope("auth_failed", "Authentication timed out"),
            )
            .await;
            return;
        }
    };

    let transcript = pairing::auth_transcript(
        &host_id,
        &device_id,
        &host_nonce,
        &client_nonce,
        &auth_nonce,
    );
    if !verify_signature(&trusted.public_key, &transcript, &signature) {
        tracing::warn!(event = "session_auth_failed", device_id = %device_id, address = %addr);
        let _ = write_frame(
            &mut writer,
            &error_envelope("auth_failed", "Invalid device signature"),
        )
        .await;
        return;
    }

    let client_id = Uuid::new_v4().to_string();
    let now = now_ms();
    let (tx, mut rx) = mpsc::unbounded_channel::<ConnectionOut>();
    {
        let mut guard = match core.lock() {
            Ok(guard) => guard,
            Err(_) => return,
        };
        let session = ClientSession {
            client_id: client_id.clone(),
            device_id: device_id.clone(),
            display_name: trusted.display_name.clone(),
            platform: trusted.platform.clone(),
            address: addr.to_string(),
            permissions: trusted.permissions,
            muted: false,
            connected_at_ms: now,
            last_seen_ms: now,
            held_inputs: HeldInputs::default(),
            input_mode: InputMode::Desktop,
        };
        guard.registry.add_client(session);
        guard
            .clients
            .insert(client_id.clone(), ClientRuntime { tx: tx.clone() });
        guard.trust.update_last_seen(&device_id, now);
        guard.persist_connected_permissions();
        let _ = guard.trust.save();
        guard.broadcast_session_state();
        if let Some(media) = guard.media.as_ref() {
            let offer = media.media_offer();
            let _ = tx.send(ConnectionOut::Message(wrap_message(
                proto::control_envelope::Message::MediaOffer(offer),
            )));
        }
        guard.publish(&shared);
    }
    tracing::info!(event = "client_connected", client_id = %client_id, device_id = %device_id, address = %addr);

    let writer_task = tokio::spawn(async move {
        while let Some(out) = rx.recv().await {
            match out {
                ConnectionOut::Message(envelope) => {
                    if write_frame(&mut writer, &envelope).await.is_err() {
                        break;
                    }
                }
                ConnectionOut::Close => break,
            }
        }
        let _ = writer.shutdown().await;
    });

    loop {
        let next =
            tokio::time::timeout(Duration::from_millis(timeout_ms), read_frame(&mut reader)).await;
        match next {
            Err(_) => {
                tracing::info!(event = "client_timeout", client_id = %client_id);
                let _ = tx.send(ConnectionOut::Message(wrap_message(
                    proto::control_envelope::Message::DisconnectNotice(proto::DisconnectNotice {
                        reason: "timeout".to_owned(),
                    }),
                )));
                let _ = tx.send(ConnectionOut::Close);
                break;
            }
            Ok(Ok(None)) => break,
            Ok(Err(err)) => {
                tracing::debug!(event = "client_read_error", client_id = %client_id, error = %err);
                break;
            }
            Ok(Ok(Some(envelope))) => match envelope.message {
                Some(proto::control_envelope::Message::Heartbeat(heartbeat)) => {
                    let recv_ms = now_ms();
                    {
                        let mut guard = match core.lock() {
                            Ok(guard) => guard,
                            Err(_) => break,
                        };
                        let _ = guard.registry.heartbeat(&client_id, recv_ms);
                    }
                    let ack = proto::HeartbeatAck {
                        sequence: heartbeat.sequence,
                        host_time_ms: now_ms(),
                        host_recv_time_ms: recv_ms,
                    };
                    if tx
                        .send(ConnectionOut::Message(wrap_message(
                            proto::control_envelope::Message::HeartbeatAck(ack),
                        )))
                        .is_err()
                    {
                        break;
                    }
                }
                Some(proto::control_envelope::Message::Input(input)) => {
                    let mut guard = match core.lock() {
                        Ok(guard) => guard,
                        Err(_) => break,
                    };
                    let _ = guard.registry.heartbeat(&client_id, now_ms());
                    handle_input(&mut guard, &client_id, input);
                    guard.publish(&shared);
                }
                Some(proto::control_envelope::Message::MediaReady(ready)) => {
                    if let Ok(port) = u16::try_from(ready.udp_port)
                        && port > 0
                    {
                        let endpoint = SocketAddr::new(addr.ip(), port);
                        let mut guard = match core.lock() {
                            Ok(guard) => guard,
                            Err(_) => break,
                        };
                        let _ = guard.registry.heartbeat(&client_id, now_ms());
                        if let Some(media) = guard.media.as_mut() {
                            media.register_endpoint(client_id.clone(), endpoint);
                        }
                        guard.publish(&shared);
                        tracing::info!(event = "media_ready", client_id = %client_id, endpoint = %endpoint);
                    }
                }
                Some(proto::control_envelope::Message::MediaFeedback(feedback)) => {
                    let mut guard = match core.lock() {
                        Ok(guard) => guard,
                        Err(_) => break,
                    };
                    let _ = guard.registry.heartbeat(&client_id, now_ms());
                    if let Some(media) = guard.media.as_ref() {
                        media.apply_feedback(feedback);
                    }
                    guard.publish(&shared);
                }
                Some(proto::control_envelope::Message::InputModeChange(change)) => {
                    let mode = match proto::InputMode::try_from(change.mode) {
                        Ok(proto::InputMode::Gamepad) => InputMode::Gamepad,
                        _ => InputMode::Desktop,
                    };
                    let mut guard = match core.lock() {
                        Ok(guard) => guard,
                        Err(_) => break,
                    };
                    let _ = guard.registry.heartbeat(&client_id, now_ms());
                    match guard.registry.set_input_mode(&client_id, mode) {
                        Ok(released) => {
                            if !released.is_empty() {
                                log_released_one(&client_id, &released);
                            }
                            guard.reconcile_gamepads();
                            guard.broadcast_session_state();
                            guard.publish(&shared);
                            tracing::info!(event = "input_mode_changed", client_id = %client_id, mode = ?mode);
                        }
                        Err(err) => {
                            tracing::debug!(event = "input_mode_error", client_id = %client_id, error = %err);
                        }
                    }
                }
                Some(proto::control_envelope::Message::DisconnectNotice(_)) => break,
                _ => {}
            },
        }
    }

    let _ = tx.send(ConnectionOut::Close);
    drop(tx);
    let _ = tokio::time::timeout(Duration::from_secs(1), writer_task).await;

    let mut guard = match core.lock() {
        Ok(guard) => guard,
        Err(_) => return,
    };
    guard.clients.remove(&client_id);
    if let Some(media) = guard.media.as_mut() {
        media.remove_endpoint(&client_id);
    }
    if let Some((session, released)) = guard.registry.remove_client(&client_id) {
        if !released.is_empty() {
            log_released_one(&session.client_id, &released);
        }
        guard.trust.update_last_seen(&session.device_id, now_ms());
        guard.persist_connected_permissions();
        let _ = guard.trust.save();
        guard.reconcile_gamepads();
        guard.broadcast_session_state();
        guard.publish(&shared);
        tracing::info!(event = "client_disconnected", client_id = %client_id, device_id = %session.device_id, address = %addr);
    }
}

fn handle_input(core: &mut ServerCore, client_id: &str, input: proto::InputMessage) {
    let Some(payload) = input.payload else {
        return;
    };
    match payload {
        proto::input_message::Payload::MouseMove(movement) => {
            if core.registry.allows_mouse(client_id)
                && let Err(err) =
                    r2p_input_windows::inject_mouse_move(movement.delta_x, movement.delta_y)
            {
                tracing::warn!(event = "input_inject_error", client_id = %client_id, error = %err);
            }
        }
        proto::input_message::Payload::MouseButton(button) => {
            let held = HeldInput::MouseButton(button.button as u8);
            if button.pressed {
                match core.registry.record_held_input(client_id, held) {
                    Ok(true) => {
                        if let Err(err) =
                            r2p_input_windows::inject_mouse_button(button.button as u8, true)
                        {
                            tracing::warn!(event = "input_inject_error", client_id = %client_id, error = %err);
                        }
                        tracing::debug!(event = "input_accepted", client_id = %client_id, kind = "mouse_button");
                    }
                    Ok(false) => {
                        tracing::debug!(event = "input_blocked", client_id = %client_id, kind = "mouse_button");
                    }
                    Err(err) => {
                        tracing::debug!(event = "input_error", client_id = %client_id, error = %err);
                    }
                }
            } else if core
                .registry
                .release_held_input(client_id, &held)
                .unwrap_or(false)
            {
                let _ = r2p_input_windows::inject_mouse_button(button.button as u8, false);
            }
        }
        proto::input_message::Payload::MouseWheel(wheel) => {
            if core.registry.allows_mouse(client_id)
                && let Err(err) =
                    r2p_input_windows::inject_mouse_wheel(wheel.delta_x, wheel.delta_y)
            {
                tracing::warn!(event = "input_inject_error", client_id = %client_id, error = %err);
            }
        }
        proto::input_message::Payload::Key(key) => {
            let held = HeldInput::Key(key.code.clone());
            if key.pressed {
                match core.registry.record_held_input(client_id, held) {
                    Ok(true) => {
                        if let Err(err) = r2p_input_windows::inject_key(&key.code, true) {
                            tracing::warn!(event = "input_inject_error", client_id = %client_id, error = %err);
                        }
                        tracing::debug!(event = "input_accepted", client_id = %client_id, kind = "key");
                    }
                    Ok(false) => {
                        tracing::debug!(event = "input_blocked", client_id = %client_id, kind = "key");
                    }
                    Err(err) => {
                        tracing::debug!(event = "input_error", client_id = %client_id, error = %err);
                    }
                }
            } else if core
                .registry
                .release_held_input(client_id, &held)
                .unwrap_or(false)
            {
                let _ = r2p_input_windows::inject_key(&key.code, false);
            }
        }
        proto::input_message::Payload::Text(text) => {
            if core.registry.allows_keyboard(client_id)
                && let Err(err) = r2p_input_windows::inject_text(&text.text)
            {
                tracing::warn!(event = "input_inject_error", client_id = %client_id, error = %err);
            }
        }
        proto::input_message::Payload::Gamepad(state) => {
            if let Some(slot) = core.registry.gamepad_input_slot(client_id) {
                let axis = |index: usize| state.axes.get(index).copied().unwrap_or(0.0);
                let input = GamepadState {
                    buttons: state.buttons,
                    dpad: state.dpad,
                    left_x: axis(0),
                    left_y: axis(1),
                    right_x: axis(2),
                    right_y: axis(3),
                    left_trigger: state.left_trigger,
                    right_trigger: state.right_trigger,
                }
                .clamped();
                core.gamepads.submit(slot, input);
            } else {
                tracing::debug!(event = "input_blocked", client_id = %client_id, kind = "gamepad");
            }
        }
    }
}

fn verify_signature(public_key_der: &[u8], message: &[u8], signature_der: &[u8]) -> bool {
    let Ok(verifying_key) = VerifyingKey::from_public_key_der(public_key_der) else {
        return false;
    };
    let Ok(signature) = Signature::from_der(signature_der) else {
        return false;
    };
    verifying_key.verify(message, &signature).is_ok()
}

fn client_summary(client: &ClientSession) -> proto::ClientSummary {
    proto::ClientSummary {
        client_id: client.client_id.clone(),
        device: Some(proto::DeviceInfo {
            device_id: client.device_id.clone(),
            display_name: client.display_name.clone(),
            platform: client.platform.clone(),
            app_version: String::new(),
            protocol_version: Some(r2p_protocol::protocol_version()),
        }),
        permissions: Some(permissions_to_proto(client.permissions)),
        input_mode: proto::InputMode::Desktop as i32,
        muted: client.muted,
    }
}

fn permissions_to_proto(permissions: Permissions) -> proto::ClientPermissions {
    proto::ClientPermissions {
        mouse: permissions.mouse,
        keyboard: permissions.keyboard,
        gamepad: permissions.gamepad,
        gamepad_slot: u32::from(permissions.gamepad_slot),
    }
}

fn register_with_daemon(
    daemon: &ServiceDaemon,
    host_name: &str,
    host_id: &str,
    port: u16,
) -> Result<String, String> {
    let short = &host_id[..host_id.len().min(8)];
    let host_fqdn = format!("r2p-{short}.local.");
    let instance = if host_name.trim().is_empty() {
        "r2p host"
    } else {
        host_name.trim()
    };
    let port_string = port.to_string();
    let props = [
        ("id", host_id),
        ("name", instance),
        ("proto", "1"),
        ("port", port_string.as_str()),
    ];
    let info = ServiceInfo::new(SERVICE_TYPE, instance, &host_fqdn, "", port, &props[..])
        .map_err(|err| err.to_string())?
        .enable_addr_auto();
    let fullname = info.get_fullname().to_owned();
    daemon.register(info).map_err(|err| err.to_string())?;
    Ok(fullname)
}

fn log_released(released: &[ReleasedInputs]) {
    for entry in released {
        log_released_one(&entry.client_id, &entry.inputs);
    }
}

fn log_released_one(client_id: &str, inputs: &[HeldInput]) {
    r2p_input_windows::release_held_inputs(inputs);
    tracing::info!(
        event = "inputs_released",
        client_id = %client_id,
        count = inputs.len(),
        "released held inputs"
    );
}

fn wrap_message(message: proto::control_envelope::Message) -> proto::ControlEnvelope {
    proto::ControlEnvelope {
        message: Some(message),
    }
}

fn error_envelope(code: &str, message: &str) -> proto::ControlEnvelope {
    wrap_message(proto::control_envelope::Message::Error(proto::Error {
        code: code.to_owned(),
        message: message.to_owned(),
    }))
}

fn pairing_rejected(pairing_id: &str, reason: &str) -> proto::PairingResult {
    proto::PairingResult {
        pairing_id: pairing_id.to_owned(),
        approved: false,
        reason: reason.to_owned(),
        host_public_key: Vec::new(),
        host_proof: Vec::new(),
        host_cert_fingerprint: Vec::new(),
        host_id: String::new(),
        host_name: String::new(),
    }
}

fn random_bytes(len: usize) -> Vec<u8> {
    use rand::RngCore;

    let mut bytes = vec![0u8; len];
    rand::rng().fill_bytes(&mut bytes);
    bytes
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}
