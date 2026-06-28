/// MBC1 cartridge controller.
///
/// Supports up to 2 MiB ROM (128 banks × 16 KiB) and up to 32 KiB RAM
/// (4 banks × 8 KiB). Has two banking modes:
/// - Mode 0 (ROM banking): upper 2-bit register selects ROM bank >31
/// - Mode 1 (RAM banking): upper 2-bit register selects RAM bank
pub struct Mbc1 {
    rom: Vec<u8>,
    ram: Vec<u8>,
    rom_bank: u8,   // 5-bit primary bank register (1-31)
    upper_bank: u8, // 2-bit secondary register
    ram_enabled: bool,
    banking_mode: bool, // false=mode0 (ROM), true=mode1 (RAM)
    num_rom_banks: usize,
    #[allow(dead_code)]
    num_ram_banks: usize,
}

impl Mbc1 {
    pub fn new(rom: Vec<u8>, num_ram_banks: usize) -> Self {
        let num_rom_banks = (rom.len() / 0x4000).max(2);
        let ram_size = num_ram_banks * 0x2000;
        Self {
            rom,
            ram: vec![0xFF; ram_size],
            rom_bank: 1,
            upper_bank: 0,
            ram_enabled: false,
            banking_mode: false,
            num_rom_banks,
            num_ram_banks,
        }
    }

    fn rom_bank_0_offset(&self) -> usize {
        if self.banking_mode {
            ((self.upper_bank as usize) << 5) % self.num_rom_banks * 0x4000
        } else {
            0
        }
    }

    fn rom_bank_n_offset(&self) -> usize {
        let bank = (((self.upper_bank as usize) << 5) | self.rom_bank as usize)
            % self.num_rom_banks;
        bank * 0x4000
    }

    fn ram_bank(&self) -> usize {
        if self.banking_mode { self.upper_bank as usize } else { 0 }
    }

    pub fn read_rom(&self, addr: u16) -> u8 {
        let offset = if addr < 0x4000 {
            self.rom_bank_0_offset() + addr as usize
        } else {
            self.rom_bank_n_offset() + (addr as usize - 0x4000)
        };
        self.rom.get(offset).copied().unwrap_or(0xFF)
    }

    pub fn write_rom(&mut self, addr: u16, val: u8) {
        match addr {
            0x0000..=0x1FFF => {
                self.ram_enabled = (val & 0x0F) == 0x0A;
            }
            0x2000..=0x3FFF => {
                // 5-bit register; values 0 are treated as 1
                self.rom_bank = (val & 0x1F).max(1);
            }
            0x4000..=0x5FFF => {
                self.upper_bank = val & 0x03;
            }
            0x6000..=0x7FFF => {
                self.banking_mode = val & 0x01 != 0;
            }
            _ => {}
        }
    }

    pub fn read_ram(&self, addr: u16) -> u8 {
        if !self.ram_enabled || self.ram.is_empty() {
            return 0xFF;
        }
        let offset = self.ram_bank() * 0x2000 + (addr as usize & 0x1FFF);
        self.ram.get(offset).copied().unwrap_or(0xFF)
    }

    pub fn write_ram(&mut self, addr: u16, val: u8) {
        if !self.ram_enabled || self.ram.is_empty() {
            return;
        }
        let offset = self.ram_bank() * 0x2000 + (addr as usize & 0x1FFF);
        if let Some(b) = self.ram.get_mut(offset) {
            *b = val;
        }
    }
}
