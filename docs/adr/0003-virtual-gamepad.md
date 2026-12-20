# ADR 0003: Windows virtual gamepad backend

- **Status:** Accepted (amended by ADR 0004)
- **Date:** 2026-12-18
- **Deciders:** project owner, architecture planning

## Context

Game mode must expose each connected client to Windows games as a virtual
XInput controller, up to four slots. The host runs in the normal user session
without a privileged service. The backend must be reliable, support input
release on disconnect/crash, and be practical to integrate with a Rust host.

The initial plan referenced ViGEmBus, but architecture research showed that it
is archived/retired. Alternatives were evaluated before committing to a
dependency.

## Decision drivers

- XInput compatibility with modern Windows games.
- Up to four virtual controllers simultaneously.
- Rumble/feedback support where possible.
- Driver installation, signing, upgrade and uninstallation experience.
- Licensing and redistribution terms.
- Active maintenance and Windows version/architecture support.
- Integration effort from Rust.
- Safe cleanup: closing/crashing the host must not leave stuck controllers or
  inputs.

## Candidates evaluated

| Candidate | Status | Notes |
| --- | --- | --- |
| ViGEmBus | Archived/retired (2023) | Mature Xbox 360/DS4 ecosystem; maintenance and driver signing risk |
| HIDMaestro | Active, MIT | UMDF2/VHF on x64, no custom kernel driver; broad controller profiles; C# SDK and self-installing driver |
| VIIPER | Active, GPL-3.0 | USB/IP-based virtual controllers; license and packaging need review |
| DuoController | Active, UMDF | Spiritual successor to ViGEmBus; Xbox Elite, DS4 and DualSense profiles; verify maturity and signing |
| libvirtualhid | Active, MIT library + paid Windows driver license | C++ API; Xbox One/Series, DS4, DualSense, Switch Pro; Xbox 360 not available through VHF; licensing cost |
| vJoy | Stale | DirectInput, not XInput; weak fit for games requiring Xbox controllers |
| LuminalVGBus | Alpha, unsigned | ViGEmBus fork; not production-ready |

## Shortlist

**HIDMaestro** is the only candidate shortlisted for Spike C, based on active
maintenance, MIT license, user-mode driver model on x64, broad profile coverage
and self-installing driver story. Its C# SDK must be integrated with the Rust
host through IPC, CLI or FFI; that integration cost is part of the spike.

## Spike C scope

The spike must validate:

- installation, upgrade and uninstallation of the driver/SDK;
- creation of up to four virtual XInput controllers;
- XInput compatibility with representative games and APIs;
- rumble/feedback path to the client;
- input release when the host closes or crashes;
- integration from the Rust host (IPC, CLI or FFI) and latency impact;
- licensing, Windows version support and ARM64 implications;
- coexistence with physical controllers and other virtual controller software.

## Spike C results

See [docs/spikes/spike-c-gamepad.md](../spikes/spike-c-gamepad.md) for the full
report. HIDMaestro v2.4.2 was tested elevated on Windows x64:

- Driver installation succeeded; Xbox 360 Controller (Wired) created in XInput
  slot 0.
- 10,000-iteration XInput latency test: median 123.80 us, p99 225.60 us, max
  418.10 us, 0 timeouts.
- Four virtual Xbox 360 controllers created in 1816 ms (slots 0-3), rumble
  feedback observed, all disposed in 600 ms.

**Blocker finding:** HIDMaestro requires administrator rights for driver
installation and controller creation (non-elevated processes receive
`UnauthorizedAccessException` at the first create per the SDK documentation).
This conflicts with the host architecture principle of running in the normal
user session without a privileged component. The SDK is also a .NET 10 AnyCPU
assembly, so the Rust host needs a small .NET 10 helper process over IPC/CLI/FFI.

## Decision

**Accepted: HIDMaestro with an on-demand elevated helper.**

- The host UI, network, streaming and desktop input continue to run as the
  normal user.
- When gamepad mode starts, the host spawns a small .NET 10 helper process
  elevated through UAC. The helper owns the HIDMaestro context, creates up to
  four virtual XInput controllers, relays input/rumble, and exits when gamepad
  mode ends.
- No persistent privileged service is installed. The HIDMaestro driver is
  installed on first use (elevated) and can be removed through its uninstall
  flow.
- The helper communicates with the Rust host over a local IPC channel (CLI or
  named pipe); input release on helper exit/crash must be verified in the
  implementation phase.
- Building the helper requires the .NET 10 SDK; packaging must include the
  helper artifact and its runtime requirements.

The host must keep virtual gamepad creation behind a `VirtualGamepad` port so
another backend can be added later if needed.

## Consequences

- No dependency on ViGEmBus is assumed.
- The chosen backend will influence installer requirements and the host's
  startup checks.
- If HIDMaestro fails the spike, the recorded alternatives provide a fallback
  path without changing domain logic.
