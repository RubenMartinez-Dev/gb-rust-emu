/// Audio output via `cpal`.
///
/// Feeds samples from the emulator's APU sample buffer to the system audio
/// device using a lock-free ring buffer shared between the emulator thread and
/// the cpal callback thread.
///
/// This is a minimal stub — the ring buffer integration with `gb-core`'s
/// `Apu::sample_buffer` is wired up in Phase 4.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::Stream;

pub struct AudioStream {
    _stream: Stream,
}

impl AudioStream {
    pub fn new(sample_rate: u32) -> Self {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .expect("no audio output device");

        let config = cpal::StreamConfig {
            channels: 2,
            sample_rate: cpal::SampleRate(sample_rate),
            buffer_size: cpal::BufferSize::Default,
        };

        let stream = device
            .build_output_stream(
                &config,
                move |data: &mut [f32], _| {
                    // Silence until the ring buffer is wired up in Phase 4
                    for sample in data.iter_mut() {
                        *sample = 0.0;
                    }
                },
                |err| eprintln!("audio error: {}", err),
                None,
            )
            .expect("failed to build audio stream");

        stream.play().expect("failed to start audio stream");

        Self { _stream: stream }
    }
}
