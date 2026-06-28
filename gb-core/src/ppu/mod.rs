pub mod oam;

/// PPU mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PpuMode {
    HBlank = 0,
    VBlank = 1,
    OamScan = 2,
    Drawing = 3,
}

/// LCD palette colour IDs → RGBA.
const DMG_PALETTE: [[u8; 4]; 4] = [
    [0xFF, 0xFF, 0xFF, 0xFF], // 0 — white
    [0xAA, 0xAA, 0xAA, 0xFF], // 1 — light grey
    [0x55, 0x55, 0x55, 0xFF], // 2 — dark grey
    [0x00, 0x00, 0x00, 0xFF], // 3 — black
];

/// Game Boy PPU — scanline renderer.
///
/// The framebuffer is 160×144 RGBA. `frame_ready` is set true on VBlank entry;
/// the app must clear it after copying the buffer.
pub struct Ppu {
    pub vram: [u8; 0x2000],
    pub oam:  [u8; 160],

    // LCD control registers
    pub lcdc: u8, // 0xFF40
    pub stat: u8, // 0xFF41
    pub scy:  u8, // 0xFF42
    pub scx:  u8, // 0xFF43
    pub ly:   u8, // 0xFF44
    pub lyc:  u8, // 0xFF45
    pub bgp:  u8, // 0xFF47
    pub obp0: u8, // 0xFF48
    pub obp1: u8, // 0xFF49
    pub wy:   u8, // 0xFF4A
    pub wx:   u8, // 0xFF4B

    // OAM DMA
    pub dma:        u8,
    pub dma_active: bool,
    pub dma_bytes:  u8, // bytes transferred so far (0–159)
    dma_source:     u16,

    // Internal
    mode: PpuMode,
    dots: u32,       // T-cycles into current scanline
    window_line: u8, // internal window line counter

    pub framebuffer: Box<[u8; 160 * 144 * 4]>,
    pub frame_ready: bool,
}

// Dot (T-cycle) budgets per mode per scanline
const DOTS_OAM:    u32 = 80;
const DOTS_DRAW:   u32 = 172;
const DOTS_HBLANK: u32 = 204;
const DOTS_LINE:   u32 = DOTS_OAM + DOTS_DRAW + DOTS_HBLANK; // 456
const LINES_TOTAL: u8  = 154;
const LINES_VBLANK_START: u8 = 144;

impl Ppu {
    pub fn new() -> Self {
        Self {
            vram: [0; 0x2000],
            oam:  [0; 160],
            lcdc: 0x91,
            stat: 0x00,
            scy: 0, scx: 0,
            ly: 0, lyc: 0,
            bgp: 0xFC, obp0: 0xFF, obp1: 0xFF,
            wy: 0, wx: 0,
            dma: 0xFF,
            dma_active: false,
            dma_bytes: 0,
            dma_source: 0,
            mode: PpuMode::OamScan,
            dots: 0,
            window_line: 0,
            framebuffer: Box::new([0xFF; 160 * 144 * 4]),
            frame_ready: false,
        }
    }

    pub fn tick(&mut self, t_cycles: u32, if_reg: &mut u8) {
        if self.lcdc & 0x80 == 0 {
            // LCD off: reset to mode 0, LY=0
            self.mode = PpuMode::HBlank;
            self.ly = 0;
            self.dots = 0;
            self.stat = (self.stat & !0x03) | PpuMode::HBlank as u8;
            return;
        }

        self.dots += t_cycles;

        // Advance through OAM DMA if active
        if self.dma_active {
            self.tick_dma(t_cycles);
        }

        match self.mode {
            PpuMode::OamScan => {
                if self.dots >= DOTS_OAM {
                    self.dots -= DOTS_OAM;
                    self.set_mode(PpuMode::Drawing, if_reg);
                }
            }
            PpuMode::Drawing => {
                if self.dots >= DOTS_DRAW {
                    self.dots -= DOTS_DRAW;
                    self.render_scanline();
                    self.set_mode(PpuMode::HBlank, if_reg);
                }
            }
            PpuMode::HBlank => {
                if self.dots >= DOTS_HBLANK {
                    self.dots -= DOTS_HBLANK;
                    self.ly += 1;
                    self.check_lyc(if_reg);

                    if self.ly >= LINES_VBLANK_START {
                        self.set_mode(PpuMode::VBlank, if_reg);
                        *if_reg |= crate::interrupts::VBLANK;
                        self.frame_ready = true;
                        self.window_line = 0;
                    } else {
                        self.set_mode(PpuMode::OamScan, if_reg);
                    }
                }
            }
            PpuMode::VBlank => {
                if self.dots >= DOTS_LINE {
                    self.dots -= DOTS_LINE;
                    self.ly += 1;
                    if self.ly >= LINES_TOTAL {
                        self.ly = 0;
                        self.set_mode(PpuMode::OamScan, if_reg);
                    }
                    self.check_lyc(if_reg);
                }
            }
        }
    }

    fn set_mode(&mut self, mode: PpuMode, if_reg: &mut u8) {
        self.mode = mode;
        self.stat = (self.stat & !0x03) | mode as u8;

        // Generate STAT interrupt for mode transitions
        let stat_irq = match mode {
            PpuMode::HBlank  => self.stat & 0x08 != 0,
            PpuMode::VBlank  => self.stat & 0x10 != 0,
            PpuMode::OamScan => self.stat & 0x20 != 0,
            PpuMode::Drawing => false,
        };
        if stat_irq {
            *if_reg |= crate::interrupts::LCD_STAT;
        }
    }

    fn check_lyc(&mut self, if_reg: &mut u8) {
        let coincident = self.ly == self.lyc;
        if coincident {
            self.stat |= 0x04;
            if self.stat & 0x40 != 0 {
                *if_reg |= crate::interrupts::LCD_STAT;
            }
        } else {
            self.stat &= !0x04;
        }
    }

    // ── OAM DMA ──────────────────────────────────────────────────────────

    pub fn start_dma(&mut self, val: u8) {
        self.dma = val;
        self.dma_source = (val as u16) << 8;
        self.dma_active = true;
        self.dma_bytes = 0;
    }

    fn tick_dma(&mut self, t_cycles: u32) {
        // DMA transfers one byte per T-cycle (simplified: copy in bulk)
        let bytes_to_transfer = (t_cycles as u8).min(160 - self.dma_bytes);
        for i in 0..bytes_to_transfer {
            let src_addr = self.dma_source + self.dma_bytes as u16 + i as u16;
            // Note: we can't access the bus here. DMA is handled in bus.tick().
            // This flag signals bus.tick() that DMA is in progress.
            let _ = src_addr;
        }
        self.dma_bytes += bytes_to_transfer;
        if self.dma_bytes >= 160 {
            self.dma_active = false;
        }
    }

    // ── Scanline rendering ────────────────────────────────────────────────

    fn render_scanline(&mut self) {
        let ly = self.ly;
        if ly >= 144 {
            return;
        }
        let mut line_buf = [0u8; 160]; // colour IDs (0–3) before palette

        if self.lcdc & 0x01 != 0 {
            self.render_bg(&mut line_buf, ly);
        }
        if self.lcdc & 0x20 != 0 {
            self.render_window(&mut line_buf, ly);
        }

        // Blit background + window to framebuffer with BGP palette
        for x in 0..160usize {
            let color_id = self.apply_palette(self.bgp, line_buf[x]);
            let rgba = DMG_PALETTE[color_id as usize];
            let base = (ly as usize * 160 + x) * 4;
            self.framebuffer[base..base + 4].copy_from_slice(&rgba);
        }

        if self.lcdc & 0x02 != 0 {
            self.render_sprites(&line_buf, ly);
        }
    }

    fn render_bg(&self, line_buf: &mut [u8; 160], ly: u8) {
        let tile_data_base: u16 = if self.lcdc & 0x10 != 0 { 0x8000 } else { 0x9000 };
        let bg_map_base: u16    = if self.lcdc & 0x08 != 0 { 0x9C00 } else { 0x9800 };

        let y = self.scy.wrapping_add(ly);
        let tile_row = (y / 8) as u16;

        for px in 0u8..160 {
            let x = self.scx.wrapping_add(px);
            let tile_col = (x / 8) as u16;

            let map_addr = bg_map_base + tile_row * 32 + tile_col;
            let tile_num = self.vram[(map_addr - 0x8000) as usize];

            let tile_addr = if self.lcdc & 0x10 != 0 {
                tile_data_base + tile_num as u16 * 16
            } else {
                // Signed tile indexing from 0x9000
                let signed = tile_num as i8 as i16;
                (0x9000i32 + signed as i32 * 16) as u16
            };

            let pixel_row = (y % 8) as u16;
            let lo = self.vram[(tile_addr - 0x8000 + pixel_row * 2) as usize];
            let hi = self.vram[(tile_addr - 0x8000 + pixel_row * 2 + 1) as usize];
            let bit = 7 - (x % 8);
            let color_id = (((hi >> bit) & 1) << 1) | ((lo >> bit) & 1);
            line_buf[px as usize] = color_id;
        }
    }

    fn render_window(&mut self, line_buf: &mut [u8; 160], ly: u8) {
        if ly < self.wy {
            return;
        }
        let wx = self.wx.wrapping_sub(7);
        let tile_data_base: u16 = if self.lcdc & 0x10 != 0 { 0x8000 } else { 0x9000 };
        let win_map_base: u16   = if self.lcdc & 0x40 != 0 { 0x9C00 } else { 0x9800 };

        let y = self.window_line;
        let tile_row = (y / 8) as u16;

        let mut drew_any = false;
        for px in 0u8..160 {
            if px < wx {
                continue;
            }
            drew_any = true;
            let win_x = px - wx;
            let tile_col = (win_x / 8) as u16;

            let map_addr = win_map_base + tile_row * 32 + tile_col;
            let tile_num = self.vram[(map_addr - 0x8000) as usize];

            let tile_addr = if self.lcdc & 0x10 != 0 {
                tile_data_base + tile_num as u16 * 16
            } else {
                let signed = tile_num as i8 as i16;
                (0x9000i32 + signed as i32 * 16) as u16
            };

            let pixel_row = (y % 8) as u16;
            let lo = self.vram[(tile_addr - 0x8000 + pixel_row * 2) as usize];
            let hi = self.vram[(tile_addr - 0x8000 + pixel_row * 2 + 1) as usize];
            let bit = 7 - (win_x % 8);
            let color_id = (((hi >> bit) & 1) << 1) | ((lo >> bit) & 1);
            line_buf[px as usize] = color_id;
        }
        if drew_any {
            self.window_line = self.window_line.wrapping_add(1);
        }
    }

    fn render_sprites(&mut self, bg_line: &[u8; 160], ly: u8) {
        let tall = self.lcdc & 0x04 != 0;
        let height: i32 = if tall { 16 } else { 8 };
        let visible = oam::scan(&self.oam, ly, tall);

        // Sprites are rendered in reverse priority order (lower X wins on DMG)
        for &idx in visible.iter().rev() {
            let base = idx * 4;
            let sprite_y  = self.oam[base] as i32 - 16;
            let sprite_x  = self.oam[base + 1] as i32 - 8;
            let mut tile  = self.oam[base + 2];
            let flags     = self.oam[base + 3];

            let palette = if flags & 0x10 != 0 { self.obp1 } else { self.obp0 };
            let y_flip = flags & 0x40 != 0;
            let x_flip = flags & 0x20 != 0;
            let behind = flags & 0x80 != 0;

            if tall { tile &= 0xFE; } // 8×16: force even tile

            let row = if y_flip {
                height - 1 - (ly as i32 - sprite_y)
            } else {
                ly as i32 - sprite_y
            };

            let tile_addr = 0x8000u16 + tile as u16 * 16 + row as u16 * 2;
            let lo = self.vram[(tile_addr - 0x8000) as usize];
            let hi = self.vram[(tile_addr - 0x8000 + 1) as usize];

            for bit_n in 0..8i32 {
                let screen_x = sprite_x + bit_n;
                if screen_x < 0 || screen_x >= 160 {
                    continue;
                }
                let bit = if x_flip { bit_n } else { 7 - bit_n } as u8;
                let color_id = (((hi >> bit) & 1) << 1) | ((lo >> bit) & 1);
                if color_id == 0 {
                    continue; // transparent
                }
                let bg_color = bg_line[screen_x as usize];
                if behind && bg_color != 0 {
                    continue; // sprite behind non-white BG
                }
                let final_color = self.apply_palette(palette, color_id);
                let rgba = DMG_PALETTE[final_color as usize];
                let fb_base = (ly as usize * 160 + screen_x as usize) * 4;
                self.framebuffer[fb_base..fb_base + 4].copy_from_slice(&rgba);
            }
        }
    }

    fn apply_palette(&self, palette: u8, color_id: u8) -> u8 {
        (palette >> (color_id * 2)) & 0x03
    }

    pub fn mode(&self) -> PpuMode {
        self.mode
    }
}

impl Default for Ppu {
    fn default() -> Self {
        Self::new()
    }
}
