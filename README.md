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

> **Status:** foundation milestone (M1). The Rust host shell and Android client
> shell build and run with the shared Protobuf v1 code generation and Norte
> theme. Product features are not implemented yet; see
> [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) for the planned MVP scope.

## Features

The MVP scope is documented in [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md);
none of it is implemented yet.

- **Local-network discovery** — mDNS/DNS-SD host discovery with manual IP fallback.
- **Pairing and trust** — host-approved pairing with a six-digit PIN, trusted
  device keys, and per-client permissions.
- **Desktop control** — trackpad and mouse input, keyboard and text input,
  modifiers, shortcuts, and media/system keys.
- **Screen and audio streaming** — primary display capture with H.264 video and
  Opus system audio.
- **Game mode** — per-client XInput virtual gamepad with touch layouts, a layout
  editor, per-game profiles, sensitivity/deadzone settings, and rumble.
- **Multi-client sessions** — multiple clients on one host, one mouse/keyboard
  owner at a time, and up to four gamepad slots.
- **Session safety** — heartbeat, reconnection, and automatic release of held
  inputs on disconnect.

See [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) and the accepted
[ADRs](docs/adr/) for the full design.

## Requirements

- **Host (Windows):** Rust with the MSVC toolchain (`x86_64-pc-windows-msvc`).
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

The host opens the M1 window and adds a tray icon. Closing the window minimizes
it to the tray by default; change this under **Settings**. Configuration is
stored in `%APPDATA%\r2p\host.json` and logs in
`%LOCALAPPDATA%\r2p\logs\host.log`.

### Android client

```bash
cd client
./gradlew :app:assembleDebug
```

On Windows use `gradlew.bat`. Install the debug APK on a connected device:

```bash
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

Open **r2p** on the device to see the M1 shell.

### Docs and mock

Open [`docs/mock/index.html`](docs/mock/index.html) directly in a modern browser.
The mock has no build step, server, CDN, or network requests. From there, you can
also read:

- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — system architecture and MVP scope.
- [`docs/adr/`](docs/adr/) — accepted architecture decision records.
- [`docs/design/DESIGN_SYSTEM.md`](docs/design/DESIGN_SYSTEM.md) — the Norte design system and tokens.
- [`docs/design/preview/index.html`](docs/design/preview/index.html) — the living design system preview.

## Usage

The product features are not implemented yet. The current builds provide the
foundation shells:

- **Host:** a window with tray icon, placeholder navigation (Session, Connected,
  Slots, Telemetry) and a **Settings** screen that persists the display name,
  listen port and "Minimize to tray when closing the window" option.
- **Android client:** a bottom navigation shell (Hosts, Session, Game, Settings)
  with placeholder screens and a **Settings** screen that persists the device
  display name and selected tab.

The interactive mock is the design reference for the planned flow:

1. Open [`docs/mock/index.html`](docs/mock/index.html) in a browser.
2. Switch between **Client · Android** and **Host · Windows** to explore both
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
