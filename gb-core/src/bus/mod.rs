pub mod io_registers;

use crate::apu::Apu;
use crate::cartridge::Cartridge;
use crate::cpu::MemoryBus;
use crate::joypad::Joypad;
use crate::ppu::Ppu;
use crate::serial::Serial;
use crate::timer::Timer;

/// The memory bus — owns every hardware component except the CPU.
///
/// All reads and writes from the CPU are routed through here. The CPU sees a
/// flat 16-bit address space; the bus multiplexes it to the appropriate
/// component.
pub struct Bus {
    wram: [u8; 0x2000],  // 0xC000–0xDFFF  (echo 0xE000–0xFDFF)
    hram: [u8; 0x7F],    // 0xFF80–0xFFFE
    pub ie_reg: u8,      // 0xFFFF — Interrupt Enable
    pub if_reg: u8,      // 0xFF0F — Interrupt Flag

    pub cartridge: Option<Cartridge>,
    pub ppu: Ppu,
    pub apu: Apu,
    pub timer: Timer,
    pub joypad: Joypad,
    pub serial: Serial,
}

impl Bus {
    pub fn new() -> Self {
        Self {
            wram: [0; 0x2000],
            hram: [0; 0x7F],
            ie_reg: 0x00,
            if_reg: 0xE1, // post-boot state
            cartridge: None,
            ppu: Ppu::new(),
            apu: Apu::new(44_100.0),
            timer: Timer::new(),
            joypad: Joypad::new(),
            serial: Serial::new(),
        }
    }

    pub fn load_cartridge(&mut self, cart: Cartridge) {
        self.cartridge = Some(cart);
    }

    /// Advance all components by `t_cycles` T-cycles.
    pub fn tick(&mut self, t_cycles: u32) {
        self.timer.tick(t_cycles, &mut self.if_reg);
        self.ppu.tick(t_cycles, &mut self.if_reg);
        self.apu.tick(t_cycles);
        // OAM DMA (if active, perform byte transfers from the bus)
        self.tick_oam_dma(t_cycles);
    }

    /// Service OAM DMA: copies bytes from the source region to OAM.
    fn tick_oam_dma(&mut self, t_cycles: u32) {
        if !self.ppu.dma_active {
            return;
        }
        let src_base = (self.ppu.dma as u16) << 8;
        let already = self.ppu.dma_bytes; // bytes already transferred BEFORE this tick
        let to_copy = t_cycles.min(160 - already as u32) as u8;
        for i in 0..to_copy {
            let src = src_base + already as u16 + i as u16;
            let val = self.read_dma_src(src);
            self.ppu.oam[already as usize + i as usize] = val;
        }
        self.ppu.dma_bytes += to_copy;
        if self.ppu.dma_bytes >= 160 {
            self.ppu.dma_active = false;
        }
    }

    /// Read during OAM DMA — the CPU is mostly blocked, but we still allow
    /// HRAM reads. This helper is used only by tick_oam_dma itself.
    fn read_dma_src(&self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x7FFF => self.cartridge.as_ref().map_or(0xFF, |c| c.read_rom(addr)),
            0x8000..=0x9FFF => self.ppu.vram[(addr - 0x8000) as usize],
            0xA000..=0xBFFF => self.cartridge.as_ref().map_or(0xFF, |c| c.read_ram(addr)),
            0xC000..=0xDFFF => self.wram[(addr - 0xC000) as usize],
            _ => 0xFF,
        }
    }
}

impl Default for Bus {
    fn default() -> Self {
        Self::new()
    }
}

// ── MemoryBus implementation ──────────────────────────────────────────────────

impl MemoryBus for Bus {
    fn read(&self, addr: u16) -> u8 {
        match addr {
            // ROM
            0x0000..=0x7FFF => {
                self.cartridge.as_ref().map_or(0xFF, |c| c.read_rom(addr))
            }
            // VRAM — during Mode 3 returns 0xFF (simplified: always readable)
            0x8000..=0x9FFF => self.ppu.vram[(addr - 0x8000) as usize],
            // External RAM
            0xA000..=0xBFFF => {
                self.cartridge.as_ref().map_or(0xFF, |c| c.read_ram(addr))
            }
            // WRAM
            0xC000..=0xDFFF => self.wram[(addr - 0xC000) as usize],
            // Echo RAM
            0xE000..=0xFDFF => self.wram[(addr - 0xE000) as usize],
            // OAM
            0xFE00..=0xFE9F => self.ppu.oam[(addr - 0xFE00) as usize],
            // Unusable
            0xFEA0..=0xFEFF => 0xFF,
            // I/O Registers
            0xFF00..=0xFF7F => self.read_io(addr),
            // HRAM
            0xFF80..=0xFFFE => self.hram[(addr - 0xFF80) as usize],
            // IE
            0xFFFF => self.ie_reg,
        }
    }

    fn write(&mut self, addr: u16, val: u8) {
        match addr {
            0x0000..=0x7FFF => {
                if let Some(c) = &mut self.cartridge {
                    c.write_rom(addr, val);
                }
            }
            0x8000..=0x9FFF => {
                self.ppu.vram[(addr - 0x8000) as usize] = val;
            }
            0xA000..=0xBFFF => {
                if let Some(c) = &mut self.cartridge {
                    c.write_ram(addr, val);
                }
            }
            0xC000..=0xDFFF => {
                self.wram[(addr - 0xC000) as usize] = val;
            }
            0xE000..=0xFDFF => {
                self.wram[(addr - 0xE000) as usize] = val;
            }
            0xFE00..=0xFE9F => {
                self.ppu.oam[(addr - 0xFE00) as usize] = val;
            }
            0xFEA0..=0xFEFF => {} // unusable
            0xFF00..=0xFF7F => self.write_io(addr, val),
            0xFF80..=0xFFFE => {
                self.hram[(addr - 0xFF80) as usize] = val;
            }
            0xFFFF => {
                self.ie_reg = val;
            }
        }
    }
}

// ── I/O register dispatch ─────────────────────────────────────────────────────

impl Bus {
    fn read_io(&self, addr: u16) -> u8 {
        use io_registers as R;
        match addr {
            R::P1   => self.joypad.read(),
            R::SB   => self.serial.sb,
            R::SC   => self.serial.sc | 0x7E, // unused bits read as 1
            R::DIV  => (self.timer.div >> 8) as u8,
            R::TIMA => self.timer.tima,
            R::TMA  => self.timer.tma,
            R::TAC  => self.timer.tac | 0xF8, // upper 5 bits unused
            R::IF   => self.if_reg | 0xE0,    // upper 3 bits always 1

            // PPU registers
            R::LCDC => self.ppu.lcdc,
            R::STAT => self.ppu.stat | 0x80, // bit 7 always 1
            R::SCY  => self.ppu.scy,
            R::SCX  => self.ppu.scx,
            R::LY   => self.ppu.ly,
            R::LYC  => self.ppu.lyc,
            R::DMA  => self.ppu.dma,
            R::BGP  => self.ppu.bgp,
            R::OBP0 => self.ppu.obp0,
            R::OBP1 => self.ppu.obp1,
            R::WY   => self.ppu.wy,
            R::WX   => self.ppu.wx,

            // APU
            0xFF10..=0xFF3F => self.apu.read(addr),

            _ => 0xFF,
        }
    }

    fn write_io(&mut self, addr: u16, val: u8) {
        use io_registers as R;
        match addr {
            R::P1   => self.joypad.write(val),
            R::SB   => self.serial.sb = val,
            R::SC   => self.serial.write_sc(val, &mut self.if_reg),
            R::DIV  => self.timer.write_div(&mut self.if_reg),
            R::TIMA => self.timer.tima = val,
            R::TMA  => self.timer.tma = val,
            R::TAC  => self.timer.write_tac(val, &mut self.if_reg),
            R::IF   => self.if_reg = val | 0xE0,

            // PPU registers
            R::LCDC => self.ppu.lcdc = val,
            R::STAT => {
                // Bits 0-2 are read-only
                self.ppu.stat = (self.ppu.stat & 0x07) | (val & 0xF8);
            }
            R::SCY  => self.ppu.scy = val,
            R::SCX  => self.ppu.scx = val,
            R::LY   => {} // read-only
            R::LYC  => self.ppu.lyc = val,
            R::DMA  => self.ppu.start_dma(val),
            R::BGP  => self.ppu.bgp = val,
            R::OBP0 => self.ppu.obp0 = val,
            R::OBP1 => self.ppu.obp1 = val,
            R::WY   => self.ppu.wy = val,
            R::WX   => self.ppu.wx = val,

            // APU
            0xFF10..=0xFF3F => self.apu.write(addr, val),

            _ => {}
        }
    }
}
