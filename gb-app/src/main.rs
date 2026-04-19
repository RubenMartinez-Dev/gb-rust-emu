mod audio;
mod input;
mod renderer;

use clap::Parser;
use gb_core::GameBoy;
use pixels::{Pixels, SurfaceTexture};
use std::fs;
use winit::{
    dpi::LogicalSize,
    event::{Event, VirtualKeyCode, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::WindowBuilder,
};

const WIDTH: u32 = 160;
const HEIGHT: u32 = 144;
const SCALE: u32 = 3;

#[derive(Parser, Debug)]
#[command(author, version, about = "Game Boy (DMG) emulator")]
struct Args {
    /// Path to a Game Boy ROM (.gb)
    rom: String,

    /// Audio sample rate in Hz
    #[arg(long, default_value_t = 44100)]
    sample_rate: u32,
}

fn main() {
    env_logger::init();

    let args = Args::parse();

    let rom_data = fs::read(&args.rom)
        .unwrap_or_else(|e| panic!("Failed to read ROM '{}': {}", args.rom, e));

    let mut gb = GameBoy::new();
    gb.load_rom(rom_data).expect("failed to load ROM");

    let event_loop = EventLoop::new();
    let window = WindowBuilder::new()
        .with_title("gb-rust-emu")
        .with_inner_size(LogicalSize::new(WIDTH * SCALE, HEIGHT * SCALE))
        .with_resizable(false)
        .build(&event_loop)
        .expect("failed to create window");

    let window_size = window.inner_size();
    let surface_texture = SurfaceTexture::new(window_size.width, window_size.height, &window);
    let mut pixels = Pixels::new(WIDTH, HEIGHT, surface_texture)
        .expect("failed to create pixel buffer");

    // Set up audio output (silence until Phase 4 ring buffer integration)
    let _audio_stream = audio::AudioStream::new(args.sample_rate);

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Poll;

        match event {
            Event::RedrawRequested(_) => {
                renderer::blit(pixels.frame_mut(), gb.framebuffer());
                if pixels.render().is_err() {
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::MainEventsCleared => {
                // Run one full frame worth of emulation then request a redraw
                gb.run_frame();
                window.request_redraw();
            }
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    *control_flow = ControlFlow::Exit;
                }
                WindowEvent::KeyboardInput { input, .. } => {
                    // Escape exits the emulator
                    if input.virtual_keycode == Some(VirtualKeyCode::Escape) {
                        *control_flow = ControlFlow::Exit;
                        return;
                    }
                    if let Some(key) = input::translate(input.virtual_keycode) {
                        match input.state {
                            winit::event::ElementState::Pressed => {
                                gb.bus.joypad.press(key);
                            }
                            winit::event::ElementState::Released => {
                                gb.bus.joypad.release(key);
                            }
                        }
                    }
                }
                _ => {}
            },
            _ => {}
        }
    });
}
