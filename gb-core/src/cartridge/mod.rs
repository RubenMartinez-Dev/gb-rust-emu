mod mbc1;
mod mbc3;
mod mbc5;
mod rom_only;

pub use mbc1::Mbc1;
pub use mbc3::Mbc3;
pub use mbc5::Mbc5;
pub use rom_only::RomOnly;

/// Parsed cartridge header fields we care about.
#[derive(Debug)]
pub struct CartridgeHeader {
    pub title: String,
    pub cartridge_type: u8,
    pub rom_size: u8,
    pub ram_size: u8,
}

impl CartridgeHeader {
    pub fn from_bytes(rom: &[u8]) -> Option<Self> {
        if rom.len() < 0x150 {
            return None;
        }
        let title_bytes = &rom[0x0134..=0x0143];
        let title = title_bytes
            .iter()
            .take_while(|&&b| b != 0)
            .map(|&b| b as char)
            .collect();
        Some(Self {
            title,
            cartridge_type: rom[0x0147],
            rom_size: rom[0x0148],
            ram_size: rom[0x0149],
        })
    }
}

fn ram_banks_from_header(ram_size_byte: u8) -> usize {
    match ram_size_byte {
        0x00 => 0,
        0x01 => 0, // Listed as unused but 2 KiB (treat as 0)
        0x02 => 1, // 8 KiB
        0x03 => 4, // 32 KiB
        0x04 => 16, // 128 KiB
        0x05 => 8,  // 64 KiB
        _ => 0,
    }
}

/// Cartridge enum — dispatch via match, zero vtable.
pub enum Cartridge {
    RomOnly(RomOnly),
    Mbc1(Mbc1),
    Mbc3(Mbc3),
    Mbc5(Mbc5),
}

impl Cartridge {
    /// Construct a `Cartridge` from raw ROM bytes.
    pub fn from_bytes(rom: Vec<u8>) -> Result<Self, String> {
        let header = CartridgeHeader::from_bytes(&rom)
            .ok_or_else(|| "ROM too short to contain header".to_string())?;

        log::info!(
            "Loading ROM: {:?} type=0x{:02X} rom={} ram={}",
            header.title,
            header.cartridge_type,
            header.rom_size,
            header.ram_size
        );

        let ram_banks = ram_banks_from_header(header.ram_size);

        let cart = match header.cartridge_type {
            0x00 => Cartridge::RomOnly(RomOnly::new(rom)),
            0x01 | 0x02 | 0x03 => Cartridge::Mbc1(Mbc1::new(rom, ram_banks)),
            0x0F | 0x10 | 0x11 | 0x12 | 0x13 => {
                Cartridge::Mbc3(Mbc3::new(rom, ram_banks))
            }
            0x19 | 0x1A | 0x1B | 0x1C | 0x1D | 0x1E => {
                Cartridge::Mbc5(Mbc5::new(rom, ram_banks))
            }
            t => return Err(format!("Unsupported cartridge type: 0x{:02X}", t)),
        };
        Ok(cart)
    }

    pub fn read_rom(&self, addr: u16) -> u8 {
        match self {
            Cartridge::RomOnly(c) => c.read_rom(addr),
            Cartridge::Mbc1(c) => c.read_rom(addr),
            Cartridge::Mbc3(c) => c.read_rom(addr),
            Cartridge::Mbc5(c) => c.read_rom(addr),
        }
    }

    pub fn write_rom(&mut self, addr: u16, val: u8) {
        match self {
            Cartridge::RomOnly(c) => c.write_rom(addr, val),
            Cartridge::Mbc1(c) => c.write_rom(addr, val),
            Cartridge::Mbc3(c) => c.write_rom(addr, val),
            Cartridge::Mbc5(c) => c.write_rom(addr, val),
        }
    }

    pub fn read_ram(&self, addr: u16) -> u8 {
        match self {
            Cartridge::RomOnly(c) => c.read_ram(addr),
            Cartridge::Mbc1(c) => c.read_ram(addr),
            Cartridge::Mbc3(c) => c.read_ram(addr),
            Cartridge::Mbc5(c) => c.read_ram(addr),
        }
    }

    pub fn write_ram(&mut self, addr: u16, val: u8) {
        match self {
            Cartridge::RomOnly(c) => c.write_ram(addr, val),
            Cartridge::Mbc1(c) => c.write_ram(addr, val),
            Cartridge::Mbc3(c) => c.write_ram(addr, val),
            Cartridge::Mbc5(c) => c.write_ram(addr, val),
        }
    }
}
