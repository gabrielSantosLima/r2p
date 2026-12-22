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

## Features

- **Local-network discovery** — mDNS/DNS-SD host discovery and manual IP/port
  fallback.
- **Pairing and trust** — host-approved six-digit PIN pairing, QR code host
  connection, EC P-256 device keys, host certificate pinning and trusted-device
  reconnects.
- **Encrypted multi-client sessions** — TLS/TCP control channel, multiple
  clients per host, heartbeats, automatic client reconnection and a
  host-visible client list.
- **Permissions and input safety** — per-client mouse, keyboard and gamepad
  permissions, a single mouse/keyboard owner, mute, kick, revoke, global input
  pause and release of held inputs on disconnect or revocation.
- **Desktop control** — mouse movement, buttons and wheel, keyboard text,
  modifiers, shortcuts and media/system keys through Windows `SendInput`.
- **Screen and system-audio streaming** — primary display capture with H.264
  hardware or software encoding and WASAPI loopback audio as Opus, delivered
  over encrypted UDP with adaptive bitrate and keyframe requests.
- **Android immersive session** — landscape stream with system audio,
  collapsible latency metrics, transparent trackpad overlay, compact keyboard,
  control lock mode and session quick menu.
- **Virtual gamepad** — up to four virtual Xbox 360 controllers through
  HIDMaestro with automatic slot assignment after physical controllers, manual
  reassignment, mute/revoke/disconnect per slot, rumble, drag-to-rearrange
  layout editor, per-game profiles, sensitivity, deadzone, scale and vibration
  settings. A privileged Windows service installed once from the host avoids
  UAC prompts after the initial approval.
- **Host tray and settings** — minimize to tray on close, display name, listen
  port and gamepad service management.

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

The interactive mock in [`docs/mock/`](docs/mock/) remains the design reference
for the product flow. See [`docs/mock/README.md`](docs/mock/README.md) for its
interactions, sample data and known limitations.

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

### Releases

Releases are cut through the manual Release GitHub Action in
[`.github/workflows/release.yml`](.github/workflows/release.yml) using
Conventional Commits and the scripts in [`scripts/`](scripts/). The workflow
builds and attaches:

- `r2p-host-<version>-windows-x64-setup.exe` — Windows installer with the host
  executable and gamepad helper.
- `r2p-android-<version>.apk` — signed Android release APK.

Android release signing uses the optional repository secrets
`ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` and
`ANDROID_KEY_PASSWORD`. When they are not configured, the APK is signed with the
debug key so it remains installable.

## License

This project is licensed under the MIT License. See the [LICENSE](LICENSE) file
for details.

## Contributing

Contributions are welcome. The project is in early planning, so please open an
issue to discuss significant changes before starting work. Keep commits in
Conventional Commits format and documentation in English, and follow the pull
request template in
[`.github/pull_request_template.md`](.github/pull_request_template.md).
