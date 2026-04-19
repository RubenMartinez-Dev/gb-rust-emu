/// Wave channel (channel 3).
///
/// Plays a 32-sample 4-bit waveform from wave RAM (0xFF30–0xFF3F).
pub struct WaveChannel {
    pub enabled: bool,       // NR30 bit 7: DAC enabled
    pub length_load: u8,     // NR31: length counter load (256 - n)
    pub volume_code: u8,     // NR32 bits 6-5: 0=mute, 1=100%, 2=50%, 3=25%
    pub freq: u16,           // NR33/NR34 bits: 11-bit frequency
    pub length_enable: bool, // NR34 bit 6

    pub wave_ram: [u8; 16], // 0xFF30–0xFF3F (each byte = two 4-bit samples)

    // Internal state
    active: bool,
    freq_timer: u16,
    length_counter: u16,
    sample_index: u8, // 0–31
}

impl WaveChannel {
    pub fn new() -> Self {
        Self {
            enabled: false,
            length_load: 0,
            volume_code: 0,
            freq: 0,
            length_enable: false,
            wave_ram: [0; 16],
            active: false,
            freq_timer: 0,
            length_counter: 0,
            sample_index: 0,
        }
    }

    pub fn trigger(&mut self) {
        self.active = self.enabled;
        if self.length_counter == 0 {
            self.length_counter = 256;
        }
        self.freq_timer = (2048 - self.freq) * 2;
        self.sample_index = 0;
    }

    pub fn tick(&mut self, t_cycles: u32) -> u8 {
        if !self.active || !self.enabled {
            return 0;
        }
        let mut cycles = t_cycles;
        while cycles > 0 {
            let step = cycles.min(self.freq_timer as u32) as u16;
            self.freq_timer -= step;
            cycles -= step as u32;
            if self.freq_timer == 0 {
                self.freq_timer = (2048 - self.freq) * 2;
                self.sample_index = (self.sample_index + 1) & 31;
            }
        }
        let byte = self.wave_ram[self.sample_index as usize / 2];
        let nibble = if self.sample_index & 1 == 0 { byte >> 4 } else { byte & 0xF };
        match self.volume_code {
            0 => 0,
            1 => nibble,
            2 => nibble >> 1,
            3 => nibble >> 2,
            _ => 0,
        }
    }

    pub fn clock_length(&mut self) {
        if self.length_enable && self.length_counter > 0 {
            self.length_counter -= 1;
            if self.length_counter == 0 {
                self.active = false;
            }
        }
    }
}

impl Default for WaveChannel {
    fn default() -> Self {
        Self::new()
    }
}
