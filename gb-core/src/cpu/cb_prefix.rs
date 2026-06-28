use super::Cpu;
use super::instructions::{get_r, set_r};
use super::MemoryBus;
use crate::cpu::registers::Flags;

/// Execute a CB-prefixed opcode and return M-cycles consumed.
///
/// Structure:
///   bits 7-6: operation class (00=shift/rotate, 01=BIT, 10=RES, 11=SET)
///   bits 5-3: parameter (shift type or bit index)
///   bits 2-0: register operand (0=B … 5=L, 6=(HL), 7=A)
pub fn execute(cpu: &mut Cpu, bus: &mut impl MemoryBus, opcode: u8) -> u32 {
    let r = opcode & 0x07;
    let uses_hl = r == 6;

    match opcode >> 6 {
        0x00 => {
            // Shifts and rotates
            let val = get_r(cpu, bus, r);
            let result = match (opcode >> 3) & 7 {
                0 => rlc(cpu, val),
                1 => rrc(cpu, val),
                2 => rl(cpu, val),
                3 => rr(cpu, val),
                4 => sla(cpu, val),
                5 => sra(cpu, val),
                6 => swap(cpu, val),
                7 => srl(cpu, val),
                _ => unreachable!(),
            };
            set_r(cpu, bus, r, result);
            if uses_hl { 4 } else { 2 }
        }
        0x01 => {
            // BIT b, r
            let bit = (opcode >> 3) & 7;
            let val = get_r(cpu, bus, r);
            cpu.regs.f.remove(Flags::N | Flags::Z);
            cpu.regs.f.insert(Flags::H);
            cpu.regs.f.set(Flags::Z, (val >> bit) & 1 == 0);
            if uses_hl { 3 } else { 2 }
        }
        0x02 => {
            // RES b, r
            let bit = (opcode >> 3) & 7;
            let val = get_r(cpu, bus, r);
            set_r(cpu, bus, r, val & !(1 << bit));
            if uses_hl { 4 } else { 2 }
        }
        0x03 => {
            // SET b, r
            let bit = (opcode >> 3) & 7;
            let val = get_r(cpu, bus, r);
            set_r(cpu, bus, r, val | (1 << bit));
            if uses_hl { 4 } else { 2 }
        }
        _ => unreachable!(),
    }
}

// ── Rotate / shift helpers ────────────────────────────────────────────────────

fn rlc(cpu: &mut Cpu, val: u8) -> u8 {
    let bit7 = val >> 7;
    let result = (val << 1) | bit7;
    cpu.regs.f = Flags::empty();
    cpu.regs.f.set(Flags::Z, result == 0);
    cpu.regs.f.set(Flags::C, bit7 != 0);
    result
}

fn rrc(cpu: &mut Cpu, val: u8) -> u8 {
    let bit0 = val & 1;
    let result = (val >> 1) | (bit0 << 7);
    cpu.regs.f = Flags::empty();
    cpu.regs.f.set(Flags::Z, result == 0);
    cpu.regs.f.set(Flags::C, bit0 != 0);
    result
}

fn rl(cpu: &mut Cpu, val: u8) -> u8 {
    let old_c = cpu.regs.f.contains(Flags::C) as u8;
    let new_c = val >> 7;
    let result = (val << 1) | old_c;
    cpu.regs.f = Flags::empty();
    cpu.regs.f.set(Flags::Z, result == 0);
    cpu.regs.f.set(Flags::C, new_c != 0);
    result
}

fn rr(cpu: &mut Cpu, val: u8) -> u8 {
    let old_c = cpu.regs.f.contains(Flags::C) as u8;
    let new_c = val & 1;
    let result = (val >> 1) | (old_c << 7);
    cpu.regs.f = Flags::empty();
    cpu.regs.f.set(Flags::Z, result == 0);
    cpu.regs.f.set(Flags::C, new_c != 0);
    result
}

fn sla(cpu: &mut Cpu, val: u8) -> u8 {
    let new_c = val >> 7;
    let result = val << 1;
    cpu.regs.f = Flags::empty();
    cpu.regs.f.set(Flags::Z, result == 0);
    cpu.regs.f.set(Flags::C, new_c != 0);
    result
}

fn sra(cpu: &mut Cpu, val: u8) -> u8 {
    let new_c = val & 1;
    let result = (val >> 1) | (val & 0x80); // arithmetic: preserve sign bit
    cpu.regs.f = Flags::empty();
    cpu.regs.f.set(Flags::Z, result == 0);
    cpu.regs.f.set(Flags::C, new_c != 0);
    result
}

fn swap(cpu: &mut Cpu, val: u8) -> u8 {
    let result = (val << 4) | (val >> 4);
    cpu.regs.f = Flags::empty();
    cpu.regs.f.set(Flags::Z, result == 0);
    result
}

fn srl(cpu: &mut Cpu, val: u8) -> u8 {
    let new_c = val & 1;
    let result = val >> 1;
    cpu.regs.f = Flags::empty();
    cpu.regs.f.set(Flags::Z, result == 0);
    cpu.regs.f.set(Flags::C, new_c != 0);
    result
}
