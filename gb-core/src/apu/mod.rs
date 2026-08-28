pub mod noise;
pub mod pulse;
pub mod wave;

use noise::NoiseChannel;
use pulse::PulseChannel;
use wave::WaveChannel;

/// Audio Processing Unit.
///
/// The frame sequencer runs at 512 Hz (every 8192 T-cycles) and clocks
/// length, envelope, and sweep counters at sub-rates.
///
/// Audio samples are produced at ~44100 Hz by accumulating T-cycles and
/// mixing the four channel outputs when the counter exceeds one sample period.
pub struct Apu {
    pub ch1: PulseChannel, // Pulse + sweep
    pub ch2: PulseChannel, // Pulse
    pub ch3: WaveChannel,  // Wave
    pub ch4: NoiseChannel, // Noise

    // NR50 — master volume / VIN routing
    pub nr50: u8,
    // NR51 — channel pan
    pub nr51: u8,
    // NR52 — power control / status
    pub nr52: u8,

    // Frame sequencer (512 Hz divider)
    fs_timer: u32,       // counts down T-cycles to next 512 Hz clock
    fs_step: u8,         // 0–7 frame sequencer step

    // Sample accumulator
    sample_timer: f32,
    sample_rate: f32,

    /// Ring buffer of mixed stereo samples, filled by tick().
    /// The app drains this buffer and feeds it to cpal.
    pub sample_buffer: Vec<f32>,
}

const CPU_FREQ: f32 = 4_194_304.0;
const FS_PERIOD: u32 = 8192; // T-cycles between frame sequencer ticks

impl Apu {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            ch1: PulseChannel::new(true),
            ch2: PulseChannel::new(false),
            ch3: WaveChannel::new(),
            ch4: NoiseChannel::new(),
            nr50: 0x77,
            nr51: 0xF3,
            nr52: 0xF1,
            fs_timer: FS_PERIOD,
            fs_step: 0,
            sample_timer: 0.0,
            sample_rate,
            sample_buffer: Vec::with_capacity(4096),
        }
    }

    pub fn tick(&mut self, t_cycles: u32) {
        if self.nr52 & 0x80 == 0 {
            // APU powered off
            return;
        }

        // Per-T-cycle processing: advance sample accumulator and frame sequencer
        let mut remaining = t_cycles;
        while remaining > 0 {
            let step = remaining.min(self.fs_timer);
            remaining -= step;
            self.fs_timer -= step;
            self.sample_timer += step as f32;

            if self.fs_timer == 0 {
                self.fs_timer = FS_PERIOD;
                self.clock_frame_sequencer();
            }

            // Generate samples
            let samples_per_cycle = self.sample_rate / CPU_FREQ;
            while self.sample_timer >= 1.0 / samples_per_cycle {
                self.sample_timer -= 1.0 / samples_per_cycle;
                self.push_sample();
            }
        }
    }

    fn clock_frame_sequencer(&mut self) {
        match self.fs_step {
            0 => self.clock_length(),
            1 => {}
            2 => { self.clock_length(); self.clock_sweep(); }
            3 => {}
            4 => self.clock_length(),
            5 => {}
            6 => { self.clock_length(); self.clock_sweep(); }
            7 => self.clock_envelope(),
            _ => unreachable!(),
        }
        self.fs_step = (self.fs_step + 1) & 7;
    }

    fn clock_length(&mut self) {
        self.ch1.clock_length();
        self.ch2.clock_length();
        self.ch3.clock_length();
        self.ch4.clock_length();
    }

    fn clock_envelope(&mut self) {
        self.ch1.clock_envelope();
        self.ch2.clock_envelope();
        self.ch4.clock_envelope();
    }

    fn clock_sweep(&mut self) {
        self.ch1.clock_sweep();
    }

    fn push_sample(&mut self) {
        // Mix channels (each 0–15) and normalise to [-1.0, 1.0]
        let c1 = self.ch1.tick(0) as f32;
        let c2 = self.ch2.tick(0) as f32;
        let c3 = self.ch3.tick(0) as f32;
        let c4 = self.ch4.tick(0) as f32;

        let left_vol = ((self.nr50 >> 4) & 7) as f32 / 7.0;
        let right_vol = (self.nr50 & 7) as f32 / 7.0;

        let left = (c1 * ((self.nr51 >> 4) & 1) as f32
            + c2 * ((self.nr51 >> 5) & 1) as f32
            + c3 * ((self.nr51 >> 6) & 1) as f32
            + c4 * ((self.nr51 >> 7) & 1) as f32)
            / (15.0 * 4.0)
            * left_vol;

        let right = (c1 * (self.nr51 & 1) as f32
            + c2 * ((self.nr51 >> 1) & 1) as f32
            + c3 * ((self.nr51 >> 2) & 1) as f32
            + c4 * ((self.nr51 >> 3) & 1) as f32)
            / (15.0 * 4.0)
            * right_vol;

        self.sample_buffer.push(left);
        self.sample_buffer.push(right);
    }

    // ── Register reads ────────────────────────────────────────────────────

    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF10 => 0x80 | (self.ch1.sweep_period << 4) | (self.ch1.sweep_negate as u8) << 3 | self.ch1.sweep_shift,
            0xFF11 => (self.ch1.duty << 6) | 0x3F,
            0xFF12 => (self.ch1.env_start << 4) | (self.ch1.env_add as u8) << 3 | self.ch1.env_period,
            0xFF13 => 0xFF, // write-only
            0xFF14 => (self.ch1.length_enable as u8) << 6 | 0xBF,

            0xFF16 => (self.ch2.duty << 6) | 0x3F,
            0xFF17 => (self.ch2.env_start << 4) | (self.ch2.env_add as u8) << 3 | self.ch2.env_period,
            0xFF18 => 0xFF,
            0xFF19 => (self.ch2.length_enable as u8) << 6 | 0xBF,

            0xFF1A => (self.ch3.enabled as u8) << 7 | 0x7F,
            0xFF1B => 0xFF,
            0xFF1C => (self.ch3.volume_code << 5) | 0x9F,
            0xFF1D => 0xFF,
            0xFF1E => (self.ch3.length_enable as u8) << 6 | 0xBF,

            0xFF20 => 0xFF,
            0xFF21 => (self.ch4.env_start << 4) | (self.ch4.env_add as u8) << 3 | self.ch4.env_period,
            0xFF22 => (self.ch4.clock_shift << 4) | (self.ch4.width_mode as u8) << 3 | self.ch4.divisor_code,
            0xFF23 => (self.ch4.length_enable as u8) << 6 | 0xBF,

            0xFF24 => self.nr50,
            0xFF25 => self.nr51,
            0xFF26 => {
                let mut v = self.nr52 & 0x80;
                if self.ch1.is_enabled() { v |= 1; }
                if self.ch2.is_enabled() { v |= 2; }
                if self.ch3.enabled      { v |= 4; }
                if self.ch4.is_enabled() { v |= 8; }
                v | 0x70
            }

            0xFF30..=0xFF3F => self.ch3.wave_ram[(addr - 0xFF30) as usize],

            _ => 0xFF,
        }
    }

    // ── Register writes ───────────────────────────────────────────────────

    pub fn write(&mut self, addr: u16, val: u8) {
        // All registers except NR52 bit 7 are disabled when APU is off
        if self.nr52 & 0x80 == 0 && addr != 0xFF26 {
            if addr >= 0xFF30 && addr <= 0xFF3F {
                self.ch3.wave_ram[(addr - 0xFF30) as usize] = val;
            }
            return;
        }

        match addr {
            // CH1
            0xFF10 => {
                self.ch1.sweep_period = (val >> 4) & 7;
                self.ch1.sweep_negate = val & 0x08 != 0;
                self.ch1.sweep_shift  = val & 7;
            }
            0xFF11 => {
                self.ch1.duty = val >> 6;
                self.ch1.length_load = val & 0x3F;
            }
            0xFF12 => {
                self.ch1.env_start  = val >> 4;
                self.ch1.env_add    = val & 0x08 != 0;
                self.ch1.env_period = val & 7;
            }
            0xFF13 => { self.ch1.freq = (self.ch1.freq & 0x700) | val as u16; }
            0xFF14 => {
                self.ch1.freq = (self.ch1.freq & 0x0FF) | (((val & 7) as u16) << 8);
                self.ch1.length_enable = val & 0x40 != 0;
                if val & 0x80 != 0 { self.ch1.trigger(); }
            }

            // CH2
            0xFF16 => {
                self.ch2.duty = val >> 6;
                self.ch2.length_load = val & 0x3F;
            }
            0xFF17 => {
                self.ch2.env_start  = val >> 4;
                self.ch2.env_add    = val & 0x08 != 0;
                self.ch2.env_period = val & 7;
            }
            0xFF18 => { self.ch2.freq = (self.ch2.freq & 0x700) | val as u16; }
            0xFF19 => {
                self.ch2.freq = (self.ch2.freq & 0x0FF) | (((val & 7) as u16) << 8);
                self.ch2.length_enable = val & 0x40 != 0;
                if val & 0x80 != 0 { self.ch2.trigger(); }
            }

            // CH3
            0xFF1A => { self.ch3.enabled = val & 0x80 != 0; }
            0xFF1B => { self.ch3.length_load = val; }
            0xFF1C => { self.ch3.volume_code = (val >> 5) & 3; }
            0xFF1D => { self.ch3.freq = (self.ch3.freq & 0x700) | val as u16; }
            0xFF1E => {
                self.ch3.freq = (self.ch3.freq & 0x0FF) | (((val & 7) as u16) << 8);
                self.ch3.length_enable = val & 0x40 != 0;
                if val & 0x80 != 0 { self.ch3.trigger(); }
            }

            // CH4
            0xFF20 => { self.ch4.length_load = val & 0x3F; }
            0xFF21 => {
                self.ch4.env_start  = val >> 4;
                self.ch4.env_add    = val & 0x08 != 0;
                self.ch4.env_period = val & 7;
            }
            0xFF22 => {
                self.ch4.clock_shift  = val >> 4;
                self.ch4.width_mode   = val & 0x08 != 0;
                self.ch4.divisor_code = val & 7;
            }
            0xFF23 => {
                self.ch4.length_enable = val & 0x40 != 0;
                if val & 0x80 != 0 { self.ch4.trigger(); }
            }

            // Control
            0xFF24 => { self.nr50 = val; }
            0xFF25 => { self.nr51 = val; }
            0xFF26 => {
                if val & 0x80 == 0 {
                    // Power off: clear all registers (simplified: just zero flags)
                    self.nr52 = 0x00;
                } else {
                    self.nr52 |= 0x80;
                }
            }

            // Wave RAM
            0xFF30..=0xFF3F => {
                self.ch3.wave_ram[(addr - 0xFF30) as usize] = val;
            }

            _ => {}
        }
    }
}
