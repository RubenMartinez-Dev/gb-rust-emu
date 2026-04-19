/// MBC5 cartridge controller.
///
/// Supports up to 8 MiB ROM (512 banks × 16 KiB) and up to 128 KiB RAM
/// (16 banks × 8 KiB). Uses a 9-bit ROM bank register split across two writes.
pub struct Mbc5 {
    rom: Vec<u8>,
    ram: Vec<u8>,
    rom_bank: u16,    // 9-bit bank number
    ram_bank: u8,
    ram_enabled: bool,
    num_rom_banks: usize,
    #[allow(dead_code)]
    num_ram_banks: usize,
}

impl Mbc5 {
    pub fn new(rom: Vec<u8>, num_ram_banks: usize) -> Self {
        let num_rom_banks = (rom.len() / 0x4000).max(2);
        let ram_size = num_ram_banks * 0x2000;
        Self {
            rom,
            ram: vec![0xFF; ram_size],
            rom_bank: 1,
            ram_bank: 0,
            ram_enabled: false,
            num_rom_banks,
            num_ram_banks,
        }
    }

    pub fn read_rom(&self, addr: u16) -> u8 {
        let offset = if addr < 0x4000 {
            addr as usize
        } else {
            let bank = self.rom_bank as usize % self.num_rom_banks;
            bank * 0x4000 + (addr as usize - 0x4000)
        };
        self.rom.get(offset).copied().unwrap_or(0xFF)
    }

    pub fn write_rom(&mut self, addr: u16, val: u8) {
        match addr {
            0x0000..=0x1FFF => {
                self.ram_enabled = (val & 0x0F) == 0x0A;
            }
            0x2000..=0x2FFF => {
                // Lower 8 bits of ROM bank
                self.rom_bank = (self.rom_bank & 0x100) | val as u16;
            }
            0x3000..=0x3FFF => {
                // Bit 8 of ROM bank
                self.rom_bank = (self.rom_bank & 0x0FF) | ((val as u16 & 0x01) << 8);
            }
            0x4000..=0x5FFF => {
                self.ram_bank = val & 0x0F;
            }
            _ => {}
        }
    }

    pub fn read_ram(&self, addr: u16) -> u8 {
        if !self.ram_enabled || self.ram.is_empty() {
            return 0xFF;
        }
        let offset = self.ram_bank as usize * 0x2000 + (addr as usize & 0x1FFF);
        self.ram.get(offset).copied().unwrap_or(0xFF)
    }

    pub fn write_ram(&mut self, addr: u16, val: u8) {
        if !self.ram_enabled || self.ram.is_empty() {
            return;
        }
        let offset = self.ram_bank as usize * 0x2000 + (addr as usize & 0x1FFF);
        if let Some(b) = self.ram.get_mut(offset) {
            *b = val;
        }
    }
}
