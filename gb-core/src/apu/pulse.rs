/// Pulse channel (channels 1 and 2).
///
/// Channel 1 additionally has a frequency sweep unit.
pub struct PulseChannel {
    // NRx1
    pub duty: u8,        // bits 7-6: wave duty (0-3)
    pub length_load: u8, // bits 5-0: length counter load (64 - n)
    // NRx2
    pub env_start: u8,   // bits 7-4: envelope initial volume
    pub env_add: bool,   // bit 3: envelope direction (false=decrease)
    pub env_period: u8,  // bits 2-0: envelope period
    // NRx3 / NRx4
    pub freq: u16,       // 11-bit frequency
    pub length_enable: bool,

    // Internal state
    enabled: bool,
    duty_pos: u8,
    freq_timer: u16,
    length_counter: u8,
    env_volume: u8,
    env_timer: u8,

    // Sweep (channel 1 only)
    pub has_sweep: bool,
    pub sweep_period: u8,
    pub sweep_negate: bool,
    pub sweep_shift: u8,
    sweep_timer: u8,
    sweep_freq: u16,
    sweep_enabled: bool,
}

const DUTY_TABLE: [[u8; 8]; 4] = [
    [0, 0, 0, 0, 0, 0, 0, 1], // 12.5%
    [1, 0, 0, 0, 0, 0, 0, 1], // 25%
    [1, 0, 0, 0, 1, 1, 1, 1], // 50%
    [0, 1, 1, 1, 1, 1, 1, 0], // 75%
];

impl PulseChannel {
    pub fn new(has_sweep: bool) -> Self {
        Self {
            duty: 0,
            length_load: 0,
            env_start: 0,
            env_add: false,
            env_period: 0,
            freq: 0,
            length_enable: false,
            enabled: false,
            duty_pos: 0,
            freq_timer: 0,
            length_counter: 0,
            env_volume: 0,
            env_timer: 0,
            has_sweep,
            sweep_period: 0,
            sweep_negate: false,
            sweep_shift: 0,
            sweep_timer: 0,
            sweep_freq: 0,
            sweep_enabled: false,
        }
    }

    pub fn trigger(&mut self) {
        self.enabled = true;
        if self.length_counter == 0 {
            self.length_counter = 64;
        }
        self.freq_timer = (2048 - self.freq) * 4;
        self.env_volume = self.env_start;
        self.env_timer = self.env_period;

        if self.has_sweep {
            self.sweep_freq = self.freq;
            self.sweep_timer = if self.sweep_period != 0 { self.sweep_period } else { 8 };
            self.sweep_enabled = self.sweep_period != 0 || self.sweep_shift != 0;
        }
    }

    /// Advance the frequency timer by `t_cycles` T-cycles. Returns current output (0 or 1).
    pub fn tick(&mut self, t_cycles: u32) -> u8 {
        let mut cycles = t_cycles;
        while cycles > 0 {
            if self.freq_timer > 0 {
                let step = cycles.min(self.freq_timer as u32) as u16;
                self.freq_timer -= step;
                cycles -= step as u32;
            }
            if self.freq_timer == 0 {
                self.duty_pos = (self.duty_pos + 1) & 7;
                self.freq_timer = (2048 - self.freq) * 4;
            }
        }
        if self.enabled { DUTY_TABLE[self.duty as usize][self.duty_pos as usize] * self.env_volume } else { 0 }
    }

    /// Called by the frame sequencer every 256 Hz (length clock).
    pub fn clock_length(&mut self) {
        if self.length_enable && self.length_counter > 0 {
            self.length_counter -= 1;
            if self.length_counter == 0 {
                self.enabled = false;
            }
        }
    }

    /// Called by the frame sequencer every 64 Hz (envelope clock).
    pub fn clock_envelope(&mut self) {
        if self.env_period == 0 {
            return;
        }
        if self.env_timer > 0 {
            self.env_timer -= 1;
        }
        if self.env_timer == 0 {
            self.env_timer = self.env_period;
            if self.env_add && self.env_volume < 15 {
                self.env_volume += 1;
            } else if !self.env_add && self.env_volume > 0 {
                self.env_volume -= 1;
            }
        }
    }

    /// Called every 128 Hz (sweep clock, channel 1 only).
    pub fn clock_sweep(&mut self) {
        if !self.has_sweep {
            return;
        }
        if self.sweep_timer > 0 {
            self.sweep_timer -= 1;
        }
        if self.sweep_timer == 0 {
            self.sweep_timer = if self.sweep_period != 0 { self.sweep_period } else { 8 };
            if self.sweep_enabled && self.sweep_period != 0 {
                let new_freq = self.sweep_calculate();
                if new_freq <= 2047 && self.sweep_shift != 0 {
                    self.freq = new_freq;
                    self.sweep_freq = new_freq;
                }
                // Overflow check
                self.sweep_calculate();
            }
        }
    }

    fn sweep_calculate(&mut self) -> u16 {
        let delta = self.sweep_freq >> self.sweep_shift;
        let new_freq = if self.sweep_negate {
            self.sweep_freq.wrapping_sub(delta)
        } else {
            self.sweep_freq.wrapping_add(delta)
        };
        if new_freq > 2047 {
            self.enabled = false;
        }
        new_freq
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
}
