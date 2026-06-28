//! `gb-core` — Game Boy (DMG) emulation library.
//!
//! Platform-agnostic; no I/O, no windowing, no audio output. Consumers (e.g.
//! `gb-app`) drive the emulator via [`GameBoy::tick`] / [`GameBoy::run_frame`]
//! and pull framebuffer / audio samples out through the public API.

pub mod apu;
pub mod bus;
pub mod cartridge;
pub mod cpu;
pub mod gameboy;
pub mod interrupts;
pub mod joypad;
pub mod ppu;
pub mod serial;
pub mod timer;

pub use gameboy::GameBoy;
pub use joypad::JoypadKey;
