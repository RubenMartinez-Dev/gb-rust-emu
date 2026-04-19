/// ROM-only cartridge (type 0x00).
/// 32 KiB ROM, no external RAM, no banking.
pub struct RomOnly {
    rom: Vec<u8>,
}

impl RomOnly {
    pub fn new(rom: Vec<u8>) -> Self {
        Self { rom }
    }

    pub fn read_rom(&self, addr: u16) -> u8 {
        self.rom.get(addr as usize).copied().unwrap_or(0xFF)
    }

    pub fn write_rom(&mut self, _addr: u16, _val: u8) {
        // Writes to ROM are silently ignored
    }

    pub fn read_ram(&self, _addr: u16) -> u8 {
        0xFF
    }

    pub fn write_ram(&mut self, _addr: u16, _val: u8) {}
}
