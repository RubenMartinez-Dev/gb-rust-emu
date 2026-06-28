use super::{Cpu, MemoryBus};
use crate::cpu::registers::Flags;

// ── Register-operand helpers ──────────────────────────────────────────────────
// The LR35902 encodes an 8-bit register source/destination in 3 bits:
//   0=B  1=C  2=D  3=E  4=H  5=L  6=(HL)  7=A

#[inline]
pub(super) fn get_r(cpu: &Cpu, bus: &impl MemoryBus, r: u8) -> u8 {
    match r & 7 {
        0 => cpu.regs.b,
        1 => cpu.regs.c,
        2 => cpu.regs.d,
        3 => cpu.regs.e,
        4 => cpu.regs.h,
        5 => cpu.regs.l,
        6 => bus.read(cpu.regs.hl()),
        7 => cpu.regs.a,
        _ => unreachable!(),
    }
}

#[inline]
pub(super) fn set_r(cpu: &mut Cpu, bus: &mut impl MemoryBus, r: u8, val: u8) {
    match r & 7 {
        0 => cpu.regs.b = val,
        1 => cpu.regs.c = val,
        2 => cpu.regs.d = val,
        3 => cpu.regs.e = val,
        4 => cpu.regs.h = val,
        5 => cpu.regs.l = val,
        6 => bus.write(cpu.regs.hl(), val),
        7 => cpu.regs.a = val,
        _ => unreachable!(),
    }
}

// ── Main instruction dispatcher ───────────────────────────────────────────────
// Returns M-cycles consumed (1 M-cycle = 4 T-cycles).

pub fn execute(cpu: &mut Cpu, bus: &mut impl MemoryBus, opcode: u8) -> u32 {
    match opcode {
        // ── Misc / Control ────────────────────────────────────────────────
        0x00 => 1, // NOP

        0x07 => { cpu.rlca(); 1 } // RLCA
        0x0F => { cpu.rrca(); 1 } // RRCA
        0x17 => { cpu.rla();  1 } // RLA
        0x1F => { cpu.rra();  1 } // RRA
        0x27 => { cpu.daa();  1 } // DAA
        0x2F => {                  // CPL
            cpu.regs.a = !cpu.regs.a;
            cpu.regs.f.insert(Flags::N | Flags::H);
            1
        }
        0x37 => {                  // SCF
            cpu.regs.f.remove(Flags::N | Flags::H);
            cpu.regs.f.insert(Flags::C);
            1
        }
        0x3F => {                  // CCF
            cpu.regs.f.remove(Flags::N | Flags::H);
            cpu.regs.f.toggle(Flags::C);
            1
        }
        0x76 => {                  // HALT
            let ie = bus.read(0xFFFF);
            let ifr = bus.read(0xFF0F);
            if !cpu.ime && (ie & ifr & 0x1F) != 0 {
                cpu.halt_bug = true;
            } else {
                cpu.halted = true;
            }
            1
        }
        0x10 => { cpu.fetch_byte(bus); 1 } // STOP (consume 0x00)
        0xF3 => { cpu.ime = false; cpu.ime_pending = false; 1 } // DI
        0xFB => { cpu.ime_pending = true; 1 } // EI (delayed by one instruction)

        // ── 8-bit Loads ───────────────────────────────────────────────────

        // LD r, n
        0x06 => { cpu.regs.b = cpu.fetch_byte(bus); 2 }
        0x0E => { cpu.regs.c = cpu.fetch_byte(bus); 2 }
        0x16 => { cpu.regs.d = cpu.fetch_byte(bus); 2 }
        0x1E => { cpu.regs.e = cpu.fetch_byte(bus); 2 }
        0x26 => { cpu.regs.h = cpu.fetch_byte(bus); 2 }
        0x2E => { cpu.regs.l = cpu.fetch_byte(bus); 2 }
        0x36 => { let v = cpu.fetch_byte(bus); bus.write(cpu.regs.hl(), v); 3 }
        0x3E => { cpu.regs.a = cpu.fetch_byte(bus); 2 }

        // LD A, (rr)
        0x0A => { cpu.regs.a = bus.read(cpu.regs.bc()); 2 }
        0x1A => { cpu.regs.a = bus.read(cpu.regs.de()); 2 }
        0x2A => {
            cpu.regs.a = bus.read(cpu.regs.hl());
            cpu.regs.set_hl(cpu.regs.hl().wrapping_add(1));
            2
        }
        0x3A => {
            cpu.regs.a = bus.read(cpu.regs.hl());
            cpu.regs.set_hl(cpu.regs.hl().wrapping_sub(1));
            2
        }

        // LD (rr), A
        0x02 => { bus.write(cpu.regs.bc(), cpu.regs.a); 2 }
        0x12 => { bus.write(cpu.regs.de(), cpu.regs.a); 2 }
        0x22 => {
            bus.write(cpu.regs.hl(), cpu.regs.a);
            cpu.regs.set_hl(cpu.regs.hl().wrapping_add(1));
            2
        }
        0x32 => {
            bus.write(cpu.regs.hl(), cpu.regs.a);
            cpu.regs.set_hl(cpu.regs.hl().wrapping_sub(1));
            2
        }

        // LDH (n), A  /  LDH A, (n)
        0xE0 => {
            let offset = cpu.fetch_byte(bus) as u16;
            bus.write(0xFF00 | offset, cpu.regs.a);
            3
        }
        0xF0 => {
            let offset = cpu.fetch_byte(bus) as u16;
            cpu.regs.a = bus.read(0xFF00 | offset);
            3
        }

        // LD (C), A  /  LD A, (C)
        0xE2 => { bus.write(0xFF00 | cpu.regs.c as u16, cpu.regs.a); 2 }
        0xF2 => { cpu.regs.a = bus.read(0xFF00 | cpu.regs.c as u16); 2 }

        // LD (nn), A  /  LD A, (nn)
        0xEA => { let addr = cpu.fetch_word(bus); bus.write(addr, cpu.regs.a); 4 }
        0xFA => { let addr = cpu.fetch_word(bus); cpu.regs.a = bus.read(addr); 4 }

        // ── 16-bit Loads ──────────────────────────────────────────────────

        0x01 => { let v = cpu.fetch_word(bus); cpu.regs.set_bc(v); 3 }
        0x11 => { let v = cpu.fetch_word(bus); cpu.regs.set_de(v); 3 }
        0x21 => { let v = cpu.fetch_word(bus); cpu.regs.set_hl(v); 3 }
        0x31 => { cpu.regs.sp = cpu.fetch_word(bus); 3 }

        0x08 => {
            // LD (nn), SP
            let addr = cpu.fetch_word(bus);
            let sp = cpu.regs.sp;
            bus.write(addr, sp as u8);
            bus.write(addr.wrapping_add(1), (sp >> 8) as u8);
            5
        }
        0xF9 => { cpu.regs.sp = cpu.regs.hl(); 2 } // LD SP, HL

        0xF8 => {
            // LD HL, SP+r8
            let offset = cpu.fetch_byte(bus) as i8 as i32;
            let sp = cpu.regs.sp as i32;
            let result = sp.wrapping_add(offset);
            cpu.regs.f = Flags::empty();
            cpu.regs.f.set(Flags::H, ((sp ^ offset ^ result) & 0x10) != 0);
            cpu.regs.f.set(Flags::C, ((sp ^ offset ^ result) & 0x100) != 0);
            cpu.regs.set_hl(result as u16);
            3
        }

        // PUSH / POP
        0xC1 => { let v = cpu.pop(bus); cpu.regs.set_bc(v); 3 }
        0xD1 => { let v = cpu.pop(bus); cpu.regs.set_de(v); 3 }
        0xE1 => { let v = cpu.pop(bus); cpu.regs.set_hl(v); 3 }
        0xF1 => { let v = cpu.pop(bus); cpu.regs.set_af(v); 3 }

        0xC5 => { let v = cpu.regs.bc(); cpu.push(bus, v); 4 }
        0xD5 => { let v = cpu.regs.de(); cpu.push(bus, v); 4 }
        0xE5 => { let v = cpu.regs.hl(); cpu.push(bus, v); 4 }
        0xF5 => { let v = cpu.regs.af(); cpu.push(bus, v); 4 }

        // ── 16-bit Arithmetic ─────────────────────────────────────────────

        0x03 => { cpu.regs.set_bc(cpu.regs.bc().wrapping_add(1)); 2 }
        0x13 => { cpu.regs.set_de(cpu.regs.de().wrapping_add(1)); 2 }
        0x23 => { cpu.regs.set_hl(cpu.regs.hl().wrapping_add(1)); 2 }
        0x33 => { cpu.regs.sp = cpu.regs.sp.wrapping_add(1); 2 }

        0x0B => { cpu.regs.set_bc(cpu.regs.bc().wrapping_sub(1)); 2 }
        0x1B => { cpu.regs.set_de(cpu.regs.de().wrapping_sub(1)); 2 }
        0x2B => { cpu.regs.set_hl(cpu.regs.hl().wrapping_sub(1)); 2 }
        0x3B => { cpu.regs.sp = cpu.regs.sp.wrapping_sub(1); 2 }

        0x09 => { let v = cpu.regs.bc(); cpu.add_hl(v); 2 }
        0x19 => { let v = cpu.regs.de(); cpu.add_hl(v); 2 }
        0x29 => { let v = cpu.regs.hl(); cpu.add_hl(v); 2 }
        0x39 => { let v = cpu.regs.sp;  cpu.add_hl(v); 2 }

        0xE8 => {
            // ADD SP, r8
            let offset = cpu.fetch_byte(bus) as i8 as i32;
            let sp = cpu.regs.sp as i32;
            let result = sp.wrapping_add(offset);
            cpu.regs.f = Flags::empty();
            cpu.regs.f.set(Flags::H, ((sp ^ offset ^ result) & 0x10) != 0);
            cpu.regs.f.set(Flags::C, ((sp ^ offset ^ result) & 0x100) != 0);
            cpu.regs.sp = result as u16;
            4
        }

        // ── 8-bit INC / DEC ──────────────────────────────────────────────

        0x04 => { cpu.regs.b = cpu.inc8(cpu.regs.b); 1 }
        0x0C => { cpu.regs.c = cpu.inc8(cpu.regs.c); 1 }
        0x14 => { cpu.regs.d = cpu.inc8(cpu.regs.d); 1 }
        0x1C => { cpu.regs.e = cpu.inc8(cpu.regs.e); 1 }
        0x24 => { cpu.regs.h = cpu.inc8(cpu.regs.h); 1 }
        0x2C => { cpu.regs.l = cpu.inc8(cpu.regs.l); 1 }
        0x34 => {
            let hl = cpu.regs.hl();
            let v = cpu.inc8(bus.read(hl));
            bus.write(hl, v);
            3
        }
        0x3C => { cpu.regs.a = cpu.inc8(cpu.regs.a); 1 }

        0x05 => { cpu.regs.b = cpu.dec8(cpu.regs.b); 1 }
        0x0D => { cpu.regs.c = cpu.dec8(cpu.regs.c); 1 }
        0x15 => { cpu.regs.d = cpu.dec8(cpu.regs.d); 1 }
        0x1D => { cpu.regs.e = cpu.dec8(cpu.regs.e); 1 }
        0x25 => { cpu.regs.h = cpu.dec8(cpu.regs.h); 1 }
        0x2D => { cpu.regs.l = cpu.dec8(cpu.regs.l); 1 }
        0x35 => {
            let hl = cpu.regs.hl();
            let v = cpu.dec8(bus.read(hl));
            bus.write(hl, v);
            3
        }
        0x3D => { cpu.regs.a = cpu.dec8(cpu.regs.a); 1 }

        // ── LD r, r' block (0x40–0x7F except 0x76) ───────────────────────
        0x40..=0x7F => {
            // 0x76 = HALT is handled above
            let src = opcode & 7;
            let dst = (opcode >> 3) & 7;
            let val = get_r(cpu, bus, src);
            set_r(cpu, bus, dst, val);
            if src == 6 || dst == 6 { 2 } else { 1 }
        }

        // ── 8-bit ALU (0x80–0xBF) ─────────────────────────────────────────
        0x80..=0xBF => {
            let r = opcode & 7;
            let val = get_r(cpu, bus, r);
            match (opcode >> 3) & 7 {
                0 => cpu.add8(val),
                1 => cpu.adc8(val),
                2 => cpu.sub8(val),
                3 => cpu.sbc8(val),
                4 => cpu.and8(val),
                5 => cpu.xor8(val),
                6 => cpu.or8(val),
                7 => cpu.cp8(val),
                _ => unreachable!(),
            }
            if r == 6 { 2 } else { 1 }
        }

        // 8-bit ALU with immediate
        0xC6 => { let v = cpu.fetch_byte(bus); cpu.add8(v); 2 }
        0xCE => { let v = cpu.fetch_byte(bus); cpu.adc8(v); 2 }
        0xD6 => { let v = cpu.fetch_byte(bus); cpu.sub8(v); 2 }
        0xDE => { let v = cpu.fetch_byte(bus); cpu.sbc8(v); 2 }
        0xE6 => { let v = cpu.fetch_byte(bus); cpu.and8(v); 2 }
        0xEE => { let v = cpu.fetch_byte(bus); cpu.xor8(v); 2 }
        0xF6 => { let v = cpu.fetch_byte(bus); cpu.or8(v); 2 }
        0xFE => { let v = cpu.fetch_byte(bus); cpu.cp8(v); 2 }

        // ── Jumps ─────────────────────────────────────────────────────────

        0x18 => {
            let offset = cpu.fetch_byte(bus) as i8;
            cpu.regs.pc = cpu.regs.pc.wrapping_add(offset as u16);
            3
        }
        0x20 => {
            let offset = cpu.fetch_byte(bus) as i8;
            if !cpu.regs.f.contains(Flags::Z) {
                cpu.regs.pc = cpu.regs.pc.wrapping_add(offset as u16);
                3
            } else {
                2
            }
        }
        0x28 => {
            let offset = cpu.fetch_byte(bus) as i8;
            if cpu.regs.f.contains(Flags::Z) {
                cpu.regs.pc = cpu.regs.pc.wrapping_add(offset as u16);
                3
            } else {
                2
            }
        }
        0x30 => {
            let offset = cpu.fetch_byte(bus) as i8;
            if !cpu.regs.f.contains(Flags::C) {
                cpu.regs.pc = cpu.regs.pc.wrapping_add(offset as u16);
                3
            } else {
                2
            }
        }
        0x38 => {
            let offset = cpu.fetch_byte(bus) as i8;
            if cpu.regs.f.contains(Flags::C) {
                cpu.regs.pc = cpu.regs.pc.wrapping_add(offset as u16);
                3
            } else {
                2
            }
        }

        0xC3 => { cpu.regs.pc = cpu.fetch_word(bus); 4 } // JP nn
        0xE9 => { cpu.regs.pc = cpu.regs.hl(); 1 }       // JP HL

        0xC2 => {
            let addr = cpu.fetch_word(bus);
            if !cpu.regs.f.contains(Flags::Z) { cpu.regs.pc = addr; 4 } else { 3 }
        }
        0xCA => {
            let addr = cpu.fetch_word(bus);
            if cpu.regs.f.contains(Flags::Z) { cpu.regs.pc = addr; 4 } else { 3 }
        }
        0xD2 => {
            let addr = cpu.fetch_word(bus);
            if !cpu.regs.f.contains(Flags::C) { cpu.regs.pc = addr; 4 } else { 3 }
        }
        0xDA => {
            let addr = cpu.fetch_word(bus);
            if cpu.regs.f.contains(Flags::C) { cpu.regs.pc = addr; 4 } else { 3 }
        }

        // ── Calls ─────────────────────────────────────────────────────────

        0xCD => {
            let addr = cpu.fetch_word(bus);
            let pc = cpu.regs.pc;
            cpu.push(bus, pc);
            cpu.regs.pc = addr;
            6
        }
        0xC4 => {
            let addr = cpu.fetch_word(bus);
            if !cpu.regs.f.contains(Flags::Z) {
                let pc = cpu.regs.pc;
                cpu.push(bus, pc);
                cpu.regs.pc = addr;
                6
            } else {
                3
            }
        }
        0xCC => {
            let addr = cpu.fetch_word(bus);
            if cpu.regs.f.contains(Flags::Z) {
                let pc = cpu.regs.pc;
                cpu.push(bus, pc);
                cpu.regs.pc = addr;
                6
            } else {
                3
            }
        }
        0xD4 => {
            let addr = cpu.fetch_word(bus);
            if !cpu.regs.f.contains(Flags::C) {
                let pc = cpu.regs.pc;
                cpu.push(bus, pc);
                cpu.regs.pc = addr;
                6
            } else {
                3
            }
        }
        0xDC => {
            let addr = cpu.fetch_word(bus);
            if cpu.regs.f.contains(Flags::C) {
                let pc = cpu.regs.pc;
                cpu.push(bus, pc);
                cpu.regs.pc = addr;
                6
            } else {
                3
            }
        }

        // ── Returns ───────────────────────────────────────────────────────

        0xC9 => { cpu.regs.pc = cpu.pop(bus); 4 }
        0xD9 => { cpu.regs.pc = cpu.pop(bus); cpu.ime = true; 4 } // RETI

        0xC0 => {
            if !cpu.regs.f.contains(Flags::Z) { cpu.regs.pc = cpu.pop(bus); 5 } else { 2 }
        }
        0xC8 => {
            if cpu.regs.f.contains(Flags::Z) { cpu.regs.pc = cpu.pop(bus); 5 } else { 2 }
        }
        0xD0 => {
            if !cpu.regs.f.contains(Flags::C) { cpu.regs.pc = cpu.pop(bus); 5 } else { 2 }
        }
        0xD8 => {
            if cpu.regs.f.contains(Flags::C) { cpu.regs.pc = cpu.pop(bus); 5 } else { 2 }
        }

        // ── RST ───────────────────────────────────────────────────────────

        0xC7 => { let pc = cpu.regs.pc; cpu.push(bus, pc); cpu.regs.pc = 0x00; 4 }
        0xCF => { let pc = cpu.regs.pc; cpu.push(bus, pc); cpu.regs.pc = 0x08; 4 }
        0xD7 => { let pc = cpu.regs.pc; cpu.push(bus, pc); cpu.regs.pc = 0x10; 4 }
        0xDF => { let pc = cpu.regs.pc; cpu.push(bus, pc); cpu.regs.pc = 0x18; 4 }
        0xE7 => { let pc = cpu.regs.pc; cpu.push(bus, pc); cpu.regs.pc = 0x20; 4 }
        0xEF => { let pc = cpu.regs.pc; cpu.push(bus, pc); cpu.regs.pc = 0x28; 4 }
        0xF7 => { let pc = cpu.regs.pc; cpu.push(bus, pc); cpu.regs.pc = 0x30; 4 }
        0xFF => { let pc = cpu.regs.pc; cpu.push(bus, pc); cpu.regs.pc = 0x38; 4 }

        // ── CB Prefix ─────────────────────────────────────────────────────

        0xCB => {
            let cb_op = cpu.fetch_byte(bus);
            crate::cpu::cb_prefix::execute(cpu, bus, cb_op)
        }

        // ── Illegal opcodes ───────────────────────────────────────────────
        0xD3 | 0xDB | 0xDD | 0xE3 | 0xE4 | 0xEB | 0xEC | 0xED | 0xF4 | 0xFC | 0xFD => {
            log::warn!(
                "Illegal opcode 0x{:02X} at PC=0x{:04X}",
                opcode,
                cpu.regs.pc.wrapping_sub(1)
            );
            1
        }
    }
}
