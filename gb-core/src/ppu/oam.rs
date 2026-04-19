/// A single OAM (Object Attribute Memory) entry — 4 bytes per sprite.
#[derive(Clone, Copy, Default, Debug)]
pub struct OamEntry {
    pub y: u8,    // Y position on screen + 16
    pub x: u8,    // X position on screen + 8
    pub tile: u8, // Tile index in VRAM (0x8000 base)
    pub flags: u8,
}

impl OamEntry {
    /// Sprite is visible on the given scanline (LY). Height = 8 or 16 pixels.
    pub fn on_scanline(&self, ly: u8, tall: bool) -> bool {
        let height = if tall { 16u8 } else { 8u8 };
        let y = self.y.wrapping_sub(16);
        ly >= y && ly < y.wrapping_add(height)
    }

    pub fn palette_1(&self) -> bool {
        self.flags & 0x10 != 0
    }

    pub fn x_flip(&self) -> bool {
        self.flags & 0x20 != 0
    }

    pub fn y_flip(&self) -> bool {
        self.flags & 0x40 != 0
    }

    /// OBJ-to-BG priority: if true, sprite is behind BG colours 1-3.
    pub fn behind_bg(&self) -> bool {
        self.flags & 0x80 != 0
    }
}

/// Parse the flat 160-byte OAM array into up to 40 entries.
pub fn parse_oam(oam: &[u8; 160]) -> [OamEntry; 40] {
    let mut entries = [OamEntry::default(); 40];
    for (i, e) in entries.iter_mut().enumerate() {
        let base = i * 4;
        e.y = oam[base];
        e.x = oam[base + 1];
        e.tile = oam[base + 2];
        e.flags = oam[base + 3];
    }
    entries
}

/// OAM scan: collect (up to 10) sprite indices visible on `ly`.
pub fn scan(oam: &[u8; 160], ly: u8, tall: bool) -> Vec<usize> {
    let entries = parse_oam(oam);
    let mut visible = Vec::with_capacity(10);
    for (i, e) in entries.iter().enumerate() {
        if visible.len() >= 10 {
            break;
        }
        if e.x > 0 && e.on_scanline(ly, tall) {
            visible.push(i);
        }
    }
    visible
}
