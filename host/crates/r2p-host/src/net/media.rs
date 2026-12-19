use std::collections::HashMap;
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use hmac::{Hmac, Mac};
use r2p_media_windows::{AudioPacket, AudioPipeline, VideoConfig, VideoFramePacket, VideoPipeline};
use r2p_protocol::v1 as proto;
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

pub const MEDIA_MAGIC: u16 = 0x5232;
pub const MEDIA_VERSION: u8 = 1;
pub const KIND_VIDEO: u8 = 1;
pub const KIND_AUDIO: u8 = 2;
pub const FLAG_KEYFRAME: u8 = 0x01;
pub const FLAG_AUDIO_CONFIG: u8 = 0x02;
pub const HEADER_LEN: usize = 28;
pub const MAX_FRAGMENT_PLAINTEXT: usize = 1200;

pub const VIDEO_WIDTH: u32 = 1920;
pub const VIDEO_HEIGHT: u32 = 1080;
pub const VIDEO_FPS: u32 = 60;
pub const AUDIO_SAMPLE_RATE: u32 = 48_000;
pub const AUDIO_CHANNELS: u32 = 2;

pub const INITIAL_BITRATE_BPS: u32 = 8_000_000;
pub const MIN_BITRATE_BPS: u32 = 2_000_000;
pub const MAX_BITRATE_BPS: u32 = 10_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaHeader {
    pub kind: u8,
    pub flags: u8,
    pub sequence: u32,
    pub timestamp_us: u64,
    pub frame_id: u32,
    pub fragment_index: u16,
    pub fragment_count: u16,
    pub payload_len: u16,
}

impl MediaHeader {
    pub fn to_bytes(&self) -> [u8; HEADER_LEN] {
        let mut bytes = [0u8; HEADER_LEN];
        bytes[0..2].copy_from_slice(&MEDIA_MAGIC.to_be_bytes());
        bytes[2] = MEDIA_VERSION;
        bytes[3] = self.kind;
        bytes[4] = self.flags;
        bytes[5] = 0;
        bytes[6..10].copy_from_slice(&self.sequence.to_be_bytes());
        bytes[10..18].copy_from_slice(&self.timestamp_us.to_be_bytes());
        bytes[18..22].copy_from_slice(&self.frame_id.to_be_bytes());
        bytes[22..24].copy_from_slice(&self.fragment_index.to_be_bytes());
        bytes[24..26].copy_from_slice(&self.fragment_count.to_be_bytes());
        bytes[26..28].copy_from_slice(&self.payload_len.to_be_bytes());
        bytes
    }

    #[cfg(test)]
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < HEADER_LEN {
            return Err("media header too short".to_owned());
        }
        let magic = u16::from_be_bytes([bytes[0], bytes[1]]);
        if magic != MEDIA_MAGIC {
            return Err("bad media magic".to_owned());
        }
        if bytes[2] != MEDIA_VERSION {
            return Err(format!("unsupported media version {}", bytes[2]));
        }
        Ok(Self {
            kind: bytes[3],
            flags: bytes[4],
            sequence: u32::from_be_bytes([bytes[6], bytes[7], bytes[8], bytes[9]]),
            timestamp_us: u64::from_be_bytes([
                bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15], bytes[16],
                bytes[17],
            ]),
            frame_id: u32::from_be_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]),
            fragment_index: u16::from_be_bytes([bytes[22], bytes[23]]),
            fragment_count: u16::from_be_bytes([bytes[24], bytes[25]]),
            payload_len: u16::from_be_bytes([bytes[26], bytes[27]]),
        })
    }
}

/// Derives the video and audio AES-256 keys from the session media key.
pub fn derive_media_keys(media_key: &[u8; 32]) -> ([u8; 32], [u8; 32]) {
    let derive = |label: &[u8]| {
        let mut mac = <HmacSha256 as Mac>::new_from_slice(media_key).expect("HMAC accepts any key");
        mac.update(label);
        let bytes = mac.finalize().into_bytes();
        let mut key = [0u8; 32];
        key.copy_from_slice(&bytes);
        key
    };
    (derive(b"r2p-media-video-v1"), derive(b"r2p-media-audio-v1"))
}

pub fn new_cipher(key: &[u8; 32]) -> Result<Aes256Gcm, String> {
    <Aes256Gcm as KeyInit>::new_from_slice(key).map_err(|err| format!("invalid media key: {err}"))
}

fn nonce_for(sequence: u32) -> [u8; 12] {
    let mut nonce = [0u8; 12];
    nonce[4..8].copy_from_slice(&sequence.to_be_bytes());
    nonce
}

#[allow(deprecated)] // generic-array 0.14 Nonce::from_slice is what aes-gcm 0.10 exposes.
pub fn encode_packet(
    cipher: &Aes256Gcm,
    header: MediaHeader,
    plaintext: &[u8],
) -> Result<Vec<u8>, String> {
    let payload_len = plaintext.len() + 16;
    if payload_len > u16::MAX as usize {
        return Err("media fragment too large".to_owned());
    }
    let header = MediaHeader {
        payload_len: payload_len as u16,
        ..header
    };
    let header_bytes = header.to_bytes();
    let nonce = nonce_for(header.sequence);
    let ciphertext = cipher
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: plaintext,
                aad: &header_bytes,
            },
        )
        .map_err(|_| "AES-GCM encryption failed".to_owned())?;
    let mut packet = Vec::with_capacity(HEADER_LEN + ciphertext.len());
    packet.extend_from_slice(&header_bytes);
    packet.extend_from_slice(&ciphertext);
    Ok(packet)
}

#[cfg(test)]
#[allow(deprecated)] // generic-array 0.14 Nonce::from_slice is what aes-gcm 0.10 exposes.
pub fn decode_packet(cipher: &Aes256Gcm, packet: &[u8]) -> Result<(MediaHeader, Vec<u8>), String> {
    if packet.len() < HEADER_LEN {
        return Err("media packet too short".to_owned());
    }
    let header = MediaHeader::from_bytes(&packet[..HEADER_LEN])?;
    if packet.len() != HEADER_LEN + header.payload_len as usize {
        return Err("media packet length mismatch".to_owned());
    }
    let nonce = nonce_for(header.sequence);
    let plaintext = cipher
        .decrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: &packet[HEADER_LEN..],
                aad: &packet[..HEADER_LEN],
            },
        )
        .map_err(|_| "AES-GCM decryption failed".to_owned())?;
    Ok((header, plaintext))
}

/// Splits plaintext into fragments, encrypts each fragment and returns UDP packets.
pub fn fragment_and_encrypt(
    cipher: &Aes256Gcm,
    kind: u8,
    flags: u8,
    sequence: &AtomicU32,
    timestamp_us: u64,
    frame_id: u32,
    plaintext: &[u8],
) -> Vec<Vec<u8>> {
    let chunks: Vec<&[u8]> = if plaintext.is_empty() {
        vec![&[]]
    } else {
        plaintext.chunks(MAX_FRAGMENT_PLAINTEXT).collect()
    };
    let count = chunks.len() as u16;
    let mut packets = Vec::with_capacity(chunks.len());
    for (index, chunk) in chunks.into_iter().enumerate() {
        let header = MediaHeader {
            kind,
            flags,
            sequence: sequence.fetch_add(1, Ordering::Relaxed),
            timestamp_us,
            frame_id,
            fragment_index: index as u16,
            fragment_count: count,
            payload_len: 0,
        };
        if let Ok(packet) = encode_packet(cipher, header, chunk) {
            packets.push(packet);
        }
    }
    packets
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MediaFeedbackState {
    pub rtt_ms: u32,
    pub loss_permille: u32,
    pub decoded_fps: u32,
    pub target_bitrate: u32,
    pub request_keyframe: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct AdaptiveBitrate {
    pub current_bps: u32,
    pub min_bps: u32,
    pub max_bps: u32,
}

impl AdaptiveBitrate {
    pub fn new(initial_bps: u32) -> Self {
        Self {
            current_bps: initial_bps.clamp(MIN_BITRATE_BPS, MAX_BITRATE_BPS),
            min_bps: MIN_BITRATE_BPS,
            max_bps: MAX_BITRATE_BPS,
        }
    }

    /// Applies client feedback and returns `(new_bitrate, changed)`.
    pub fn apply(&mut self, feedback: &MediaFeedbackState) -> (u32, bool) {
        let mut next = self.current_bps;
        if feedback.loss_permille >= 20 || feedback.rtt_ms >= 80 {
            next = (next * 80 / 100).max(self.min_bps);
        } else if feedback.loss_permille <= 5
            && feedback.rtt_ms <= 40
            && (feedback.decoded_fps == 0 || feedback.decoded_fps >= 45)
        {
            next = (next * 110 / 100).min(self.max_bps);
        }
        if feedback.target_bitrate > 0 {
            next = next.min(feedback.target_bitrate.max(self.min_bps));
        }
        next = next.clamp(self.min_bps, self.max_bps);
        let difference = (i64::from(next) - i64::from(self.current_bps)).abs();
        let changed = difference > 0
            && (difference * 10 >= i64::from(self.current_bps)
                || next == self.min_bps
                || next == self.max_bps);
        if changed {
            self.current_bps = next;
        }
        (self.current_bps, changed)
    }
}

#[derive(Default)]
pub struct MediaStats {
    pub frames_sent: AtomicU64,
    pub packets_sent: AtomicU64,
    pub bytes_sent: AtomicU64,
    pub keyframes_sent: AtomicU64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaView {
    pub active: bool,
    pub endpoints: usize,
    pub bitrate_bps: u32,
    pub decoded_fps: u32,
    pub loss_permille: u32,
    pub rtt_ms: u32,
    pub frames_sent: u64,
    pub packets_sent: u64,
    pub error: Option<String>,
}

impl Default for MediaView {
    fn default() -> Self {
        Self {
            active: false,
            endpoints: 0,
            bitrate_bps: INITIAL_BITRATE_BPS,
            decoded_fps: 0,
            loss_permille: 0,
            rtt_ms: 0,
            frames_sent: 0,
            packets_sent: 0,
            error: None,
        }
    }
}

/// Host-side media service: owns the UDP socket, endpoints, encryption keys and
/// the video/audio encoding pipelines.
pub struct MediaService {
    media_key: [u8; 32],
    video_key: [u8; 32],
    audio_key: [u8; 32],
    socket: Arc<UdpSocket>,
    udp_port: u16,
    endpoints: Arc<Mutex<HashMap<String, SocketAddr>>>,
    feedback: Arc<Mutex<MediaFeedbackState>>,
    bitrate: Arc<AtomicU32>,
    stats: Arc<MediaStats>,
    pipeline: Option<MediaPipelineHandle>,
    error: Option<String>,
}

impl MediaService {
    pub fn new() -> Result<Self, String> {
        use rand::RngCore;

        let socket = UdpSocket::bind("0.0.0.0:0")
            .map_err(|err| format!("failed to bind media UDP socket: {err}"))?;
        let udp_port = socket
            .local_addr()
            .map_err(|err| format!("failed to read media UDP port: {err}"))?
            .port();
        let mut media_key = [0u8; 32];
        rand::rng().fill_bytes(&mut media_key);
        let (video_key, audio_key) = derive_media_keys(&media_key);
        Ok(Self {
            media_key,
            video_key,
            audio_key,
            socket: Arc::new(socket),
            udp_port,
            endpoints: Arc::new(Mutex::new(HashMap::new())),
            feedback: Arc::new(Mutex::new(MediaFeedbackState::default())),
            bitrate: Arc::new(AtomicU32::new(INITIAL_BITRATE_BPS)),
            stats: Arc::new(MediaStats::default()),
            pipeline: None,
            error: None,
        })
    }

    pub fn media_offer(&self) -> proto::MediaOffer {
        proto::MediaOffer {
            media_key: self.media_key.to_vec(),
            udp_port: u32::from(self.udp_port),
            video_width: VIDEO_WIDTH,
            video_height: VIDEO_HEIGHT,
            video_fps: VIDEO_FPS,
            video_bitrate: self.bitrate.load(Ordering::Relaxed),
            audio_sample_rate: AUDIO_SAMPLE_RATE,
            audio_channels: AUDIO_CHANNELS,
        }
    }

    pub fn register_endpoint(&mut self, client_id: String, addr: SocketAddr) {
        if let Ok(mut endpoints) = self.endpoints.lock() {
            endpoints.insert(client_id, addr);
        }
        if self.pipeline.is_none() {
            match MediaPipelineHandle::start(
                self.video_key,
                self.audio_key,
                Arc::clone(&self.socket),
                Arc::clone(&self.endpoints),
                Arc::clone(&self.feedback),
                Arc::clone(&self.bitrate),
                Arc::clone(&self.stats),
            ) {
                Ok(pipeline) => {
                    self.pipeline = Some(pipeline);
                    self.error = None;
                    tracing::info!(event = "media_pipeline_started", udp_port = self.udp_port);
                }
                Err(err) => {
                    tracing::error!(event = "media_pipeline_error", error = %err);
                    self.error = Some(err);
                }
            }
        }
    }

    pub fn remove_endpoint(&mut self, client_id: &str) {
        let empty = match self.endpoints.lock() {
            Ok(mut endpoints) => {
                endpoints.remove(client_id);
                endpoints.is_empty()
            }
            Err(_) => false,
        };
        if empty && self.pipeline.is_some() {
            self.pipeline = None;
            self.error = None;
            tracing::info!(event = "media_pipeline_stopped");
        }
    }

    pub fn apply_feedback(&self, feedback: proto::MediaFeedback) {
        if let Ok(mut guard) = self.feedback.lock() {
            guard.rtt_ms = feedback.rtt_ms;
            guard.loss_permille = feedback.packet_loss_permille;
            guard.decoded_fps = feedback.decoded_fps;
            guard.target_bitrate = feedback.target_bitrate;
            if feedback.request_keyframe {
                guard.request_keyframe = true;
            }
        }
    }

    pub fn ui_view(&self) -> MediaView {
        let endpoints = self.endpoints.lock().map(|guard| guard.len()).unwrap_or(0);
        let feedback = self.feedback.lock().map(|guard| *guard).unwrap_or_default();
        MediaView {
            active: self.pipeline.is_some(),
            endpoints,
            bitrate_bps: self.bitrate.load(Ordering::Relaxed),
            decoded_fps: feedback.decoded_fps,
            loss_permille: feedback.loss_permille,
            rtt_ms: feedback.rtt_ms,
            frames_sent: self.stats.frames_sent.load(Ordering::Relaxed),
            packets_sent: self.stats.packets_sent.load(Ordering::Relaxed),
            error: self.error.clone(),
        }
    }
}

impl Drop for MediaService {
    fn drop(&mut self) {
        self.pipeline = None;
    }
}

struct MediaPipelineHandle {
    video: Option<Arc<VideoPipeline>>,
    audio: Option<AudioPipeline>,
    stop: Arc<AtomicBool>,
    controller: Option<JoinHandle<()>>,
}

impl MediaPipelineHandle {
    fn start(
        video_key: [u8; 32],
        audio_key: [u8; 32],
        socket: Arc<UdpSocket>,
        endpoints: Arc<Mutex<HashMap<String, SocketAddr>>>,
        feedback: Arc<Mutex<MediaFeedbackState>>,
        bitrate: Arc<AtomicU32>,
        stats: Arc<MediaStats>,
    ) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));

        let video_cipher = Arc::new(new_cipher(&video_key)?);
        let video_sequence = Arc::new(AtomicU32::new(1));
        let video_socket = Arc::clone(&socket);
        let video_endpoints = Arc::clone(&endpoints);
        let video_stats = Arc::clone(&stats);
        let capture_backend = match std::env::var("R2P_CAPTURE_BACKEND").as_deref() {
            Ok("native") | Ok("wgc") => r2p_media_windows::CaptureBackend::NativeWgc,
            Ok("auto") => r2p_media_windows::CaptureBackend::Auto,
            _ => r2p_media_windows::CaptureBackend::FfmpegGdigrab,
        };
        let video = VideoPipeline::start(
            VideoConfig {
                bitrate_bps: bitrate.load(Ordering::Relaxed),
                backend: capture_backend,
                ..Default::default()
            },
            move |frame: VideoFramePacket| {
                let flags = if frame.keyframe { FLAG_KEYFRAME } else { 0 };
                let packets = fragment_and_encrypt(
                    &video_cipher,
                    KIND_VIDEO,
                    flags,
                    &video_sequence,
                    frame.timestamp_us,
                    frame.frame_id,
                    &frame.data,
                );
                send_packets(
                    &video_socket,
                    &video_endpoints,
                    &video_stats,
                    &packets,
                    frame.keyframe,
                    true,
                );
            },
        )?;
        let video = Arc::new(video);

        let audio = match new_cipher(&audio_key) {
            Ok(audio_cipher) => {
                let audio_cipher = Arc::new(audio_cipher);
                let audio_sequence = Arc::new(AtomicU32::new(1));
                let audio_socket = Arc::clone(&socket);
                let audio_endpoints = Arc::clone(&endpoints);
                let audio_stats = Arc::clone(&stats);
                match AudioPipeline::start(move |packet: AudioPacket| {
                    let flags = if packet.opus_head {
                        FLAG_AUDIO_CONFIG
                    } else {
                        0
                    };
                    let packets = fragment_and_encrypt(
                        &audio_cipher,
                        KIND_AUDIO,
                        flags,
                        &audio_sequence,
                        packet.timestamp_us,
                        packet.sequence,
                        &packet.data,
                    );
                    send_packets(
                        &audio_socket,
                        &audio_endpoints,
                        &audio_stats,
                        &packets,
                        false,
                        false,
                    );
                }) {
                    Ok(pipeline) => {
                        tracing::info!(event = "audio_pipeline_started");
                        Some(pipeline)
                    }
                    Err(err) => {
                        tracing::warn!(event = "audio_pipeline_unavailable", error = %err);
                        None
                    }
                }
            }
            Err(err) => {
                tracing::warn!(event = "audio_cipher_error", error = %err);
                None
            }
        };

        let control_video = Arc::clone(&video);
        let control_feedback = Arc::clone(&feedback);
        let control_bitrate = Arc::clone(&bitrate);
        let control_stop = Arc::clone(&stop);
        let controller = thread::Builder::new()
            .name("r2p-media-control".to_owned())
            .spawn(move || {
                let mut adaptive = AdaptiveBitrate::new(control_bitrate.load(Ordering::Relaxed));
                while !control_stop.load(Ordering::Relaxed) {
                    thread::sleep(Duration::from_millis(250));
                    if control_stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let (feedback_copy, keyframe_requested) = {
                        let Ok(mut guard) = control_feedback.lock() else {
                            continue;
                        };
                        let copy = *guard;
                        let keyframe = guard.request_keyframe;
                        guard.request_keyframe = false;
                        (copy, keyframe)
                    };
                    let (new_bps, changed) = adaptive.apply(&feedback_copy);
                    if changed {
                        control_bitrate.store(new_bps, Ordering::Relaxed);
                        control_video.set_bitrate(new_bps);
                        tracing::info!(event = "media_bitrate_changed", bitrate_bps = new_bps);
                    }
                    if keyframe_requested {
                        control_video.request_keyframe();
                        tracing::info!(event = "media_keyframe_requested");
                    }
                }
            })
            .map_err(|err| format!("failed to spawn media controller: {err}"))?;

        Ok(Self {
            video: Some(video),
            audio,
            stop,
            controller: Some(controller),
        })
    }
}

impl Drop for MediaPipelineHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(video) = &self.video {
            video.stop();
        }
        if let Some(audio) = &mut self.audio {
            audio.stop();
        }
        if let Some(controller) = self.controller.take() {
            let _ = controller.join();
        }
    }
}

fn send_packets(
    socket: &UdpSocket,
    endpoints: &Arc<Mutex<HashMap<String, SocketAddr>>>,
    stats: &MediaStats,
    packets: &[Vec<u8>],
    keyframe: bool,
    is_video: bool,
) {
    if packets.is_empty() {
        return;
    }
    let targets: Vec<SocketAddr> = match endpoints.lock() {
        Ok(guard) => guard.values().copied().collect(),
        Err(_) => return,
    };
    if targets.is_empty() {
        return;
    }
    let mut sent_packets = 0u64;
    let mut sent_bytes = 0u64;
    for packet in packets {
        for target in &targets {
            if socket.send_to(packet, target).is_ok() {
                sent_packets += 1;
                sent_bytes += packet.len() as u64;
            }
        }
    }
    stats
        .packets_sent
        .fetch_add(sent_packets, Ordering::Relaxed);
    stats.bytes_sent.fetch_add(sent_bytes, Ordering::Relaxed);
    if is_video && sent_packets > 0 {
        stats.frames_sent.fetch_add(1, Ordering::Relaxed);
        if keyframe {
            stats.keyframes_sent.fetch_add(1, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_cipher(key: [u8; 32]) -> Aes256Gcm {
        new_cipher(&key).expect("cipher")
    }

    #[test]
    fn derived_keys_match_shared_android_vector() {
        let media_key: [u8; 32] = std::array::from_fn(|index| index as u8);
        let (video_key, audio_key) = derive_media_keys(&media_key);
        let to_hex = |bytes: &[u8]| {
            bytes
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        };
        assert_eq!(
            to_hex(&video_key),
            "062fadfee4819f788cf1a0a441a8ea94cd83a528aca2fdf619d8cd6bb27101e0"
        );
        assert_eq!(
            to_hex(&audio_key),
            "24c0e8cc206477cbe8145f51c050578dd58ca34abbfab00fcd9c2f33e3184220"
        );
    }

    #[test]
    fn packet_round_trip_and_tamper_detection() {
        let (video_key, audio_key) = derive_media_keys(&[7u8; 32]);
        assert_ne!(video_key, audio_key);
        let cipher = test_cipher(video_key);
        let sequence = AtomicU32::new(1);
        let packets = fragment_and_encrypt(
            &cipher,
            KIND_VIDEO,
            FLAG_KEYFRAME,
            &sequence,
            123_456,
            42,
            b"hello h264 access unit",
        );
        assert_eq!(packets.len(), 1);
        let (header, plaintext) = decode_packet(&cipher, &packets[0]).expect("decode");
        assert_eq!(header.kind, KIND_VIDEO);
        assert_eq!(header.flags, FLAG_KEYFRAME);
        assert_eq!(header.frame_id, 42);
        assert_eq!(header.timestamp_us, 123_456);
        assert_eq!(header.fragment_index, 0);
        assert_eq!(header.fragment_count, 1);
        assert_eq!(plaintext, b"hello h264 access unit");

        let mut tampered = packets[0].clone();
        tampered[10] ^= 0xff;
        assert!(decode_packet(&cipher, &tampered).is_err());

        let wrong = test_cipher(audio_key);
        assert!(decode_packet(&wrong, &packets[0]).is_err());
    }

    #[test]
    fn large_frame_is_fragmented_and_reassembled() {
        let cipher = test_cipher([3u8; 32]);
        let sequence = AtomicU32::new(10);
        let payload: Vec<u8> = (0..5000u32).map(|value| (value % 251) as u8).collect();
        let packets = fragment_and_encrypt(&cipher, KIND_VIDEO, 0, &sequence, 999, 7, &payload);
        assert_eq!(packets.len(), 5);
        let mut reassembled = Vec::new();
        for (index, packet) in packets.iter().enumerate() {
            let (header, plaintext) = decode_packet(&cipher, packet).expect("decode fragment");
            assert_eq!(header.fragment_index as usize, index);
            assert_eq!(header.fragment_count, 5);
            assert_eq!(header.sequence, 10 + index as u32);
            reassembled.extend_from_slice(&plaintext);
        }
        assert_eq!(reassembled, payload);
    }

    #[test]
    fn adaptive_bitrate_reduces_on_loss_and_recovers() {
        let mut adaptive = AdaptiveBitrate::new(8_000_000);
        let (reduced, changed) = adaptive.apply(&MediaFeedbackState {
            rtt_ms: 20,
            loss_permille: 50,
            decoded_fps: 55,
            target_bitrate: 0,
            request_keyframe: false,
        });
        assert!(changed);
        assert_eq!(reduced, 6_400_000);

        let (recovered, changed) = adaptive.apply(&MediaFeedbackState {
            rtt_ms: 15,
            loss_permille: 0,
            decoded_fps: 59,
            target_bitrate: 0,
            request_keyframe: false,
        });
        assert!(changed);
        assert!(recovered > reduced);
    }

    #[test]
    fn adaptive_bitrate_respects_cap_and_floor() {
        let mut adaptive = AdaptiveBitrate::new(8_000_000);
        let (capped, _) = adaptive.apply(&MediaFeedbackState {
            target_bitrate: 4_000_000,
            decoded_fps: 60,
            ..Default::default()
        });
        assert!(capped <= 4_000_000);

        for _ in 0..20 {
            adaptive.apply(&MediaFeedbackState {
                rtt_ms: 150,
                loss_permille: 100,
                decoded_fps: 20,
                target_bitrate: 0,
                request_keyframe: false,
            });
        }
        assert_eq!(adaptive.current_bps, MIN_BITRATE_BPS);
    }
}
