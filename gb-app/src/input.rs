use gb_core::JoypadKey;
use winit::event::VirtualKeyCode;

/// Map a winit `VirtualKeyCode` to a `JoypadKey`.
/// Returns `None` for unmapped keys.
pub fn translate(keycode: Option<VirtualKeyCode>) -> Option<JoypadKey> {
    match keycode? {
        VirtualKeyCode::Right  | VirtualKeyCode::D => Some(JoypadKey::Right),
        VirtualKeyCode::Left   | VirtualKeyCode::A => Some(JoypadKey::Left),
        VirtualKeyCode::Up     | VirtualKeyCode::W => Some(JoypadKey::Up),
        VirtualKeyCode::Down   | VirtualKeyCode::S => Some(JoypadKey::Down),
        VirtualKeyCode::Z      | VirtualKeyCode::J => Some(JoypadKey::A),
        VirtualKeyCode::X      | VirtualKeyCode::K => Some(JoypadKey::B),
        VirtualKeyCode::Return | VirtualKeyCode::I => Some(JoypadKey::Start),
        VirtualKeyCode::Back   | VirtualKeyCode::U => Some(JoypadKey::Select),
        _ => None,
    }
}
