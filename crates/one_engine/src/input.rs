//! Gestione degli input da tastiera e mouse (`ButtonInput`, `KeyCode`, `MouseButton`, eventi).

use crate::ecs::storage::Entity;
use crate::ecs::{Message, Resource, SystemSet, World};
use glam::Vec2;
use hashbrown::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InputSystems;
impl SystemSet for InputSystems {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ButtonState {
    Pressed,
    Released,
}

impl ButtonState {
    pub fn is_pressed(self) -> bool {
        matches!(self, Self::Pressed)
    }
}

#[derive(Clone, Debug)]
pub struct ButtonInput<T: Clone + Eq + std::hash::Hash + Send + Sync + 'static> {
    pressed: HashSet<T>,
    just_pressed: HashSet<T>,
    just_released: HashSet<T>,
}

impl<T: Clone + Eq + std::hash::Hash + Send + Sync + 'static> Resource for ButtonInput<T> {}

impl<T: Clone + Eq + std::hash::Hash + Send + Sync + 'static> Default for ButtonInput<T> {
    fn default() -> Self {
        Self {
            pressed: HashSet::new(),
            just_pressed: HashSet::new(),
            just_released: HashSet::new(),
        }
    }
}

impl<T: Clone + Eq + std::hash::Hash + Send + Sync + 'static> ButtonInput<T> {
    pub fn press(&mut self, input: T) {
        if self.pressed.insert(input.clone()) {
            self.just_pressed.insert(input);
        }
    }

    pub fn release(&mut self, input: T) {
        if self.pressed.remove(&input) {
            self.just_released.insert(input);
        }
    }

    pub fn release_all(&mut self) {
        for item in self.pressed.drain() {
            self.just_released.insert(item);
        }
    }

    #[inline]
    pub fn pressed(&self, input: T) -> bool {
        self.pressed.contains(&input)
    }

    pub fn any_pressed(&self, inputs: impl IntoIterator<Item = T>) -> bool {
        inputs.into_iter().any(|i| self.pressed.contains(&i))
    }

    #[inline]
    pub fn just_pressed(&self, input: T) -> bool {
        self.just_pressed.contains(&input)
    }

    pub fn any_just_pressed(&self, inputs: impl IntoIterator<Item = T>) -> bool {
        inputs.into_iter().any(|i| self.just_pressed.contains(&i))
    }

    #[inline]
    pub fn just_released(&self, input: T) -> bool {
        self.just_released.contains(&input)
    }

    pub fn clear_just_pressed(&mut self, input: T) -> bool {
        self.just_pressed.remove(&input)
    }

    pub fn clear_just_released(&mut self, input: T) -> bool {
        self.just_released.remove(&input)
    }

    pub fn reset(&mut self, input: T) {
        self.pressed.remove(&input);
        self.just_pressed.remove(&input);
        self.just_released.remove(&input);
    }

    pub fn clear(&mut self) {
        self.just_pressed.clear();
        self.just_released.clear();
    }

    pub fn reset_all(&mut self) {
        self.pressed.clear();
        self.just_pressed.clear();
        self.just_released.clear();
    }

    pub fn get_pressed(&self) -> impl ExactSizeIterator<Item = &T> {
        self.pressed.iter()
    }

    pub fn get_just_pressed(&self) -> impl ExactSizeIterator<Item = &T> {
        self.just_pressed.iter()
    }
}

pub(crate) fn clear_just_inputs(world: &mut World) {
    if let Some(mut keys) = world.get_resource_mut::<ButtonInput<KeyCode>>() {
        keys.clear();
    }
    if let Some(mut mouse) = world.get_resource_mut::<ButtonInput<MouseButton>>() {
        mouse.clear();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
    Other(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyCode {
    Backquote,
    Backslash,
    BracketLeft,
    BracketRight,
    Comma,
    Digit0,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    Equal,
    IntlBackslash,
    KeyA,
    KeyB,
    KeyC,
    KeyD,
    KeyE,
    KeyF,
    KeyG,
    KeyH,
    KeyI,
    KeyJ,
    KeyK,
    KeyL,
    KeyM,
    KeyN,
    KeyO,
    KeyP,
    KeyQ,
    KeyR,
    KeyS,
    KeyT,
    KeyU,
    KeyV,
    KeyW,
    KeyX,
    KeyY,
    KeyZ,
    Minus,
    Period,
    Quote,
    Semicolon,
    Slash,
    AltLeft,
    AltRight,
    Backspace,
    CapsLock,
    ControlLeft,
    ControlRight,
    Enter,
    SuperLeft,
    SuperRight,
    ShiftLeft,
    ShiftRight,
    Space,
    Tab,
    Delete,
    End,
    Home,
    Insert,
    PageDown,
    PageUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    NumLock,
    Numpad0,
    Numpad1,
    Numpad2,
    Numpad3,
    Numpad4,
    Numpad5,
    Numpad6,
    Numpad7,
    Numpad8,
    Numpad9,
    NumpadAdd,
    NumpadDecimal,
    NumpadDivide,
    NumpadEnter,
    NumpadMultiply,
    NumpadSubtract,
    Escape,
    PrintScreen,
    ScrollLock,
    Pause,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    Unidentified,
}

impl KeyCode {
    pub fn from_winit(code: winit::keyboard::PhysicalKey) -> Self {
        use winit::keyboard::{KeyCode as WK, PhysicalKey};
        let PhysicalKey::Code(k) = code else {
            return Self::Unidentified;
        };
        match k {
            WK::Backquote => Self::Backquote,
            WK::Backslash => Self::Backslash,
            WK::BracketLeft => Self::BracketLeft,
            WK::BracketRight => Self::BracketRight,
            WK::Comma => Self::Comma,
            WK::Digit0 => Self::Digit0,
            WK::Digit1 => Self::Digit1,
            WK::Digit2 => Self::Digit2,
            WK::Digit3 => Self::Digit3,
            WK::Digit4 => Self::Digit4,
            WK::Digit5 => Self::Digit5,
            WK::Digit6 => Self::Digit6,
            WK::Digit7 => Self::Digit7,
            WK::Digit8 => Self::Digit8,
            WK::Digit9 => Self::Digit9,
            WK::Equal => Self::Equal,
            WK::IntlBackslash => Self::IntlBackslash,
            WK::KeyA => Self::KeyA,
            WK::KeyB => Self::KeyB,
            WK::KeyC => Self::KeyC,
            WK::KeyD => Self::KeyD,
            WK::KeyE => Self::KeyE,
            WK::KeyF => Self::KeyF,
            WK::KeyG => Self::KeyG,
            WK::KeyH => Self::KeyH,
            WK::KeyI => Self::KeyI,
            WK::KeyJ => Self::KeyJ,
            WK::KeyK => Self::KeyK,
            WK::KeyL => Self::KeyL,
            WK::KeyM => Self::KeyM,
            WK::KeyN => Self::KeyN,
            WK::KeyO => Self::KeyO,
            WK::KeyP => Self::KeyP,
            WK::KeyQ => Self::KeyQ,
            WK::KeyR => Self::KeyR,
            WK::KeyS => Self::KeyS,
            WK::KeyT => Self::KeyT,
            WK::KeyU => Self::KeyU,
            WK::KeyV => Self::KeyV,
            WK::KeyW => Self::KeyW,
            WK::KeyX => Self::KeyX,
            WK::KeyY => Self::KeyY,
            WK::KeyZ => Self::KeyZ,
            WK::Minus => Self::Minus,
            WK::Period => Self::Period,
            WK::Quote => Self::Quote,
            WK::Semicolon => Self::Semicolon,
            WK::Slash => Self::Slash,
            WK::AltLeft => Self::AltLeft,
            WK::AltRight => Self::AltRight,
            WK::Backspace => Self::Backspace,
            WK::CapsLock => Self::CapsLock,
            WK::ControlLeft => Self::ControlLeft,
            WK::ControlRight => Self::ControlRight,
            WK::Enter => Self::Enter,
            WK::SuperLeft => Self::SuperLeft,
            WK::SuperRight => Self::SuperRight,
            WK::ShiftLeft => Self::ShiftLeft,
            WK::ShiftRight => Self::ShiftRight,
            WK::Space => Self::Space,
            WK::Tab => Self::Tab,
            WK::Delete => Self::Delete,
            WK::End => Self::End,
            WK::Home => Self::Home,
            WK::Insert => Self::Insert,
            WK::PageDown => Self::PageDown,
            WK::PageUp => Self::PageUp,
            WK::ArrowDown => Self::ArrowDown,
            WK::ArrowLeft => Self::ArrowLeft,
            WK::ArrowRight => Self::ArrowRight,
            WK::ArrowUp => Self::ArrowUp,
            WK::NumLock => Self::NumLock,
            WK::Numpad0 => Self::Numpad0,
            WK::Numpad1 => Self::Numpad1,
            WK::Numpad2 => Self::Numpad2,
            WK::Numpad3 => Self::Numpad3,
            WK::Numpad4 => Self::Numpad4,
            WK::Numpad5 => Self::Numpad5,
            WK::Numpad6 => Self::Numpad6,
            WK::Numpad7 => Self::Numpad7,
            WK::Numpad8 => Self::Numpad8,
            WK::Numpad9 => Self::Numpad9,
            WK::NumpadAdd => Self::NumpadAdd,
            WK::NumpadDecimal => Self::NumpadDecimal,
            WK::NumpadDivide => Self::NumpadDivide,
            WK::NumpadEnter => Self::NumpadEnter,
            WK::NumpadMultiply => Self::NumpadMultiply,
            WK::NumpadSubtract => Self::NumpadSubtract,
            WK::Escape => Self::Escape,
            WK::PrintScreen => Self::PrintScreen,
            WK::ScrollLock => Self::ScrollLock,
            WK::Pause => Self::Pause,
            WK::F1 => Self::F1,
            WK::F2 => Self::F2,
            WK::F3 => Self::F3,
            WK::F4 => Self::F4,
            WK::F5 => Self::F5,
            WK::F6 => Self::F6,
            WK::F7 => Self::F7,
            WK::F8 => Self::F8,
            WK::F9 => Self::F9,
            WK::F10 => Self::F10,
            WK::F11 => Self::F11,
            WK::F12 => Self::F12,
            _ => Self::Unidentified,
        }
    }
}

pub mod keyboard {
    use super::{ButtonState, Entity, KeyCode, Message};

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub enum Key {
        Character(String),
        Enter,
        Tab,
        Space,
        Backspace,
        Escape,
        Delete,
        ArrowUp,
        ArrowDown,
        ArrowLeft,
        ArrowRight,
        Home,
        End,
        PageUp,
        PageDown,
        Unidentified,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct KeyboardInput {
        pub key_code: KeyCode,
        pub logical_key: Key,
        pub state: ButtonState,
        pub text: Option<String>,
        pub repeat: bool,
        pub window: Entity,
    }

    impl Message for KeyboardInput {}
}

pub mod mouse {
    use super::{ButtonState, Entity, Message, MouseButton, Vec2};

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct MouseButtonInput {
        pub button: MouseButton,
        pub state: ButtonState,
        pub window: Entity,
    }
    impl Message for MouseButtonInput {}

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct MouseMotion {
        pub delta: Vec2,
    }
    impl Message for MouseMotion {}

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum MouseScrollUnit {
        Line,
        Pixel,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct MouseWheel {
        pub unit: MouseScrollUnit,
        pub x: f32,
        pub y: f32,
        pub window: Entity,
    }
    impl Message for MouseWheel {}
}
