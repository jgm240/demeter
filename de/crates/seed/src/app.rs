//! Events and the `App` trait every cultivarOS app implements.
use crate::canvas::Canvas;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Backspace,
    Enter,
    Left,
    Right,
    Up,
    Down,
    Escape,
    Tab,
}

/// Commands hosts send for keyboard shortcuts (Cmd on macOS, Ctrl on Linux), so apps never
/// need to know which modifier key was used.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shortcut {
    Copy,
    Cut,
    Paste,
    SelectAll,
    Save,
    CloseWindow,
    NextWindow,
    PrevWindow,
    Launcher,
    Screenshot,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Move(i32, i32),
    Down(i32, i32),
    Up(i32, i32),
    Char(char),
    Key(Key),
    /// Scroll at (x, y) by `lines`; positive scrolls down (towards later content).
    Scroll(i32, i32, i32),
    Shortcut(Shortcut),
}

/// Things an app can ask the desktop to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    OpenFile(std::path::PathBuf),
}

/// An app draws into a canvas of `size()` and reacts to events whose pointer coordinates
/// are relative to that canvas.
pub trait App {
    fn title(&self) -> String;
    fn size(&self) -> (u32, u32);
    fn draw(&mut self, c: &mut Canvas);
    fn event(&mut self, e: &Event);
    /// Polled by the desktop after each event.
    fn take_request(&mut self) -> Option<Request> {
        None
    }
}
