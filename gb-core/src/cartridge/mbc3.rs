/// MBC3 cartridge controller (with optional RTC stub).
///
/// Supports up to 2 MiB ROM (128 banks × 16 KiB) and up to 32 KiB RAM
/// (4 banks × 8 KiB) plus an optional Real-Time Clock.
pub struct Mbc3 {
    rom: Vec<u8>,
    ram: Vec<u8>,
    rom_bank: u8,       // 7-bit bank number (1-127)
    ram_bank: u8,       // 0-3 = RAM bank, 0x08-0x0C = RTC register select
    ram_rtc_enabled: bool,
    rtc: Rtc,
    num_rom_banks: usize,
    #[allow(dead_code)]
    num_ram_banks: usize,
}

/// Minimal RTC register set. Not latched or real-time ticking — just holds
/// whatever was written (sufficient for many games, insufficient for saves).
#[derive(Default)]
struct Rtc {
    s: u8,   // 0x08 seconds
    m: u8,   // 0x09 minutes
    h: u8,   // 0x0A hours
    dl: u8,  // 0x0B days (lower)
    dh: u8,  // 0x0C days (upper) + halt + day carry
    latched_s: u8,
    latched_m: u8,
    latched_h: u8,
    latched_dl: u8,
    latched_dh: u8,
    latch_state: u8, // 0 = waiting for 0x00, 1 = waiting for 0x01
}

impl Mbc3 {
    pub fn new(rom: Vec<u8>, num_ram_banks: usize) -> Self {
        let num_rom_banks = (rom.len() / 0x4000).max(2);
        let ram_size = num_ram_banks * 0x2000;
        Self {
            rom,
            ram: vec![0xFF; ram_size],
            rom_bank: 1,
            ram_bank: 0,
            ram_rtc_enabled: false,
            rtc: Rtc::default(),
            num_rom_banks,
            num_ram_banks,
        }
    }

    pub fn read_rom(&self, addr: u16) -> u8 {
        let offset = if addr < 0x4000 {
            addr as usize
        } else {
            let bank = (self.rom_bank as usize).max(1) % self.num_rom_banks;
            bank * 0x4000 + (addr as usize - 0x4000)
        };
        self.rom.get(offset).copied().unwrap_or(0xFF)
    }

    pub fn write_rom(&mut self, addr: u16, val: u8) {
        match addr {
            0x0000..=0x1FFF => {
                self.ram_rtc_enabled = (val & 0x0F) == 0x0A;
            }
            0x2000..=0x3FFF => {
                self.rom_bank = (val & 0x7F).max(1);
            }
            0x4000..=0x5FFF => {
                self.ram_bank = val;
            }
            0x6000..=0x7FFF => {
                // Latch RTC
                if self.rtc.latch_state == 0 && val == 0x00 {
                    self.rtc.latch_state = 1;
                } else if self.rtc.latch_state == 1 && val == 0x01 {
                    self.rtc.latched_s = self.rtc.s;
                    self.rtc.latched_m = self.rtc.m;
                    self.rtc.latched_h = self.rtc.h;
                    self.rtc.latched_dl = self.rtc.dl;
                    self.rtc.latched_dh = self.rtc.dh;
                    self.rtc.latch_state = 0;
                } else {
                    self.rtc.latch_state = 0;
                }
            }
            _ => {}
        }
    }

    pub fn read_ram(&self, addr: u16) -> u8 {
        if !self.ram_rtc_enabled {
            return 0xFF;
        }
        match self.ram_bank {
            0x00..=0x03 => {
                let offset = self.ram_bank as usize * 0x2000 + (addr as usize & 0x1FFF);
                self.ram.get(offset).copied().unwrap_or(0xFF)
            }
            0x08 => self.rtc.latched_s,
            0x09 => self.rtc.latched_m,
            0x0A => self.rtc.latched_h,
            0x0B => self.rtc.latched_dl,
            0x0C => self.rtc.latched_dh,
            _ => 0xFF,
        }
    }

    pub fn write_ram(&mut self, addr: u16, val: u8) {
        if !self.ram_rtc_enabled {
            return;
        }
        match self.ram_bank {
            0x00..=0x03 => {
                let offset = self.ram_bank as usize * 0x2000 + (addr as usize & 0x1FFF);
                if let Some(b) = self.ram.get_mut(offset) {
                    *b = val;
                }
            }
            0x08 => self.rtc.s = val & 0x3F,
            0x09 => self.rtc.m = val & 0x3F,
            0x0A => self.rtc.h = val & 0x1F,
            0x0B => self.rtc.dl = val,
            0x0C => self.rtc.dh = val & 0xC1,
            _ => {}
        }
    }
}
