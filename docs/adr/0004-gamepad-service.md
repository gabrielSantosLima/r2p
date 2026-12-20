# ADR 0004: Privileged Windows service for virtual gamepads

- **Status:** Accepted
- **Date:** 2026-12-19
- **Deciders:** project owner
- **Amends:** [ADR 0003](0003-virtual-gamepad.md)

## Context

ADR 0003 chose HIDMaestro with an on-demand helper elevated through UAC when
gamepad mode starts. In practice, HIDMaestro requires administrator rights for
driver installation and controller creation, so every new gamepad session
produced a UAC prompt on the PC. When the host is accessed remotely there may
be nobody at the PC to approve the secure-desktop prompt, making gamepad mode
unusable.

UAC is a Windows security boundary and cannot be approved from the Android
client or bypassed by the host process.

## Decision

Run the HIDMaestro helper as a privileged Windows service installed once.

- The helper executable supports `--install-service` and `--uninstall-service`
  commands that register or remove the `r2p-gamepad` Windows service (automatic
  start, `dotnet.exe` plus the helper DLL).
- The host **Slots** tab exposes **Install gamepad service**. It launches the
  helper with `runas` once, so a single administrator approval installs the
  helper files under `%ProgramFiles%\r2p\gamepad`, installs the HIDMaestro
  driver and starts the service.
- The service runs as LocalSystem, owns the HIDMaestro context and virtual
  controllers, and serves the existing JSON-lines protocol on the fixed named
  pipe `\\.\pipe\r2p-gamepad-service`. The pipe ACL grants full control to
  System and Administrators and read/write to the interactive user SID.
- The Rust host tries the service pipe first. If the service is installed but
  stopped it attempts to start it before reporting an error. If the service is
  not installed, the host keeps the on-demand UAC helper as a fallback.
- When gamepad mode ends, the host removes controllers but keeps the service
  connection alive; the service remains running for the next session. On host
  shutdown or restart the service cleans up controllers and waits for the next
  connection.
- Client permissions are unchanged: the host still grants or revokes gamepad
  access, slots, mute and disconnect over the control protocol. The Android
  client never needs to approve Windows elevation.

## Consequences

- After the one-time installation, entering gamepad mode from the client works
  without UAC prompts, including during remote access.
- The host UI, network, streaming and desktop input still run as a normal user;
  only the gamepad service is privileged.
- The service and HIDMaestro driver remain installed until explicitly removed
  with `--uninstall-service` or the driver uninstall flow.
- The on-demand helper path remains for development, tests and installations
  where the service has not been installed yet.
