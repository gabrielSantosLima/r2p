# r2p Architecture

## Status

- **Foundation architecture:** accepted.
- **Transport and protocol stack:** accepted in [ADR 0001](adr/0001-transport.md) (Spike A).
- **Media capture and streaming pipeline:** accepted in [ADR 0002](adr/0002-media-pipeline.md) (Spike B).
- **Windows virtual gamepad backend:** accepted in [ADR 0003](adr/0003-virtual-gamepad.md) (Spike C).

## Overview

r2p is a local-network remote control system composed of:

- a **host** written in Rust for Windows;
- an **Android client** written in Kotlin;
- a versioned protocol shared between them.

The host advertises itself on the local network, pairs trusted devices, manages
multiple connected clients, streams the primary display and system audio, and
injects remote inputs into Windows.

### MVP scope

- Local-network connections only.
- Windows host only.
- Android client only.
- Host discovery with manual IP fallback.
- Pairing with host approval and a six-digit PIN.
- Multiple clients connected to the same host.
- Host-visible client identity and per-client permissions.
- Desktop control: trackpad/mouse, keyboard/text, modifiers, shortcuts and
  media/system shortcuts.
- Screen streaming (primary display) and system audio streaming.
- Game mode: per-client XInput virtual gamepad, up to four slots, touch
  layouts, layout editor, per-game profiles, sensitivity/deadzone and rumble.
- Session management, heartbeat, reconnection and input release on disconnect.

### Out of scope

- Internet/WAN connections, relays, NAT traversal and cloud accounts.
- iOS and macOS ports.
- Windows login screen and UAC control.
- Multi-monitor capture in the MVP.
- Microphone/voice chat.
- Application code for the product phases (this document defines architecture
  only).

### Low-priority roadmap

- Desktop client for PC-to-PC connections.
- Multi-monitor capture.
- Wake-on-LAN, clipboard sync and file transfer.

## System context

```text
┌──────────────────────── Android Client (Kotlin) ────────────────────────┐
│ UI (Compose, MVVM)                                                      │
│ Discovery │ Session │ Input Surfaces │ Media Player │ Local Store       │
└───────────────────────────────┬─────────────────────────────────────────┘
                                │ Local network
        Control/input channel   │   Media channel (video + audio)
                                │
┌───────────────────────────────┴─────────────────────────────────────────┐
│                         Host (Rust, Windows)                           │
│ Host UI (tray + egui/eframe) │ Discovery │ Session Manager             │
│ Security/Trust │ Protocol │ Input Router │ Storage │ Diagnostics        │
│                                                                        │
│ Input adapters: DesktopInput (Windows), VirtualGamepad (Spike C)       │
│ Media adapters: VideoCapture, AudioCapture, Encoders, Streamer (Spike B)│
└────────────────────────────────────────────────────────────────────────┘
```

MVP assumption: a client connects to one host at a time; a host accepts
multiple clients concurrently.

## Host architecture

The host follows a ports-and-adapters structure. Domain logic must not depend on
Windows APIs, UI frameworks or the chosen transport.

### Domain core

- Device identity and trust.
- Client sessions and permissions.
- Mouse/keyboard ownership policy.
- Gamepad slot assignment.
- Input routing and input release rules.
- Pairing, session and reconnection state machines.
- Protocol message validation and capability negotiation.

### Ports

- `Discovery`
- `ControlChannel`
- `MediaChannel`
- `VideoCapture`
- `AudioCapture`
- `VideoEncoder`
- `AudioEncoder`
- `DesktopInput`
- `VirtualGamepad`
- `TrustStore`
- `HostUi`
- `Clock`

### Adapters

- Discovery: mDNS/DNS-SD advertisement plus manual IP fallback.
- Control/media transport: hybrid TLS/TCP for control/input plus encrypted UDP
  for media and continuous state (ADR 0001), with `TCP_NODELAY`.
- Capture/encode/streaming: native Windows Graphics Capture/DXGI plus WASAPI
  loopback, FFmpeg/libavcodec H.264 hardware encoding with software fallback and
  Opus, and Android MediaCodec/AudioTrack (ADR 0002).
- Desktop input: Windows input injection.
- Virtual gamepad: HIDMaestro (up to four XInput controllers) through a
  privileged Windows service installed once from the host, with an on-demand
  elevated .NET 10 helper fallback (ADR 0003, ADR 0004).
- UI: native tray icon plus an `egui/eframe` settings/status window.
- Persistence: host configuration, trusted devices and permissions in the
  application data directory.
- Diagnostics: local structured logs and metrics.

The host UI, network, streaming and desktop input run in the normal user
session. The host does not control the Windows login screen or UAC prompts.
The HIDMaestro helper can run as a privileged Windows service installed once
from the host with a single administrator approval. The service owns the
driver and virtual controllers and listens on a local named pipe; after it is
installed, gamepad mode starts without UAC prompts. If the service is not
installed, the host falls back to spawning the helper elevated through UAC when
gamepad mode starts.

## Android client architecture

The client uses Kotlin, Jetpack Compose, MVVM and Coroutines/Flow.

### Layers

- **Presentation:** discovery, pairing, session, input surfaces, layout/profile
  editor, settings and diagnostics.
- **Domain/session:** connection state, permissions, active input mode, gamepad
  slot state and local profiles.
- **Data/adapters:** mDNS/`NsdManager`, selected transport, media decoder and
  renderer, local storage, foreground session service.

### Responsibilities

- Discover hosts on the LAN and connect by manual IP when needed.
- Request the Android 17 runtime `ACCESS_LOCAL_NETWORK` permission before
  accessing the local network (required when targeting API 37).
- Pair with the host using the six-digit PIN flow.
- Keep the active session alive in a foreground service with a notification.
- Provide input surfaces:
  - trackpad/mouse: cursor, left/right click, drag, scroll and gestures;
  - keyboard/text: virtual keyboard, text input, modifiers and shortcuts;
  - media/system shortcuts;
  - gamepad: sticks, buttons, D-pad, triggers and rumble feedback.
- Decode and render host video with hardware acceleration and play host audio.
- Store trusted hosts, layouts, per-game profiles and settings locally.
- Release all held inputs when the user leaves, the app goes to background as
  defined by session policy, the screen locks, or the connection drops.

Layouts and per-game profiles live on the client. The host only receives
normalized input state.

## Protocol

### Discovery

- mDNS/DNS-SD service advertisement for hosts on the local network.
- Manual IP fallback in the client.
- Discovery exposes only non-sensitive metadata: host ID, display name,
  protocol version and port.
- No secrets or pairing data are advertised.

### Control and input messages

Control and input messages use Protobuf with a versioned schema:

```text
protocol/
  r2p/v1/
    common.proto
    pairing.proto
    session.proto
    input.proto
```

Schema rules:

- Field numbers are never reused.
- Changes are additive within a protocol version.
- The handshake negotiates protocol version, app version, capabilities, codecs,
  maximum resolution/FPS, gamepad slots and supported features.
- Every session/input message is associated with a `client_id` and session.
- Discrete input events must not be lost.
- Continuous input state may use sequence numbers and latest-state-wins
  semantics.
- Media feedback (RTT, packet loss, decoded FPS, keyframe requests) travels on
  the control channel.

### Media packets

Media packets use a compact binary header instead of Protobuf:

- stream ID;
- sequence number;
- timestamp;
- frame ID;
- flags;
- payload.

Exact packetization and transport are selected by Spikes A and B.

## Identity, pairing and security

### Device identity

- Each client generates a persistent device ID, display name and key pair on
  first run.
- The host has its own identity key pair.
- Trusted devices are stored on the host with public key, display name,
  permissions and last-seen metadata.

### Pairing flow

1. Client sends a pairing request with device ID, display name and public key.
2. Host shows a pending request and a six-digit PIN with an expiration time.
3. The user enters the PIN on the client; the client proves possession of it.
4. Host confirms and stores the device as trusted.
5. Later connections authenticate using the trusted device key, without a new
   PIN.

Pairing attempts are rate-limited. If the host revoked or blocked a device,
reconnection is rejected.

### Channel security

- Control/input and media channels are encrypted.
- Subsequent sessions use mutual authentication based on trusted device keys.
- Secrets and private keys are never written to logs or diagnostics.
- The exact cryptographic protocol and transport binding are part of Spike A
  and ADR 0001.

### Permissions and safety

- Default permissions are denied until granted by the host.
- In game mode, remote keyboard and mouse access is disabled by default.
- The host can pause or revoke all remote input immediately.
- Disconnecting, timing out, revoking or pausing releases all held inputs.
- The host can mute, kick, rename, block and reassign slots per client.

## Sessions and multi-client policy

- The host maintains a registry of connected clients with identity, address,
  input mode, permissions, gamepad slot and connection time.
- A single client owns mouse/keyboard control at a time; the host grants and
  revokes ownership.
- Each client has an independent gamepad slot.
- Host physical controllers fill XInput slots first; remote clients fill the
  next available slots in connection order. The host can reassign or mute.
- Maximum of four XInput gamepad slots.
- Heartbeat and reconnection are managed per client.
- Permission changes and session commands take effect before further inputs are
  applied.

## Input model

### Desktop input

- Mouse movement, left/right click, drag, scroll and gestures.
- Text input and virtual keyboard.
- Modifiers and keyboard shortcuts.
- Media/system shortcuts.

Discrete events (key down/up, button clicks, wheel steps, text) are delivered
reliably. Continuous movement can be sequenced with latest-state semantics.

### Gamepad input

- Normalized gamepad state: buttons, sticks, D-pad and analog triggers.
- Per-client virtual XInput controller.
- Client-side touch layout, layout editor and per-game profiles.
- Rumble feedback from the host to the client when supported by the backend.
- The host input dispatcher is serialized to prevent interleaving and stuck
  state across clients.

## Media pipeline

The media pipeline is defined behind interfaces. The implementation is selected
by [ADR 0002](adr/0002-media-pipeline.md).

### Implementation

- Capture the primary display (entire desktop) on Windows with native Windows
  Graphics Capture/DXGI.
- Capture system audio only with WASAPI loopback.
- Encode video with FFmpeg/libavcodec H.264 hardware encoders (NVENC/AMF/QSV/MF)
  and `libx264` fallback; encode audio with Opus.
- Adaptive quality driven by client feedback: bitrate, resolution and frame rate
  may be adjusted based on RTT, loss and decoded frame rate.
- Android decodes video with hardware MediaCodec and renders to a surface; audio
  is decoded and played with AudioTrack.

Phase 1 deliverables from Spike B:

- optimize native capture/encoding to reach 1080p60 without the full-frame CPU
  copy/scale bottleneck;
- complete end-to-end Opus audio streaming, playback and A/V synchronization.

## Concurrency and reliability

### Host

- Async runtime for networking and session management.
- Dedicated tasks/threads for video capture, audio capture, encoding and
  streaming.
- A single serialized input dispatcher owns OS input injection.
- Bounded queues: video may drop frames under pressure; discrete input events
  must not be silently dropped.
- Graceful shutdown stops capture, releases inputs, notifies clients and closes
  sockets.

### Client

- Foreground service owns network, decoder and audio playback during a session.
- Gamepad state is sampled at a fixed rate; discrete events are sent
  immediately.
- Video/audio decode runs off the UI thread; UI observes state.
- Losing connection, backgrounding or locking the screen triggers input release
  according to session policy.

## Persistence

### Host

- Configuration and settings.
- Trusted devices and per-device permissions.
- No layouts or per-game profiles required on the host.

### Client

- Trusted hosts.
- Input layouts and per-game profiles.
- Local settings and diagnostics preferences.

## Observability and diagnostics

- Structured local logs with session and client identifiers.
- Metrics: control RTT, packet loss, bitrate, encode/decode FPS, input queue
  depth and end-to-end latency where measurable.
- Diagnostics export excludes keys, PINs and other secrets.
- No telemetry leaves the local network.

## Testing strategy

- Domain and protocol unit tests.
- Shared protocol fixtures and contract tests between Rust and Kotlin.
- Fake adapters for capture, encoding, input injection and gamepad backends.
- Loopback integration tests with simulated packet loss and latency.
- Windows integration tests for capture and input injection.
- Android instrumented tests for UI, session lifecycle and input surfaces.
- Manual compatibility matrix for games and XInput behavior.

## Repository layout

```text
protocol/      shared Protobuf schemas and protocol documentation
host/          Rust workspace and Windows adapters
client/        Android application
docs/          architecture, ADRs and protocol documentation
docs/adr/      architecture decision records
```

## Technical spikes

The spikes were completed on 2026-12-18 as throwaway prototypes. Results are
recorded in [docs/spikes/](spikes/) and the decisions were accepted in ADR 0001,
ADR 0002 and ADR 0003.

- [Spike A results](spikes/spike-a-transport.md)
- [Spike B results](spikes/spike-b-media.md)
- [Spike C results](spikes/spike-c-gamepad.md)

### Spike A - Transport and security

Candidates:

1. Hybrid TLS/TCP for control/input plus encrypted UDP for media.
2. QUIC for all channels.
3. WebRTC for media plus TLS/WebSocket for control/input.

Validation targets:

- input latency on LAN: p95 <= 15 ms;
- 1080p60 video end-to-end latency: p95 <= 100 ms;
- zero stuck inputs on disconnect;
- reconnect and permission revocation behavior;
- Android integration effort, CPU/battery impact, dependencies and licenses.

See [ADR 0001](adr/0001-transport.md).

### Spike B - Media pipeline

Candidates:

1. Native Windows APIs: Windows Graphics Capture/DXGI + WASAPI loopback +
   Media Foundation hardware H.264 with software fallback + Opus; Android
   MediaCodec + AudioTrack.
2. FFmpeg for capture/encode with the same Android decode path.
3. GStreamer pipeline.

Validation targets:

- 1080p60 capture and encode on the primary display;
- system audio capture and Opus encoding;
- glass-to-glass latency, CPU/GPU usage, quality and bitrate control;
- hardware encoder coverage (NVIDIA/AMD/Intel) and software fallback;
- packaging size, licensing and integration effort.

See [ADR 0002](adr/0002-media-pipeline.md).

### Spike C - Windows virtual gamepad

Shortlisted candidate: **HIDMaestro** (MIT, UMDF2/VHF on x64, C# SDK). The spike
must validate:

- installation, upgrade and uninstallation;
- creation of up to four virtual XInput controllers;
- game/API compatibility, rumble and input release on crash/close;
- integration with the Rust host through IPC, CLI or FFI;
- licensing, Windows version support and ARM64 implications.

Other candidates evaluated during architecture research are recorded in
[ADR 0003](adr/0003-virtual-gamepad.md).

## Decision summary

| Area | Decision |
| --- | --- |
| Host language/platform | Rust, Windows MVP |
| Client platform | Android/Kotlin MVP |
| Host UI | Native tray + egui/eframe |
| Client UI | Jetpack Compose + MVVM + Coroutines/Flow |
| Control/input encoding | Protobuf v1, versioned schema |
| Media encoding | Binary packet header; codecs baseline H.264 + Opus |
| Discovery | mDNS/DNS-SD + manual IP fallback |
| Pairing | Host approval + six-digit PIN, trusted device keys |
| Multi-client | Multiple clients; one mouse/keyboard owner; independent gamepad slots |
| Gamepad slots | XInput, up to four; host physical controllers first |
| Transport | Hybrid TLS/TCP + encrypted UDP (ADR 0001) |
| Media pipeline | Native WGC/DXGI + WASAPI loopback + FFmpeg/libavcodec H.264/Opus + Android MediaCodec/AudioTrack (ADR 0002) |
| Virtual gamepad backend | HIDMaestro via privileged Windows service installed once, with on-demand elevated .NET 10 helper fallback (ADR 0003, ADR 0004) |
| Out of scope | WAN/cloud, iOS/macOS, login/UAC, multi-monitor, microphone/voice chat |
