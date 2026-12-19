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

There is no application build yet. To explore the current repository:

- Git to clone the repository.
- A modern web browser to open the interactive mock and the Norte design preview.

The planned product targets a Windows host written in Rust and an Android client
written in Kotlin. Those toolchains are not configured in this repository yet.

## Getting started

Clone the repository and open the interactive mock:

```bash
git clone https://github.com/gabrielSantosLima/r2p.git
cd r2p
```

Then open [`docs/mock/index.html`](docs/mock/index.html) directly in a modern
browser. The mock has no build step, server, CDN, or network requests.

From there, you can also read:

- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — system architecture and MVP scope.
- [`docs/adr/`](docs/adr/) — accepted architecture decision records.
- [`docs/design/DESIGN_SYSTEM.md`](docs/design/DESIGN_SYSTEM.md) — the Norte design system and tokens.
- [`docs/design/preview/index.html`](docs/design/preview/index.html) — the living design system preview.

## Usage

No installable application is available yet. The interactive mock is the current
reference for the planned flow:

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

No application code, build system, or automated checks are configured yet. The
repository currently contains documentation, the design system, the interactive
mock, and release automation.

The planned repository layout is documented in
[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md):

```text
protocol/   shared Protobuf schemas and protocol documentation
host/       Rust workspace and Windows adapters
client/     Android application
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
