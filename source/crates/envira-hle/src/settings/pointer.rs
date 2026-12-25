//! Settings menu pointer messages (v0.8.0 new-UI F10 mouse support).
//! The Envira overlay/menu UI is the 0.7.x keyboard/pad menu, so the menu
//! owns no pointer and passes mouse messages through.
use windows_sys::Win32::Foundation::HWND;

pub(crate) fn foreground() -> Option<HWND> {
    None
}

pub(crate) fn cancel() {}

pub(crate) fn window_message(_hwnd: HWND, _message: u32, _wparam: usize, _lparam: isize) {}
