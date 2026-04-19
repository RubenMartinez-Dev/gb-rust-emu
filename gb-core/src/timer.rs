/// Game Boy timer — falling-edge model.
///
/// The 16-bit `div` counter is the source of truth:
/// - DIV register (0xFF04) is `div >> 8`
/// - Writing to DIV resets the full 16-bit counter to 0 (which can spuriously
///   trigger TIMA — required for mooneye timer tests)
///
/// TIMA increments on the **falling edge** of the TAC-selected bit in `div`.
/// On overflow TIMA is reset to TMA and a Timer interrupt is requested after
/// a 4-T-cycle delay (the overflow "glitch" window).
pub struct Timer {
    /// Internal 16-bit divider counter. `div >> 8` maps to register 0xFF04.
    pub div: u16,
    /// Timer counter (0xFF05).
    pub tima: u8,
    /// Timer modulo (0xFF06).
    pub tma: u8,
    /// Timer control (0xFF07): bit2=enable, bits1-0=clock select.
    pub tac: u8,
    /// Countdown (T-cycles) until TIMA overflow is committed.
    /// 0 = no pending overflow. Set to 4 on overflow.
    tima_overflow_delay: u8,
}

impl Timer {
    pub fn new() -> Self {
        Self {
            div: 0xABCC, // post-boot value
            tima: 0,
            tma: 0,
            tac: 0,
            tima_overflow_delay: 0,
        }
    }

    /// Advance the timer by `t_cycles` T-cycles and update `if_reg` if a
    /// Timer interrupt is triggered.
    pub fn tick(&mut self, t_cycles: u32, if_reg: &mut u8) {
        for _ in 0..t_cycles {
            // Delayed overflow commit (4-T-cycle window)
            if self.tima_overflow_delay > 0 {
                self.tima_overflow_delay -= 1;
                if self.tima_overflow_delay == 0 {
                    self.tima = self.tma;
                    *if_reg |= crate::interrupts::TIMER;
                }
            }

            let old_div = self.div;
            self.div = self.div.wrapping_add(1);

            // Falling-edge detection on the TAC-selected bit
            let bit = self.tac_bit();
            let enabled = self.tac & 0x04 != 0;
            if enabled && (old_div & bit != 0) && (self.div & bit == 0) {
                let (new_tima, overflow) = self.tima.overflowing_add(1);
                if overflow {
                    self.tima = 0x00; // stays 0 during the 4-cycle window
                    self.tima_overflow_delay = 4;
                } else {
                    self.tima = new_tima;
                }
            }
        }
    }

    fn tac_bit(&self) -> u16 {
        match self.tac & 0x03 {
            0 => 1 << 9, // 4096 Hz (every 1024 T-cycles)
            1 => 1 << 3, // 262144 Hz (every 16 T-cycles)
            2 => 1 << 5, // 65536 Hz (every 64 T-cycles)
            3 => 1 << 7, // 16384 Hz (every 256 T-cycles)
            _ => unreachable!(),
        }
    }

    /// Write to the DIV register. Resets the full 16-bit counter which may
    /// cause a spurious TIMA increment (falling edge if the selected bit was 1).
    pub fn write_div(&mut self, if_reg: &mut u8) {
        let old_div = self.div;
        self.div = 0;
        let bit = self.tac_bit();
        let enabled = self.tac & 0x04 != 0;
        if enabled && (old_div & bit != 0) {
            // Falling edge occurred
            let (new_tima, overflow) = self.tima.overflowing_add(1);
            if overflow {
                self.tima = 0x00;
                self.tima_overflow_delay = 4;
            } else {
                self.tima = new_tima;
            }
        }
        // Suppress any already-pending overflow when DIV is cleared?
        // On real hardware the behaviour is debated; for now leave it.
        let _ = if_reg;
    }

    /// Write to TAC. Changing clock select can trigger a falling edge.
    pub fn write_tac(&mut self, val: u8, if_reg: &mut u8) {
        let old_bit = self.tac_bit();
        let old_enabled = self.tac & 0x04 != 0;
        self.tac = val & 0x07;
        let new_bit = self.tac_bit();
        let new_enabled = self.tac & 0x04 != 0;

        // Falling edge if old signal was high and new is low
        let old_signal = old_enabled && (self.div & old_bit != 0);
        let new_signal = new_enabled && (self.div & new_bit != 0);
        if old_signal && !new_signal {
            let (new_tima, overflow) = self.tima.overflowing_add(1);
            if overflow {
                self.tima = 0x00;
                self.tima_overflow_delay = 4;
            } else {
                self.tima = new_tima;
            }
        }
        let _ = if_reg;
    }
}

impl Default for Timer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn div_increments() {
        let mut t = Timer::new();
        t.div = 0;
        let mut if_reg = 0u8;
        t.tick(256, &mut if_reg); // 256 T-cycles → DIV should have incremented
        assert!(t.div > 0);
    }

    #[test]
    fn write_div_resets() {
        let mut t = Timer::new();
        t.div = 0xFFFF;
        let mut if_reg = 0u8;
        t.write_div(&mut if_reg);
        assert_eq!(t.div, 0);
    }
}
