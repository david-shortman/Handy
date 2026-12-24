use objc2_app_kit::{NSPasteboard, NSPasteboardContentsOptions, NSPasteboardTypeString};
use objc2_foundation::{ns_string, NSString};

/// Puts a transcript on the clipboard for the user to paste. It stays on this
/// Mac (no Universal Clipboard), and clipboard managers are asked not to keep
/// it (<http://nspasteboard.org>). Never reads the clipboard.
pub fn copy(transcript: &str) -> Result<(), String> {
    let pasteboard = NSPasteboard::generalPasteboard();
    pasteboard.prepareForNewContentsWithOptions(NSPasteboardContentsOptions::CurrentHostOnly);
    // SAFETY: a constant string exported by AppKit.
    let text = unsafe { NSPasteboardTypeString };
    if !pasteboard.setString_forType(&NSString::from_str(transcript), text) {
        return Err("The clipboard did not take the transcript".into());
    }
    pasteboard.setString_forType(ns_string!(""), ns_string!("org.nspasteboard.TransientType"));
    Ok(())
}
