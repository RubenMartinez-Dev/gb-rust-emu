/// Integration tests using Blargg's test ROMs.
///
/// ROMs are **not** committed to the repository. Place them in:
///   gb-core/tests/roms/blargg/
///
/// Run with:
///   cargo test --test blargg -- --include-ignored
use gb_core::GameBoy;
use std::path::Path;

/// Run a ROM until the serial output contains "Passed" or "Failed",
/// or until `max_t_cycles` T-cycles have been consumed.
fn run_until_serial_done(rom_path: &str, max_t_cycles: u64) -> String {
    let path = Path::new(rom_path);
    if !path.exists() {
        return format!("SKIP: ROM not found at {}", rom_path);
    }
    let rom = std::fs::read(path).expect("failed to read ROM");

    let mut gb = GameBoy::new();
    gb.load_rom(rom).expect("failed to load ROM");

    let mut elapsed = 0u64;
    loop {
        let m = gb.cpu.step(&mut gb.bus);
        let t = m as u64 * 4;
        gb.bus.tick(m * 4);
        elapsed += t;

        let output = gb.serial_output();
        if output.contains("Passed") || output.contains("Failed") || output.contains("passed") || output.contains("failed") {
            return output.into_owned();
        }
        if elapsed >= max_t_cycles {
            return format!("TIMEOUT after {} T-cycles. Serial: {}", elapsed, gb.serial_output());
        }
    }
}

const BLARGG_DIR: &str = "tests/roms/blargg";
const TWO_HUNDRED_M: u64 = 200_000_000;

// ── cpu_instrs ────────────────────────────────────────────────────────────────

#[test]
#[ignore]
fn blargg_01_special() {
    let result = run_until_serial_done(
        &format!("{}/cpu_instrs/individual/01-special.gb", BLARGG_DIR),
        TWO_HUNDRED_M,
    );
    println!("{}", result);
    assert!(result.contains("Passed"), "Got: {}", result);
}

#[test]
#[ignore]
fn blargg_02_interrupts() {
    let result = run_until_serial_done(
        &format!("{}/cpu_instrs/individual/02-interrupts.gb", BLARGG_DIR),
        TWO_HUNDRED_M,
    );
    println!("{}", result);
    assert!(result.contains("Passed"), "Got: {}", result);
}

#[test]
#[ignore]
fn blargg_03_op_sp_hl() {
    let result = run_until_serial_done(
        &format!("{}/cpu_instrs/individual/03-op sp,hl.gb", BLARGG_DIR),
        TWO_HUNDRED_M,
    );
    println!("{}", result);
    assert!(result.contains("Passed"), "Got: {}", result);
}

#[test]
#[ignore]
fn blargg_04_op_r_imm() {
    let result = run_until_serial_done(
        &format!("{}/cpu_instrs/individual/04-op r,imm.gb", BLARGG_DIR),
        TWO_HUNDRED_M,
    );
    println!("{}", result);
    assert!(result.contains("Passed"), "Got: {}", result);
}

#[test]
#[ignore]
fn blargg_05_op_rp() {
    let result = run_until_serial_done(
        &format!("{}/cpu_instrs/individual/05-op rp.gb", BLARGG_DIR),
        TWO_HUNDRED_M,
    );
    println!("{}", result);
    assert!(result.contains("Passed"), "Got: {}", result);
}

#[test]
#[ignore]
fn blargg_06_ld_r_r() {
    let result = run_until_serial_done(
        &format!("{}/cpu_instrs/individual/06-ld r,r.gb", BLARGG_DIR),
        TWO_HUNDRED_M,
    );
    println!("{}", result);
    assert!(result.contains("Passed"), "Got: {}", result);
}

#[test]
#[ignore]
fn blargg_07_jr_jp_call_ret_rst() {
    let result = run_until_serial_done(
        &format!("{}/cpu_instrs/individual/07-jr,jp,call,ret,rst.gb", BLARGG_DIR),
        TWO_HUNDRED_M,
    );
    println!("{}", result);
    assert!(result.contains("Passed"), "Got: {}", result);
}

#[test]
#[ignore]
fn blargg_08_misc_instrs() {
    let result = run_until_serial_done(
        &format!("{}/cpu_instrs/individual/08-misc instrs.gb", BLARGG_DIR),
        TWO_HUNDRED_M,
    );
    println!("{}", result);
    assert!(result.contains("Passed"), "Got: {}", result);
}

#[test]
#[ignore]
fn blargg_09_op_r_r() {
    let result = run_until_serial_done(
        &format!("{}/cpu_instrs/individual/09-op r,r.gb", BLARGG_DIR),
        TWO_HUNDRED_M,
    );
    println!("{}", result);
    assert!(result.contains("Passed"), "Got: {}", result);
}

#[test]
#[ignore]
fn blargg_10_bit_ops() {
    let result = run_until_serial_done(
        &format!("{}/cpu_instrs/individual/10-bit ops.gb", BLARGG_DIR),
        TWO_HUNDRED_M,
    );
    println!("{}", result);
    assert!(result.contains("Passed"), "Got: {}", result);
}

#[test]
#[ignore]
fn blargg_11_op_a_hl() {
    let result = run_until_serial_done(
        &format!("{}/cpu_instrs/individual/11-op a,(hl).gb", BLARGG_DIR),
        TWO_HUNDRED_M,
    );
    println!("{}", result);
    assert!(result.contains("Passed"), "Got: {}", result);
}

#[test]
#[ignore]
fn blargg_cpu_instrs_all() {
    let result = run_until_serial_done(
        &format!("{}/cpu_instrs/cpu_instrs.gb", BLARGG_DIR),
        // The combined ROM takes longer
        1_000_000_000,
    );
    println!("{}", result);
    assert!(result.contains("Passed"), "Got: {}", result);
}

#[test]
#[ignore]
fn blargg_instr_timing() {
    let result = run_until_serial_done(
        &format!("{}/instr_timing/instr_timing.gb", BLARGG_DIR),
        TWO_HUNDRED_M,
    );
    println!("{}", result);
    assert!(result.contains("Passed"), "Got: {}", result);
}
