//! Live typing needs macOS; elsewhere every transcript is pasted.

use tauri::AppHandle;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    Typed,
    Blocked,
}

pub struct Typing;

impl Typing {
    pub fn cancel(self) {}
}

pub fn start(_app: &AppHandle) -> bool {
    false
}
pub fn show(_app: &AppHandle, _transcript: String) {}
pub fn is_typing(_app: &AppHandle) -> bool {
    false
}
pub fn cancel(_app: &AppHandle) {}
pub fn release(_app: &AppHandle) {}
pub fn take(_app: &AppHandle) -> Option<Typing> {
    None
}

pub fn deliver(
    app: &AppHandle,
    _typing: Option<Typing>,
    transcript: String,
    _saved: bool,
) -> Result<Delivery, String> {
    crate::utils::paste(transcript, app.clone()).map(|outcome| match outcome {
        crate::utils::PasteOutcome::Pasted => Delivery::Typed,
        crate::utils::PasteOutcome::Blocked => Delivery::Blocked,
    })
}
