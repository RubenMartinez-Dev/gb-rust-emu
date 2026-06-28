use crate::bus::Bus;
use crate::cartridge::Cartridge;
use crate::cpu::Cpu;

/// The top-level Game Boy machine.
///
/// Ownership: `GameBoy` owns `Cpu` and `Bus`. `Bus` owns every other component.
/// `tick()` drives `cpu.step(&mut self.bus)` — the borrow checker accepts this
/// because `cpu` and `bus` are distinct fields.
pub struct GameBoy {
    pub cpu: Cpu,
    pub bus: Bus,
}

impl GameBoy {
    pub fn new() -> Self {
        Self {
            cpu: Cpu::new(),
            bus: Bus::new(),
        }
    }

    /// Load a ROM from raw bytes and insert a cartridge.
    pub fn load_rom(&mut self, rom: Vec<u8>) -> Result<(), String> {
        let cart = Cartridge::from_bytes(rom)?;
        self.bus.load_cartridge(cart);
        Ok(())
    }

    /// Execute one CPU instruction and tick all subsystems by the same number
    /// of T-cycles. Returns `true` when a new frame is ready to display.
    pub fn tick(&mut self) -> bool {
        let m_cycles = self.cpu.step(&mut self.bus);
        let t_cycles = m_cycles * 4;
        self.bus.tick(t_cycles);

        let frame_ready = self.bus.ppu.frame_ready;
        if frame_ready {
            self.bus.ppu.frame_ready = false;
        }
        frame_ready
    }

    /// Run until a full frame has been rendered (70,224 T-cycles ≈ 154 lines).
    /// Returns once `frame_ready` is asserted.
    pub fn run_frame(&mut self) {
        loop {
            if self.tick() {
                break;
            }
        }
    }

    /// Run for at most `max_t_cycles` T-cycles (useful for integration tests).
    pub fn run_cycles(&mut self, max_t_cycles: u64) {
        let mut elapsed = 0u64;
        while elapsed < max_t_cycles {
            let m = self.cpu.step(&mut self.bus);
            let t = m as u64 * 4;
            self.bus.tick(m * 4);
            elapsed += t;
        }
    }

    /// Access the current framebuffer (160 × 144 × 4 bytes, RGBA).
    pub fn framebuffer(&self) -> &[u8] {
        self.bus.ppu.framebuffer.as_ref()
    }

    /// Access bytes written to the serial port (Blargg test output).
    pub fn serial_output(&self) -> std::borrow::Cow<'_, str> {
        self.bus.serial.output_str()
    }
}

impl Default for GameBoy {
    fn default() -> Self {
        Self::new()
    }
}
