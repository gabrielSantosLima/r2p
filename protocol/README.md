# r2p protocol

Shared Protocol Buffers v1 schemas for the r2p host and Android client.

## Layout

```text
protocol/r2p/v1/
  common.proto   version, device info, capabilities, shared errors
  pairing.proto  host-approved pairing with a six-digit PIN
  session.proto  handshake, auth challenge, permissions, state and heartbeat
  input.proto    desktop and gamepad input messages
  control.proto  length-prefixed ControlEnvelope for the TLS/TCP channel
```

## Control channel

The control channel is TLS/TCP. Each message is a 4-byte big-endian length
prefix followed by a serialized `ControlEnvelope` (maximum 1 MiB).

- **Pairing:** the client sends `PairingRequest`; the host shows a six-digit PIN
  locally and replies with `PairingPending`. The client sends `PairingConfirm`
  with an HMAC-SHA256 proof bound to the PIN, both nonces, the client public key,
  the host certificate fingerprint and the device ID. The host replies with
  `PairingResult` and a matching host proof.
- **Session:** the client sends `ClientHello`; the host replies with `HostHello`
  and `AuthChallenge`. The trusted client signs the authentication transcript
  with its EC P-256 device key and sends `AuthResponse`. The host verifies it
  against the stored trusted device key before sending `SessionState`.
- **Keepalive:** `Heartbeat` / `HeartbeatAck`; `DisconnectNotice` explains a
  kick, revocation or timeout.
- **TLS identity:** the host uses a self-signed EC P-256 certificate persisted
  in its config directory. Clients pin the SHA-256 fingerprint of the host
  certificate learned during pairing. The certificate private key stays on the
  host; the client device key stays in the Android Keystore.

## Code generation

- **Host:** `host/crates/r2p-protocol/build.rs` compiles these schemas with
  `prost-build` and the vendored `protoc` binary from `protoc-bin-vendored`.
- **Client:** the Gradle `:app` build generates Java lite classes from the same
  files into `client/app/build/generated/source/proto/main/java`.

Generated code is not committed.

## Schema rules

- The protobuf package stays `r2p.v1` for the v1 protocol line.
- Field numbers are never reused.
- Changes within a version are additive.
- Messages carry a `client_id` or session context where required by the
  architecture in [`docs/ARCHITECTURE.md`](../docs/ARCHITECTURE.md).
- Media packets use the compact binary header described in ADR 0001 and are not
  defined in these Protobuf schemas.
