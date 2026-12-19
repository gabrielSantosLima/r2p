use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{SystemTime, UNIX_EPOCH};

use opus::{Application, Bitrate, Channels, Encoder};
use wasapi::*;

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const FRAME_SAMPLES: usize = 960; // 20 ms at 48 kHz
const FRAME_VALUES: usize = FRAME_SAMPLES * CHANNELS;

#[derive(Debug, Clone)]
pub struct AudioPacket {
    /// True for the 19-byte OpusHead codec configuration packet.
    pub opus_head: bool,
    pub timestamp_us: u64,
    pub sequence: u32,
    pub data: Vec<u8>,
}

pub struct AudioPipeline {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl AudioPipeline {
    pub fn start(on_packet: impl Fn(AudioPacket) + Send + 'static) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop);
        let join = thread::Builder::new()
            .name("r2p-audio".to_owned())
            .spawn(move || {
                if let Err(err) = run_audio(thread_stop, on_packet) {
                    tracing::error!(event = "audio_pipeline_error", error = %err);
                }
            })
            .map_err(|err| format!("failed to spawn audio thread: {err}"))?;
        Ok(Self {
            stop,
            join: Some(join),
        })
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for AudioPipeline {
    fn drop(&mut self) {
        self.stop();
    }
}

fn opus_head() -> Vec<u8> {
    // OpusHead: version 1, stereo, pre-skip 312, input rate 48000, gain 0, mapping 0.
    vec![
        b'O', b'p', b'u', b's', b'H', b'e', b'a', b'd', 1, 2, 0x38, 0x01, 0x80, 0xBB, 0x00, 0x00,
        0x00, 0x00, 0x00,
    ]
}

fn run_audio(stop: Arc<AtomicBool>, on_packet: impl Fn(AudioPacket)) -> Result<(), String> {
    initialize_mta()
        .ok()
        .map_err(|err| format!("COM init failed: {err:?}"))?;
    let enumerator =
        DeviceEnumerator::new().map_err(|err| format!("audio enumerator failed: {err:?}"))?;
    let device = enumerator
        .get_default_device(Direction::Render)
        .map_err(|err| format!("default render device unavailable: {err:?}"))?;
    let mut audio_client = device
        .get_iaudioclient()
        .map_err(|err| format!("audio client unavailable: {err:?}"))?;
    let desired_format = WaveFormat::new(32, 32, SampleType::Float, SAMPLE_RATE as usize, 2, None);
    let (_default_period, min_period) = audio_client
        .get_device_period()
        .map_err(|err| format!("audio device period unavailable: {err:?}"))?;
    let mode = StreamMode::EventsShared {
        autoconvert: true,
        buffer_duration_hns: min_period,
    };
    audio_client
        .initialize_client(&desired_format, Direction::Capture, mode, None)
        .map_err(|err| format!("loopback init failed: {err:?}"))?;
    let event = audio_client
        .set_get_eventhandle()
        .map_err(|err| format!("audio event handle unavailable: {err:?}"))?;
    let capture_client = audio_client
        .get_audiocaptureclient()
        .map_err(|err| format!("audio capture client unavailable: {err:?}"))?;

    let mut encoder = Encoder::new(SAMPLE_RATE, Channels::Stereo, Application::LowDelay)
        .map_err(|err| format!("opus encoder init failed: {err}"))?;
    encoder
        .set_bitrate(Bitrate::Bits(96_000))
        .map_err(|err| format!("opus bitrate failed: {err}"))?;
    let _ = encoder.set_vbr(true);
    let _ = encoder.set_complexity(5);
    let _ = encoder.set_inband_fec(false);

    let mut sequence = 0u32;
    on_packet(AudioPacket {
        opus_head: true,
        timestamp_us: epoch_us(),
        sequence: 0,
        data: opus_head(),
    });

    audio_client
        .start_stream()
        .map_err(|err| format!("audio start failed: {err:?}"))?;

    let mut queue: VecDeque<u8> = VecDeque::with_capacity(1024 * 1024);
    let mut samples: Vec<f32> = Vec::with_capacity(FRAME_VALUES * 2);
    let mut output = vec![0u8; 4000];

    while !stop.load(Ordering::Relaxed) {
        if let Err(err) = capture_client.read_from_device_to_deque(&mut queue) {
            tracing::debug!(event = "audio_read_error", error = %format!("{err:?}"));
        }

        let complete_bytes = queue.len() - (queue.len() % 4);
        for _ in 0..(complete_bytes / 4) {
            let b0 = queue.pop_front().unwrap_or(0);
            let b1 = queue.pop_front().unwrap_or(0);
            let b2 = queue.pop_front().unwrap_or(0);
            let b3 = queue.pop_front().unwrap_or(0);
            samples.push(f32::from_le_bytes([b0, b1, b2, b3]));
        }

        while samples.len() >= FRAME_VALUES {
            let frame: Vec<f32> = samples.drain(..FRAME_VALUES).collect();
            match encoder.encode_float(&frame, &mut output) {
                Ok(len) if len > 0 => {
                    sequence = sequence.wrapping_add(1);
                    on_packet(AudioPacket {
                        opus_head: false,
                        timestamp_us: epoch_us(),
                        sequence,
                        data: output[..len].to_vec(),
                    });
                }
                Ok(_) => {}
                Err(err) => tracing::warn!(event = "opus_encode_error", error = %err),
            }
        }

        if event.wait_for_event(10).is_err() {
            // Wait timeout is expected while the stream is idle.
        }
    }

    let _ = audio_client.stop_stream();
    Ok(())
}

fn epoch_us() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_micros() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opus_head_has_expected_layout() {
        let head = opus_head();
        assert_eq!(head.len(), 19);
        assert_eq!(&head[0..8], b"OpusHead");
        assert_eq!(head[8], 1);
        assert_eq!(head[9], 2);
        assert_eq!(u16::from_le_bytes([head[10], head[11]]), 312);
        assert_eq!(
            u32::from_le_bytes([head[12], head[13], head[14], head[15]]),
            48_000
        );
    }

    #[test]
    #[ignore]
    fn audio_pipeline_smoke() {
        use std::sync::{Arc, Mutex};
        use std::thread;
        use std::time::Duration;

        let packets = Arc::new(Mutex::new(Vec::<(bool, Vec<u8>)>::new()));
        let captured = Arc::clone(&packets);
        let mut pipeline = AudioPipeline::start(move |packet| {
            captured
                .lock()
                .unwrap()
                .push((packet.opus_head, packet.data));
        })
        .expect("start audio pipeline");
        thread::sleep(Duration::from_secs(2));
        pipeline.stop();
        let packets = packets.lock().unwrap();
        let count = packets.len();
        let audio_packets = packets.iter().filter(|(head, _)| !*head).count();
        let bytes: usize = packets.iter().map(|(_, data)| data.len()).sum();
        let mut decoder = opus::Decoder::new(48_000, Channels::Stereo).expect("opus decoder");
        let mut decoded_samples = 0usize;
        for (head, data) in packets.iter().filter(|(head, _)| !*head) {
            assert!(!*head);
            let mut out = vec![0i16; 5760 * 2];
            match decoder.decode(data, &mut out, false) {
                Ok(samples) => decoded_samples += samples,
                Err(err) => panic!("decode failed: {err}"),
            }
        }
        println!(
            "AUDIO_SMOKE packets={count} audio_packets={audio_packets} bytes={bytes} decoded_samples={decoded_samples}"
        );
        assert!(count >= 1, "expected the OpusHead config packet");
        assert!(decoded_samples > 0, "expected decoded audio samples");
    }
}
