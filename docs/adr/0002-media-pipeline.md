# ADR 0002: Media capture and streaming pipeline

- **Status:** Accepted
- **Date:** 2026-12-18
- **Deciders:** project owner, architecture planning

## Context

The MVP streams the primary Windows display and system audio to an Android
client. The pipeline must capture, encode, packetize, transmit, decode and
render with low latency on a local network.

Baseline codecs and scope:

- Video: H.264, hardware encoding preferred, software fallback required.
- Audio: Opus, system audio only.
- Capture: entire primary display, not multi-monitor.
- Adaptive quality driven by client feedback (RTT, loss, decoded FPS, keyframe
  requests).
- Android: hardware video decode and surface rendering; low-latency audio
  playback.

The implementation technology for capture/encode/packetization is open.

## Decision drivers

- End-to-end latency on LAN.
- CPU/GPU usage and battery impact on both ends.
- Hardware encoder coverage across NVIDIA, AMD and Intel GPUs, with software
  fallback.
- Quality and adaptive bitrate behavior.
- Packaging size, runtime dependencies and licensing.
- Integration effort in Rust on Windows and Kotlin on Android.
- Maintainability and diagnostics.

## Options

### Option A: Native Windows APIs

- Windows Graphics Capture (WGC) or DXGI Desktop Duplication for display capture.
- WASAPI loopback for system audio.
- Media Foundation hardware H.264 encoder with software fallback.
- Opus audio encoder.
- Android MediaCodec + AudioTrack.
- Smaller external runtime footprint; more Windows-specific integration code.

### Option B: FFmpeg

- Capture/encode through FFmpeg (for example `ddagrab`, Media Foundation,
  NVENC/AMF/QSV and `libx264`).
- Opus audio encoding.
- Android MediaCodec + AudioTrack.
- Broader codec/fallback options, but larger binaries, licensing review and
  latency tuning required.

### Option C: GStreamer

- Pipeline of capture, encode and RTP-style packetization plugins.
- Android decode with MediaCodec + AudioTrack.
- Powerful pipeline model, but heavier runtime distribution on Windows.

## Spike B scope

The spike must:

- capture the primary display at 1080p60;
- capture system audio through WASAPI loopback;
- encode H.264 with hardware acceleration and software fallback;
- encode audio with Opus;
- packetize and stream over a local loopback/network path;
- decode on Android (or an equivalent Android-compatible prototype);
- measure glass-to-glass latency, CPU/GPU usage, bitrate, quality and audio
  synchronization;
- test hardware coverage where available (NVIDIA/AMD/Intel) and fallback;
- evaluate packaging size, licensing and integration effort.

### Acceptance targets

- 1080p60 video end-to-end latency: p95 <= 100 ms on LAN.
- Audio/video synchronization within approximately 50 ms.
- Hardware encoding preferred, with a working software fallback.
- Adaptive bitrate responds to reported loss/latency.
- Acceptable CPU/GPU usage and packaging size.

## Spike B results

See [docs/spikes/spike-b-media.md](../spikes/spike-b-media.md) for the full
report. Key results on an RTX 4060 Ti host with a 2560x1440 monitor and an
Android 17 client:

- Native Windows Graphics Capture (`windows-capture` 2.0.1) reached ~57 fps at
  2560x1440 including frame copy.
- Native capture + FFmpeg `h264_nvenc` + Android MediaCodec decoded 653/653
  frames (~55 fps), end-to-end latency p50 21.8 ms / p95 27.2 ms.
- FFmpeg `gdigrab` + `h264_nvenc` at 1920x1080 decoded 720/720 frames (~60.8
  fps), end-to-end latency p50 19.2 ms / p95 47.0 ms.
- The local FFmpeg build has no `ddagrab` demuxer; `h264_nvenc`, `h264_mf`,
  `libx264` and `libopus` are available.
- WASAPI loopback capture of the default render device worked (48 kHz stereo
  float, 768,000 bytes in 2 s).
- Android exposes `c2.android.opus.decoder`; end-to-end audio streaming and A/V
  sync were not implemented in the spike.

## Decision

**Accepted:** native Windows capture (WGC/DXGI) and WASAPI loopback for capture,
FFmpeg/libavcodec for H.264 hardware encoding (NVENC/AMF/QSV/MF with `libx264`
fallback) and Opus encoding, and Android MediaCodec + AudioTrack for
decode/playback.

The native path had the best p95 latency but did not hit 60 fps at 2560x1440 in
the prototype due to full-frame CPU copy/scale. The following are Phase 1
deliverables:

- optimize native capture/encoding to reach 1080p60;
- complete end-to-end Opus audio streaming, playback and A/V synchronization.

Capture, encoding, packetization and decoding must remain behind host interfaces
(`VideoCapture`, `AudioCapture`, `VideoEncoder`, `AudioEncoder`) and client
media interfaces.

## Consequences

- The transport decision (ADR 0001) and media pipeline decision interact at the
  packetization/streaming boundary.
- Product phases must not depend on a specific capture or encoder library until
  this ADR is accepted.
- H.264 + Opus remain the baseline unless the spike demonstrates a concrete
  need to change them.
