use bitflags::bitflags;

bitflags! {
    /// CPU flag register (lower byte of AF).
    /// Only the upper 4 bits are used; the lower 4 are always 0.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Flags: u8 {
        /// Zero flag — set when the result of an operation is 0.
        const Z = 1 << 7;
        /// Subtract flag — set when the last operation was a subtraction.
        const N = 1 << 6;
        /// Half-carry flag — set when carry from bit 3 to bit 4 occurred.
        const H = 1 << 5;
        /// Carry flag — set when overflow out of bit 7 (or borrow into bit 7).
        const C = 1 << 4;
    }
}

/// All CPU registers for the Sharp LR35902.
#[derive(Clone, Debug, Default)]
pub struct Registers {
    pub a: u8,
    pub f: Flags,
    pub b: u8,
    pub c: u8,
    pub d: u8,
    pub e: u8,
    pub h: u8,
    pub l: u8,
    pub sp: u16,
    pub pc: u16,
}

impl Registers {
    /// Initialize registers to the post-boot-ROM state (DMG).
    pub fn power_on() -> Self {
        Self {
            a: 0x01,
            f: Flags::Z | Flags::H | Flags::C,
            b: 0x00,
            c: 0x13,
            d: 0x00,
            e: 0xD8,
            h: 0x01,
            l: 0x4D,
            sp: 0xFFFE,
            pc: 0x0100,
        }
    }

    // ── 16-bit register pairs ──────────────────────────────────────────────

    #[inline] pub fn af(&self) -> u16 { (self.a as u16) << 8 | (self.f.bits() & 0xF0) as u16 }
    #[inline] pub fn bc(&self) -> u16 { (self.b as u16) << 8 | self.c as u16 }
    #[inline] pub fn de(&self) -> u16 { (self.d as u16) << 8 | self.e as u16 }
    #[inline] pub fn hl(&self) -> u16 { (self.h as u16) << 8 | self.l as u16 }

    #[inline]
    pub fn set_af(&mut self, v: u16) {
        self.a = (v >> 8) as u8;
        // Lower 4 bits of F are always 0 on real hardware.
        self.f = Flags::from_bits_truncate((v as u8) & 0xF0);
    }
    #[inline] pub fn set_bc(&mut self, v: u16) { self.b = (v >> 8) as u8; self.c = v as u8; }
    #[inline] pub fn set_de(&mut self, v: u16) { self.d = (v >> 8) as u8; self.e = v as u8; }
    #[inline] pub fn set_hl(&mut self, v: u16) { self.h = (v >> 8) as u8; self.l = v as u8; }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn af_roundtrip() {
        let mut r = Registers::default();
        r.set_af(0x12B0);
        assert_eq!(r.a, 0x12);
        assert_eq!(r.f.bits(), 0xB0);
        assert_eq!(r.af(), 0x12B0);
    }

    #[test]
    fn f_lower_nibble_always_zero() {
        let mut r = Registers::default();
        r.set_af(0x00FF); // lower nibble should be cleared
        assert_eq!(r.f.bits() & 0x0F, 0);
    }
}
