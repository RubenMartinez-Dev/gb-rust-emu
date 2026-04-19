/// Interrupt bit masks used in the IF (0xFF0F) and IE (0xFFFF) registers.
/// Priority order: VBlank > LCD STAT > Timer > Serial > Joypad.
pub const VBLANK: u8 = 1 << 0;
pub const LCD_STAT: u8 = 1 << 1;
pub const TIMER: u8 = 1 << 2;
pub const SERIAL: u8 = 1 << 3;
pub const JOYPAD: u8 = 1 << 4;

/// Interrupt service routine jump vectors.
pub const VBLANK_VECTOR: u16 = 0x0040;
pub const LCD_STAT_VECTOR: u16 = 0x0048;
pub const TIMER_VECTOR: u16 = 0x0050;
pub const SERIAL_VECTOR: u16 = 0x0058;
pub const JOYPAD_VECTOR: u16 = 0x0060;

/// Return the vector for the given interrupt bit index (0-4).
pub fn vector(bit: u8) -> u16 {
    match bit {
        0 => VBLANK_VECTOR,
        1 => LCD_STAT_VECTOR,
        2 => TIMER_VECTOR,
        3 => SERIAL_VECTOR,
        4 => JOYPAD_VECTOR,
        _ => unreachable!("invalid interrupt bit"),
    }
}
