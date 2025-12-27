# gb-rust-emu

`gb-rust-emu` is an experimental **Game Boy emulator** written in **Rust**, focused on accuracy, performance, and code clarity.  
The goal of this project is to build the core components of the original handheld console — including the **Sharp LR35902 CPU**, memory, timers, interrupts, graphics (*PPU*), and audio (*APU*) — to run classic ROMs with high fidelity.

> **Status:** Work in progress  
> **License:** MIT

---

## ✨ Features (planned / in progress)

- [ ] Full instruction set implementation for the **LR35902 CPU**
- [ ] Cartridge support (**MBC1 / MBC3 / MBC5**)
- [ ] **PPU** emulation (LCD modes, tilemaps, sprites)
- [ ] **APU** emulation for audio playback
- [ ] Basic UI to load and run ROMs
- [ ] Debug tools (register inspection, VRAM viewer, stack tracing)

---

## 🎯 Project goals

- Learn Rust by building a complete emulator from scratch
- Document the architecture and design decisions along the way
- Keep the codebase modular, readable, and well-tested
- Achieve compatibility with a set of iconic ROMs and test suites

---

## 📄 License

This project is licensed under the MIT License.
You are free to use, modify, and distribute the software under the terms of the license.
See LICENSE for details.

## ⭐ Acknowledgements

Inspired by public documentation and reverse-engineering efforts around Game Boy hardware.

Thanks to emulator developers whose work helps keep retro computing alive.