# r2p protocol

Shared Protocol Buffers v1 schemas for the r2p host and Android client.

## Layout

```text
protocol/r2p/v1/
  common.proto   version, device info, capabilities, shared errors
  pairing.proto  host-approved pairing with a six-digit PIN
  session.proto  handshake, permissions, session state and heartbeat
  input.proto    desktop and gamepad input messages
```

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
