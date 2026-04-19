/// Game Boy joypad buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoypadKey {
    Right,
    Left,
    Up,
    Down,
    A,
    B,
    Select,
    Start,
}

/// Joypad register model.
///
/// The P1/JOYP register (0xFF00) uses active-low logic:
/// - Bit 5 low → select D-pad row
/// - Bit 4 low → select button row
/// A pressed key reads as 0 in its bit position.
pub struct Joypad {
    /// Currently pressed keys as a bitmask (bit = JoypadKey index).
    pressed: u8,
    /// The byte last written to P1 (upper nibble selects row).
    pub p1: u8,
}

impl Joypad {
    pub fn new() -> Self {
        Self { pressed: 0x00, p1: 0xFF }
    }

    fn key_bit(key: JoypadKey) -> u8 {
        match key {
            JoypadKey::Right  => 0,
            JoypadKey::Left   => 1,
            JoypadKey::Up     => 2,
            JoypadKey::Down   => 3,
            JoypadKey::A      => 4,
            JoypadKey::B      => 5,
            JoypadKey::Select => 6,
            JoypadKey::Start  => 7,
        }
    }

    pub fn press(&mut self, key: JoypadKey) {
        self.pressed |= 1 << Self::key_bit(key);
    }

    pub fn release(&mut self, key: JoypadKey) {
        self.pressed &= !(1 << Self::key_bit(key));
    }

    /// Write to P1 (selects which row to read).
    pub fn write(&mut self, val: u8) {
        self.p1 = val | 0xCF; // bits 6,7 unused, bits 0-3 are output
    }

    /// Read P1. Active-low: a pressed key drives its bit to 0.
    pub fn read(&self) -> u8 {
        let select = self.p1;
        let mut result = 0x0F; // all released = 1111

        if select & 0x20 == 0 {
            // D-pad row selected
            if self.pressed & (1 << 0) != 0 { result &= !0x01; } // Right
            if self.pressed & (1 << 1) != 0 { result &= !0x02; } // Left
            if self.pressed & (1 << 2) != 0 { result &= !0x04; } // Up
            if self.pressed & (1 << 3) != 0 { result &= !0x08; } // Down
        }
        if select & 0x10 == 0 {
            // Button row selected
            if self.pressed & (1 << 4) != 0 { result &= !0x01; } // A
            if self.pressed & (1 << 5) != 0 { result &= !0x02; } // B
            if self.pressed & (1 << 6) != 0 { result &= !0x04; } // Select
            if self.pressed & (1 << 7) != 0 { result &= !0x08; } // Start
        }

        (select & 0xF0) | result
    }
}

impl Default for Joypad {
    fn default() -> Self {
        Self::new()
    }
}
