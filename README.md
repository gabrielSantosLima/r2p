<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
  <img src="assets/logo.svg" alt="r2p" width="160" />
</picture>

# r2p

A client-host system to control a PC from a phone over a local network.

[![Release](https://img.shields.io/github/v/release/gabrielSantosLima/r2p?label=release)](https://github.com/gabrielSantosLima/r2p/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

</div>

r2p is a local-network remote control system made of a Rust host for Windows and
an Android client written in Kotlin. It is designed to let a phone discover a PC
on the same network, pair with it, stream the primary display and system audio,
and control the desktop or act as a virtual gamepad.

> **Status:** gamepad milestone (M4). Local-network discovery, PIN pairing,
> trusted-device reconnects, encrypted multi-client sessions, host-side
> permission controls, Windows desktop input injection, screen and system-audio
> streaming, the Android immersive session UI and the virtual XInput gamepad
> with touch layouts, profiles and rumble are implemented. See
> [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) for the planned MVP scope.

## Features

The MVP scope is documented in [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md).
Implemented through M4:

- **Local-network discovery** — mDNS/DNS-SD host advertisement and Android
  discovery, with manual IP/port fallback.
- **Pairing and trust** — host-approved pairing with a six-digit PIN, EC P-256
  device keys, host certificate pinning and a trusted-device registry.
- **Encrypted control channel** — TLS/TCP with length-prefixed Protobuf messages
  and mutual authentication for trusted sessions.
- **Multi-client sessions** — multiple clients on one host, heartbeats,
  automatic client reconnection and a host-visible client list.
- **Permissions and input safety** — per-client mouse, keyboard and gamepad
  permissions with a single mouse/keyboard owner, mute, kick, trust revocation,
  global input pause and release of held inputs on disconnect or revocation.
- **Desktop control** — Windows `SendInput` injection for mouse movement,
  buttons and wheel, keyboard keys and text, modifiers, shortcuts and
  media/system keys, gated by host permissions and pause/mute.
- **Screen and audio streaming** — primary display capture (Windows Graphics
  Capture with FFmpeg `gdigrab` fallback), H.264 encoding (`h264_nvenc`
  preferred, then `h264_mf` and `libx264`) and WASAPI loopback system audio
  encoded as Opus.
- **Encrypted media channel** — AES-256-GCM over UDP with per-fragment
  authentication, an OpusHead config packet, and client feedback over the
  control channel for adaptive bitrate and keyframe requests.
- **Android immersive session** — MediaCodec video on a SurfaceView and
  low-latency AudioTrack playback, a telemetry pill, trackpad, keyboard panel
  with shortcuts and media keys, input dock and session quick menu.
- **Game mode** — up to four virtual Xbox 360 controllers through HIDMaestro
  with a privileged Windows service installed once from the host (one UAC
  approval, no prompts afterwards), an on-demand elevated .NET helper fallback,
  automatic slot assignment after physical controllers, manual reassignment,
  mute/revoke/disconnect per slot, rumble feedback and input release on exit or
  disconnect.
- **Touch gamepad** — immersive gamepad overlay with sticks, D-pad, face
  buttons, bumpers, triggers and center buttons, a drag-to-rearrange layout
  editor, local per-game profiles with sensitivity, deadzone, scale and
  vibration settings.
- **Host tray behavior** — closing the window minimizes it to the tray by
  default; configurable under **Settings**.

Planned for later milestones (not implemented yet):

- **Polish and expansion** — multi-monitor capture, wake-on-LAN, clipboard,
  file transfer, diagnostics and a desktop PC-to-PC client (M5).

See [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md), the accepted
[ADRs](docs/adr/) and [`protocol/README.md`](protocol/README.md) for the design.

## Requirements

- **Host (Windows):** Rust with the MSVC toolchain (`x86_64-pc-windows-msvc`),
  `ffmpeg` in `PATH` with a usable H.264 encoder (`h264_nvenc` preferred, then
  `h264_mf`, then `libx264`) and the .NET 10 runtime for the gamepad helper.
  The helper build script downloads the pinned HIDMaestro v2.4.2 release when
  its DLLs are not already present.
- **Android client:** JDK 17 or newer (for example the Android Studio JBR),
  Android SDK Platform 37, and Android build-tools. The Gradle wrapper (9.8.1)
  is included in `client/`.
- **Device:** an Android device or emulator with USB debugging for `adb install`.
- **Docs and mock:** a modern web browser to open the interactive mock and the
  Norte design preview.

Set `JAVA_HOME` to a JDK 17 or newer and `ANDROID_HOME` to the Android SDK
path, or create `client/local.properties` with `sdk.dir=...` (the file is
git-ignored).

## Getting started

### Host

```bash
cd host
cargo run -p r2p-host
```

Build the virtual gamepad helper before using game mode:

```bash
powershell -ExecutionPolicy Bypass -File host/helper/r2p-gamepad/build.ps1
```

Install the privileged gamepad service once from the host's **Slots** tab
(**Install gamepad service**). Windows asks for administrator approval once;
the service copies the helper to `%ProgramFiles%\r2p\gamepad`, installs the
HIDMaestro driver and starts automatically. After that, gamepad mode starts
from any permitted client without UAC prompts, including during remote access.
If the service is not installed, the host falls back to starting the helper
elevated through UAC when gamepad mode starts. The host opens the window, adds
a tray icon and listens on port `47820` (change it under **Settings**; applies
after restart). Closing the window minimizes it to the tray by default; change
this under **Settings**. Configuration is stored in `%APPDATA%\r2p\host.json`,
host identity and trusted devices in `%APPDATA%\r2p\`, and logs in
`%LOCALAPPDATA%\r2p\logs\host.log`.

Allow **r2p Host** through Windows Firewall on private networks so devices can
reach port `47820`, discover the host via mDNS (`_r2p._tcp.local.`) and receive
encrypted UDP media.

### Android client

```bash
cd client
./gradlew :app:assembleDebug
```

On Windows use `gradlew.bat`. Install the debug APK on a connected device:

```bash
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

Open **r2p** on the device. On Android 17, grant the local network permission
when prompted, then scan for hosts or connect by IP. A new host shows a
six-digit PIN under the host's **Connected** tab; enter it on the phone to pair.
After pairing, the device reconnects as a trusted host.

### Docs and mock

Open [`docs/mock/index.html`](docs/mock/index.html) directly in a modern browser.
The mock has no build step, server, CDN, or network requests. From there, you can
also read:

- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — system architecture and MVP scope.
- [`docs/adr/`](docs/adr/) — accepted architecture decision records.
- [`docs/design/DESIGN_SYSTEM.md`](docs/design/DESIGN_SYSTEM.md) — the Norte design system and tokens.
- [`docs/design/preview/index.html`](docs/design/preview/index.html) — the living design system preview.

## Usage

The M4 build provides:

- **Host:** **Session** shows listening status, a global **Pause all remote
  inputs** control and a **Media streaming** card with video/audio settings,
  UDP endpoints, bitrate, client feedback and sent frame/packet counts.
  **Connected** shows pending pairing requests with the six-digit PIN, connected
  clients with G/M/K permission toggles, mute and kick actions, gamepad slot
  assignment, held-input count, and the trusted-device list with revoke.
  **Slots** shows the gamepad service or helper status, a one-time service
  install button, physical controllers, active virtual controllers and
  per-slot mute, revoke, disconnect and reassignment controls. **Settings**
  persists the display name, listen port and minimize-to-tray option.
  **Telemetry** remains a placeholder.
- **Android client:** **Hosts** scans mDNS/DNS-SD hosts, connects by IP/port,
  pairs with the host PIN and stores trusted hosts. **Session** shows connection
  state, latency, permissions, pause/mute notices and the connected-client list,
  and reconnects automatically after connection loss or a kick. When streaming
  starts, the session switches to an immersive landscape view with the live
  screen, system audio, telemetry pill and a dock for **Mouse**, **Keyboard**
  and **Game**. **Mouse** opens a trackpad with drag, tap, two-finger scroll,
  **Left**, **Right** and **Hold**; **Keyboard** opens text entry, modifiers,
  keys, shortcuts and media/system keys. **Game** overlays the virtual gamepad
  on the stream with P1–P4 slot status, touch sticks, D-pad, face buttons,
  bumpers, triggers, rumble and a settings dialog for sensitivity, deadzone,
  scale, vibration and per-game profiles stored locally. The quick menu switches
  between desktop controls and game mode and opens the gamepad settings dialog.
  **Settings** persists the display name and lists trusted hosts.

The interactive mock in [`docs/mock/`](docs/mock/) remains the design reference
for the product flow.

The interactive mock is the design reference for the planned flow:

1. Open [`docs/mock/index.html`](docs/mock/index.html) in a browser.
2. Switch between **Android client** and **Windows host** to explore both
   sides of the product.
3. In the client, try host discovery, pairing with the sample PIN, the desktop
   session, trackpad, and game mode.
4. In the host panel, manage connected clients, permissions, gamepad slots,
   pairing approval, and telemetry.

See [`docs/mock/README.md`](docs/mock/README.md) for the full list of
interactions, sample data, and known limitations.

## Development

### Checks

Run the host checks from the repository root:

```bash
cargo check --manifest-path host/Cargo.toml --workspace
cargo test --manifest-path host/Cargo.toml --workspace
```

Run the Android checks from the repository root:

```bash
cd client
./gradlew :app:testDebugUnitTest :app:assembleDebug
```

Protobuf code generation is integrated into both builds:

- **Host:** `host/crates/r2p-protocol/build.rs` compiles the schemas in
  [`protocol/r2p/v1/`](protocol/r2p/v1/) with `prost-build` and a vendored `protoc`.
- **Client:** the `:app` Gradle build runs `protoc` to generate Java lite classes
  from the same schemas.

Generated code is not committed; see [`protocol/README.md`](protocol/README.md).

### Repository layout

```text
protocol/   shared Protobuf v1 schemas
host/       Rust workspace: r2p-core, r2p-protocol, r2p-host, r2p-input-windows, r2p-media-windows
client/     Android client (Kotlin, Jetpack Compose, MVVM, Coroutines/Flow)
docs/       architecture, ADRs, design system, and mock
```

Releases are cut through the manual Release GitHub Action in
[`.github/workflows/release.yml`](.github/workflows/release.yml) using
Conventional Commits and the scripts in [`scripts/`](scripts/).

## License

This project is licensed under the MIT License. See the [LICENSE](LICENSE) file
for details.

## Contributing

Contributions are welcome. The project is in early planning, so please open an
issue to discuss significant changes before starting work. Keep commits in
Conventional Commits format and documentation in English, and follow the pull
request template in
[`.github/pull_request_template.md`](.github/pull_request_template.md).
