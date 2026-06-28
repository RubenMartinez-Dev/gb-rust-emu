pub mod cb_prefix;
pub mod instructions;
pub mod registers;

use registers::{Flags, Registers};

/// Narrow bus trait so CPU unit tests can use a flat `[u8; 0x10000]` without
/// pulling in the full `Bus`.
pub trait MemoryBus {
    fn read(&self, addr: u16) -> u8;
    fn write(&mut self, addr: u16, val: u8);
}

/// Sharp LR35902 CPU state.
pub struct Cpu {
    pub regs: Registers,
    /// Interrupt Master Enable flag.
    pub ime: bool,
    /// Pending EI: set by EI, IME becomes true after next instruction.
    pub ime_pending: bool,
    /// CPU is halted waiting for an interrupt.
    pub halted: bool,
    /// HALT bug: when HALT is executed with IME=false and (IE & IF) != 0,
    /// the next fetch reads the same byte twice without advancing PC.
    pub halt_bug: bool,
}

impl Cpu {
    pub fn new() -> Self {
        Self {
            regs: Registers::power_on(),
            ime: false,
            ime_pending: false,
            halted: false,
            halt_bug: false,
        }
    }

    /// Execute one step (fetch + decode + execute, or service an interrupt).
    /// Returns M-cycles consumed. Call `tick(m_cycles * 4)` on the bus afterwards.
    pub fn step(&mut self, bus: &mut impl MemoryBus) -> u32 {
        // Service a pending interrupt (before executing next instruction)
        if self.ime {
            let cycles = self.service_interrupt(bus);
            if cycles > 0 {
                return cycles;
            }
        }

        // If HALT: check for wakeup condition
        if self.halted {
            let ie = bus.read(0xFFFF);
            let ifr = bus.read(0xFF0F);
            if ie & ifr & 0x1F != 0 {
                self.halted = false;
                // If IME was false, we resume without servicing the interrupt.
                // (It will be serviced next step if IME is then true.)
            } else {
                return 1; // Remain halted
            }
        }

        // Fetch opcode — HALT bug causes PC not to advance on this fetch
        let opcode = if self.halt_bug {
            self.halt_bug = false;
            bus.read(self.regs.pc) // read without incrementing
        } else {
            self.fetch_byte(bus)
        };

        // Execute
        let m_cycles = instructions::execute(self, bus, opcode);

        // EI takes effect after the instruction following EI completes
        if self.ime_pending {
            self.ime_pending = false;
            self.ime = true;
        }

        m_cycles
    }

    /// Service the highest-priority pending interrupt. Returns 5 M-cycles if
    /// an interrupt was serviced, 0 otherwise.
    fn service_interrupt(&mut self, bus: &mut impl MemoryBus) -> u32 {
        let ie = bus.read(0xFFFF);
        let ifr = bus.read(0xFF0F);
        let pending = ie & ifr & 0x1F;
        if pending == 0 {
            return 0;
        }

        self.ime = false;
        self.halted = false;

        let bit = pending.trailing_zeros() as u8;
        // Clear the serviced interrupt flag
        bus.write(0xFF0F, ifr & !(1 << bit));
        // Push current PC and jump to vector
        let pc = self.regs.pc;
        self.push(bus, pc);
        self.regs.pc = crate::interrupts::vector(bit);

        5
    }

    // ── Memory helpers ────────────────────────────────────────────────────

    pub fn fetch_byte(&mut self, bus: &impl MemoryBus) -> u8 {
        let byte = bus.read(self.regs.pc);
        self.regs.pc = self.regs.pc.wrapping_add(1);
        byte
    }

    pub fn fetch_word(&mut self, bus: &impl MemoryBus) -> u16 {
        let lo = self.fetch_byte(bus) as u16;
        let hi = self.fetch_byte(bus) as u16;
        (hi << 8) | lo
    }

    pub fn push(&mut self, bus: &mut impl MemoryBus, val: u16) {
        self.regs.sp = self.regs.sp.wrapping_sub(1);
        bus.write(self.regs.sp, (val >> 8) as u8);
        self.regs.sp = self.regs.sp.wrapping_sub(1);
        bus.write(self.regs.sp, val as u8);
    }

    pub fn pop(&mut self, bus: &impl MemoryBus) -> u16 {
        let lo = bus.read(self.regs.sp) as u16;
        self.regs.sp = self.regs.sp.wrapping_add(1);
        let hi = bus.read(self.regs.sp) as u16;
        self.regs.sp = self.regs.sp.wrapping_add(1);
        (hi << 8) | lo
    }

    // ── 8-bit ALU ─────────────────────────────────────────────────────────

    pub fn add8(&mut self, val: u8) {
        let a = self.regs.a;
        let result = a.wrapping_add(val);
        self.regs.f = Flags::empty();
        self.regs.f.set(Flags::Z, result == 0);
        self.regs.f.set(Flags::H, (a & 0xF) + (val & 0xF) > 0xF);
        self.regs.f.set(Flags::C, (a as u16) + (val as u16) > 0xFF);
        self.regs.a = result;
    }

    pub fn adc8(&mut self, val: u8) {
        let a = self.regs.a;
        let c = self.regs.f.contains(Flags::C) as u8;
        let result = a.wrapping_add(val).wrapping_add(c);
        self.regs.f = Flags::empty();
        self.regs.f.set(Flags::Z, result == 0);
        self.regs.f.set(Flags::H, (a & 0xF) + (val & 0xF) + c > 0xF);
        self.regs.f.set(Flags::C, (a as u16) + (val as u16) + (c as u16) > 0xFF);
        self.regs.a = result;
    }

    pub fn sub8(&mut self, val: u8) {
        let a = self.regs.a;
        let result = a.wrapping_sub(val);
        self.regs.f = Flags::N;
        self.regs.f.set(Flags::Z, result == 0);
        self.regs.f.set(Flags::H, (a & 0xF) < (val & 0xF));
        self.regs.f.set(Flags::C, (a as u16) < (val as u16));
        self.regs.a = result;
    }

    pub fn sbc8(&mut self, val: u8) {
        let a = self.regs.a;
        let c = self.regs.f.contains(Flags::C) as u8;
        let result = a.wrapping_sub(val).wrapping_sub(c);
        self.regs.f = Flags::N;
        self.regs.f.set(Flags::Z, result == 0);
        self.regs.f.set(Flags::H, (a & 0xF) < (val & 0xF) + c);
        self.regs.f.set(Flags::C, (a as u16) < (val as u16) + (c as u16));
        self.regs.a = result;
    }

    pub fn and8(&mut self, val: u8) {
        self.regs.a &= val;
        self.regs.f = Flags::H;
        self.regs.f.set(Flags::Z, self.regs.a == 0);
    }

    pub fn xor8(&mut self, val: u8) {
        self.regs.a ^= val;
        self.regs.f = Flags::empty();
        self.regs.f.set(Flags::Z, self.regs.a == 0);
    }

    pub fn or8(&mut self, val: u8) {
        self.regs.a |= val;
        self.regs.f = Flags::empty();
        self.regs.f.set(Flags::Z, self.regs.a == 0);
    }

    pub fn cp8(&mut self, val: u8) {
        let a = self.regs.a;
        self.regs.f = Flags::N;
        self.regs.f.set(Flags::Z, a == val);
        self.regs.f.set(Flags::H, (a & 0xF) < (val & 0xF));
        self.regs.f.set(Flags::C, a < val);
    }

    pub fn inc8(&mut self, val: u8) -> u8 {
        let result = val.wrapping_add(1);
        self.regs.f.remove(Flags::N | Flags::Z | Flags::H);
        self.regs.f.set(Flags::Z, result == 0);
        self.regs.f.set(Flags::H, (val & 0xF) == 0xF);
        result
    }

    pub fn dec8(&mut self, val: u8) -> u8 {
        let result = val.wrapping_sub(1);
        self.regs.f.remove(Flags::Z | Flags::H);
        self.regs.f.insert(Flags::N);
        self.regs.f.set(Flags::Z, result == 0);
        self.regs.f.set(Flags::H, (val & 0xF) == 0x0);
        result
    }

    // ── 16-bit ALU ────────────────────────────────────────────────────────

    pub fn add_hl(&mut self, val: u16) {
        let hl = self.regs.hl();
        let result = hl.wrapping_add(val);
        self.regs.f.remove(Flags::N | Flags::H | Flags::C);
        self.regs.f.set(Flags::H, (hl & 0xFFF) + (val & 0xFFF) > 0xFFF);
        self.regs.f.set(Flags::C, (hl as u32) + (val as u32) > 0xFFFF);
        self.regs.set_hl(result);
    }

    // ── Rotate / shift (non-CB, prefix forms: clears Z) ──────────────────

    pub fn rlca(&mut self) {
        let bit7 = self.regs.a >> 7;
        self.regs.a = (self.regs.a << 1) | bit7;
        self.regs.f = Flags::empty();
        self.regs.f.set(Flags::C, bit7 != 0);
    }

    pub fn rrca(&mut self) {
        let bit0 = self.regs.a & 1;
        self.regs.a = (self.regs.a >> 1) | (bit0 << 7);
        self.regs.f = Flags::empty();
        self.regs.f.set(Flags::C, bit0 != 0);
    }

    pub fn rla(&mut self) {
        let old_c = self.regs.f.contains(Flags::C) as u8;
        let new_c = self.regs.a >> 7;
        self.regs.a = (self.regs.a << 1) | old_c;
        self.regs.f = Flags::empty();
        self.regs.f.set(Flags::C, new_c != 0);
    }

    pub fn rra(&mut self) {
        let old_c = self.regs.f.contains(Flags::C) as u8;
        let new_c = self.regs.a & 1;
        self.regs.a = (self.regs.a >> 1) | (old_c << 7);
        self.regs.f = Flags::empty();
        self.regs.f.set(Flags::C, new_c != 0);
    }

    // ── DAA ───────────────────────────────────────────────────────────────

    pub fn daa(&mut self) {
        let mut a = self.regs.a;
        if !self.regs.f.contains(Flags::N) {
            // After addition: upper-nibble correction first (uses original A),
            // then lower-nibble correction (uses potentially modified A).
            // This order matches Pan Docs and avoids spurious carry when H=1
            // and A is in 0x94..=0x99.
            if self.regs.f.contains(Flags::C) || a > 0x99 {
                a = a.wrapping_add(0x60);
                self.regs.f.insert(Flags::C);
            }
            if self.regs.f.contains(Flags::H) || (a & 0xF) > 9 {
                a = a.wrapping_add(0x06);
            }
        } else {
            // After subtraction: C correction first, then H correction.
            if self.regs.f.contains(Flags::C) {
                a = a.wrapping_sub(0x60);
            }
            if self.regs.f.contains(Flags::H) {
                a = a.wrapping_sub(0x06);
            }
        }
        self.regs.f.remove(Flags::H | Flags::Z);
        self.regs.f.set(Flags::Z, a == 0);
        self.regs.a = a;
    }
}

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal test bus backed by a flat 64 KiB array.
    struct TestBus([u8; 0x10000]);

    impl MemoryBus for TestBus {
        fn read(&self, addr: u16) -> u8 { self.0[addr as usize] }
        fn write(&mut self, addr: u16, val: u8) { self.0[addr as usize] = val; }
    }

    fn make_bus(prog: &[u8]) -> TestBus {
        let mut bus = TestBus([0u8; 0x10000]);
        // IE = 0, IF = 0 (disable all interrupts)
        bus.0[0xFFFF] = 0x00;
        bus.0[0xFF0F] = 0x00;
        for (i, &b) in prog.iter().enumerate() {
            bus.0[0x0100 + i] = b;
        }
        bus
    }

    #[test]
    fn nop_advances_pc() {
        let mut cpu = Cpu::new();
        let mut bus = make_bus(&[0x00]); // NOP
        let m = cpu.step(&mut bus);
        assert_eq!(m, 1);
        assert_eq!(cpu.regs.pc, 0x0101);
    }

    #[test]
    fn ld_b_imm() {
        let mut cpu = Cpu::new();
        let mut bus = make_bus(&[0x06, 0x42]); // LD B, 0x42
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.b, 0x42);
    }

    #[test]
    fn add_a_b() {
        let mut cpu = Cpu::new();
        cpu.regs.a = 0x10;
        cpu.regs.b = 0x20;
        let mut bus = make_bus(&[0x80]); // ADD A, B
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.a, 0x30);
        assert!(!cpu.regs.f.contains(Flags::Z));
        assert!(!cpu.regs.f.contains(Flags::C));
    }

    #[test]
    fn xor_a_zeroes() {
        let mut cpu = Cpu::new();
        cpu.regs.a = 0xFF;
        let mut bus = make_bus(&[0xAF]); // XOR A
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.a, 0x00);
        assert!(cpu.regs.f.contains(Flags::Z));
    }

    #[test]
    fn push_pop_bc() {
        let mut cpu = Cpu::new();
        cpu.regs.set_bc(0x1234);
        let mut bus = make_bus(&[0xC5, 0xD1]); // PUSH BC; POP DE
        cpu.step(&mut bus); // PUSH BC
        cpu.step(&mut bus); // POP DE
        assert_eq!(cpu.regs.de(), 0x1234);
    }

    #[test]
    fn jr_taken() {
        let mut cpu = Cpu::new();
        // JR +2 (PC advances past the instruction then +2)
        let mut bus = make_bus(&[0x18, 0x02]);
        let m = cpu.step(&mut bus);
        assert_eq!(m, 3);
        assert_eq!(cpu.regs.pc, 0x0104); // 0x0102 + 2
    }

    #[test]
    fn jr_nz_not_taken() {
        let mut cpu = Cpu::new();
        cpu.regs.f.insert(Flags::Z);
        let mut bus = make_bus(&[0x20, 0x05]); // JR NZ, +5 (not taken)
        let m = cpu.step(&mut bus);
        assert_eq!(m, 2);
        assert_eq!(cpu.regs.pc, 0x0102);
    }

    #[test]
    fn daa_after_add() {
        let mut cpu = Cpu::new();
        // 0x09 + 0x01 = 0x10 in BCD → DAA should give 0x10 (already fine)
        cpu.regs.a = 0x09;
        cpu.regs.b = 0x01;
        let mut bus = make_bus(&[0x80, 0x27]); // ADD A, B; DAA
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.a, 0x0A);
        cpu.step(&mut bus); // DAA
        assert_eq!(cpu.regs.a, 0x10);
    }

    #[test]
    fn cb_bit_sets_z() {
        let mut cpu = Cpu::new();
        cpu.regs.b = 0b00000000;
        let mut bus = make_bus(&[0xCB, 0x40]); // BIT 0, B
        cpu.step(&mut bus);
        assert!(cpu.regs.f.contains(Flags::Z)); // bit 0 of B is 0 → Z set
    }

    #[test]
    fn cb_set_clears_z() {
        let mut cpu = Cpu::new();
        cpu.regs.b = 0x00;
        let mut bus = make_bus(&[0xCB, 0xC0]); // SET 0, B
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.b, 0x01);
    }
}
