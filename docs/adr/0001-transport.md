# ADR 0001: Transport and protocol stack

- **Status:** Accepted
- **Date:** 2026-12-18
- **Deciders:** project owner, architecture planning

## Context

r2p runs on a local network between a Rust host on Windows and an Android
client written in Kotlin. The system needs:

- a reliable, ordered control channel for handshake, pairing, permissions,
  session state and discrete input events;
- a low-latency path for continuous input state and gamepad sampling;
- downstream video and audio streaming with adaptive quality;
- authenticated, encrypted communication;
- simple integration on both Rust and Android.

Protobuf is already selected for control/input messages. The transport and
security binding is still open.

## Decision drivers

- Low input latency on LAN.
- Predictable behavior under packet loss and jitter.
- Encryption and mutual authentication with trusted device keys.
- Implementation complexity in Rust and Kotlin/Android.
- Dependency size, licensing and packaging.
- Maintainability and ability to reconnect or migrate connections.
- Ability to support media streaming without blocking control/input.

## Options

### Option A: Hybrid TLS/TCP + encrypted UDP

- Control and input use a TLS/TCP connection.
- Video and audio use UDP with a compact binary header and AEAD encryption using
  a key derived from the session.
- Discovery remains separate (mDNS/DNS-SD plus manual IP).
- Requires implementing packetization, jitter handling, retransmission/keyframe
  recovery and congestion/adaptive bitrate logic.

### Option B: QUIC for all channels

- Single UDP transport with TLS 1.3, multiplexed streams and datagrams.
- Host can use a Rust QUIC implementation.
- Android requires a mature QUIC stack (for example Cronet or a shared Rust core
  through JNI/UniFFI).
- Provides encryption, stream multiplexing and connection migration, but adds
  integration complexity on Android and constraints around datagram APIs.

### Option C: WebRTC media + TLS/WebSocket control

- WebRTC handles video/audio transport, jitter buffer, congestion control and
  A/V synchronization.
- Control and input use TLS/WebSocket.
- Mature Android media stack, but heavier host-side integration and signaling
  complexity in Rust.

## Spike A scope

The spike is a throwaway prototype comparing the candidates on:

- handshake and capability negotiation;
- pairing/auth stub with trusted device keys;
- control round-trip latency;
- discrete input latency and gamepad sampling at 60 Hz;
- 1080p60 video packet stream and audio packet stream;
- behavior under simulated loss and latency;
- reconnect and permission revocation;
- Android integration effort, CPU/battery impact, dependencies and licenses.

### Acceptance targets

- Input latency on LAN: p95 <= 15 ms.
- 1080p60 video end-to-end latency: p95 <= 100 ms.
- Zero stuck inputs on disconnect.
- Encrypted channels with authenticated session establishment.
- Acceptable integration complexity in Rust and Kotlin.

## Spike A results

See [docs/spikes/spike-a-transport.md](../spikes/spike-a-transport.md) for the
full report. Key results on LAN between the Windows host and Android 17 client:

- TLS 1.3 handshake: 12.7 ms.
- Ping RTT: p50 3.10 ms, p95 4.60 ms.
- TCP input at 60 Hz: p95 6.19 ms, 0% loss.
- UDP input at 60 Hz: p95 5.42 ms, 0% loss.
- UDP 1080p60-equivalent media stream (~8 Mbps): 59.53 fps observed, 0% loss,
  one-way latency p50 3.38 ms / p95 4.69 ms.
- `TCP_NODELAY` is required on both ends; Android 17 (targetSdk 37) requires the
  runtime `ACCESS_LOCAL_NETWORK` permission.

## Decision

**Accepted: Option A (hybrid TLS/TCP + encrypted UDP).** QUIC and WebRTC were
assessed but not fully prototyped; the hybrid option met all latency, loss and
integration targets with simpler Rust and Android stacks.

The host and client must keep transport behind interfaces
(`ControlChannel`, `MediaChannel`) so this decision does not leak into domain
logic. `TCP_NODELAY` is required on control/input sockets, and the Android
client must request `ACCESS_LOCAL_NETWORK` at runtime when targeting Android 17
(API 37).

## Consequences

- Domain and session logic stay transport-agnostic.
- The chosen transport will define the framing, encryption binding and media
  packetization.
- Until this ADR is accepted, product phases must not depend on a specific
  transport library.
