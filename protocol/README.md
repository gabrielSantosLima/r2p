# r2p protocol

Shared Protocol Buffers v1 schemas for the r2p host and Android client.

## Layout

```text
protocol/r2p/v1/
  common.proto   version, device info, capabilities, shared errors
  pairing.proto  host-approved pairing with a six-digit PIN
  session.proto  handshake, auth challenge, permissions, state and heartbeat
  input.proto    desktop and gamepad input messages
  gamepad.proto  gamepad rumble feedback and input mode changes
  media.proto    media offer, UDP receiver readiness and adaptive feedback
  control.proto  length-prefixed ControlEnvelope for the TLS/TCP channel
```

## Media channel

Video (H.264 Annex B access units) and audio (Opus packets, plus an OpusHead
config packet) are sent over UDP with AES-256-GCM. The 32-byte media key is
delivered per session in `MediaOffer` over the authenticated TLS/TCP control
channel; video and audio keys are derived with HMAC-SHA256 labels
`r2p-media-video-v1` and `r2p-media-audio-v1`.

Each UDP packet has a 28-byte big-endian header:

```text
0  magic        u16   0x5232
2  version      u8    1
3  kind         u8    1 = video, 2 = audio
4  flags        u8    bit 0 = keyframe, bit 1 = audio config
5  reserved     u8    0
6  sequence     u32   per-stream packet sequence
10 timestamp_us u64   host epoch timestamp in microseconds
18 frame_id     u32   video frame / audio packet id
22 frag_index   u16
24 frag_count   u16
26 payload_len  u16   ciphertext length including the 16-byte GCM tag
```

The header is authenticated as AAD. The 12-byte GCM nonce is
`0x00000000 || sequence_u32_be || 0x00000000`. Video access units are split
into fragments of at most 1200 plaintext bytes, each encrypted and authenticated
independently, and reassembled by `frame_id` on the client.

After session authentication the host sends `MediaOffer` with the media key, UDP
port and codec parameters. The client binds its UDP receiver and replies with
`MediaReady` carrying its own UDP port; the host then starts the capture and
encode pipelines. Audio starts with an OpusHead config packet marked with
`flags` bit 1. The client reports `MediaFeedback` (RTT, packet loss, decoded
fps, target bitrate and keyframe requests) over the control channel, and the
host adapts the video bitrate between 2 and 10 Mbps.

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
- **Input:** the client sends ordered `InputMessage` envelopes (mouse move,
  buttons, wheel, key events, text and gamepad state). The host checks mouse
  and keyboard permissions and single-owner rules, injects the event with
  Windows `SendInput`, and releases held inputs on permission revoke, pause,
  mute, kick, revocation or disconnect.
- **Gamepad:** `GamepadState` carries `slot`, `axes = [left_x, left_y, right_x,
  right_y]` in `[-1, 1]` (`+x` right, `+y` down), `buttons` and `dpad`
  bitmasks, and analog `left_trigger` / `right_trigger` in `[0, 1]`. Button
  bits are A=1, B=2, X=4, Y=8, LB=16, RB=32, Back=64, Start=128, LS=256,
  RS=512, Guide=1024; D-pad bits are Up=1, Down=2, Left=4, Right=8. The client
  sends `InputModeChange` when entering or leaving gamepad mode; mouse and
  keyboard are blocked while the client is in gamepad mode. The host assigns
  slots 1–4 after physical controllers, creates the virtual controller when
  the client enters gamepad mode, forwards rumble in `GamepadRumble`, and
  releases/removes controllers on mute, pause, revoke or disconnect.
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
