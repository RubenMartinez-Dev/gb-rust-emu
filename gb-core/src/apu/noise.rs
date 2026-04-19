/// Noise channel (channel 4).
///
/// Uses a Linear Feedback Shift Register (LFSR) to generate pseudo-random noise.
pub struct NoiseChannel {
    pub length_load: u8,    // NR41 bits 5-0
    pub env_start: u8,      // NR42 bits 7-4
    pub env_add: bool,      // NR42 bit 3
    pub env_period: u8,     // NR42 bits 2-0
    pub clock_shift: u8,    // NR43 bits 7-4
    pub width_mode: bool,   // NR43 bit 3: false=15-bit LFSR, true=7-bit
    pub divisor_code: u8,   // NR43 bits 2-0
    pub length_enable: bool,// NR44 bit 6

    // Internal state
    enabled: bool,
    lfsr: u16, // 15-bit LFSR
    freq_timer: u32,
    length_counter: u8,
    env_volume: u8,
    env_timer: u8,
}

const DIVISORS: [u32; 8] = [8, 16, 32, 48, 64, 80, 96, 112];

impl NoiseChannel {
    pub fn new() -> Self {
        Self {
            length_load: 0,
            env_start: 0,
            env_add: false,
            env_period: 0,
            clock_shift: 0,
            width_mode: false,
            divisor_code: 0,
            length_enable: false,
            enabled: false,
            lfsr: 0x7FFF,
            freq_timer: 0,
            length_counter: 0,
            env_volume: 0,
            env_timer: 0,
        }
    }

    pub fn trigger(&mut self) {
        self.enabled = true;
        if self.length_counter == 0 {
            self.length_counter = 64;
        }
        self.freq_timer = DIVISORS[self.divisor_code as usize] << self.clock_shift;
        self.lfsr = 0x7FFF;
        self.env_volume = self.env_start;
        self.env_timer = self.env_period;
    }

    pub fn tick(&mut self, t_cycles: u32) -> u8 {
        if !self.enabled {
            return 0;
        }
        let mut cycles = t_cycles;
        while cycles > 0 {
            let step = cycles.min(self.freq_timer);
            self.freq_timer -= step;
            cycles -= step;
            if self.freq_timer == 0 {
                self.freq_timer = DIVISORS[self.divisor_code as usize] << self.clock_shift;
                let xor_result = (self.lfsr & 1) ^ ((self.lfsr >> 1) & 1);
                self.lfsr = (self.lfsr >> 1) | (xor_result << 14);
                if self.width_mode {
                    self.lfsr = (self.lfsr & !0x40) | (xor_result << 6);
                }
            }
        }
        if self.lfsr & 1 == 0 { self.env_volume } else { 0 }
    }

    pub fn clock_length(&mut self) {
        if self.length_enable && self.length_counter > 0 {
            self.length_counter -= 1;
            if self.length_counter == 0 {
                self.enabled = false;
            }
        }
    }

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

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
}

impl Default for NoiseChannel {
    fn default() -> Self {
        Self::new()
    }
}
