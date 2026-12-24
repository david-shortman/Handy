//! Turns the microphone key (F5 position on Apple keyboards) into F18.
//!
//! The mic key sends a Dictation code that macOS handles itself, so seeing it
//! takes an event tap that watches all typing. Remapped to F18 it is an
//! ordinary key: the Tauri shortcut backend can register it with
//! `RegisterEventHotKey`, which needs no permission and reports only that key.
//!
//! macOS maps only the keyboards connected at the time, so the mapping is set
//! again when one connects, e.g. a Bluetooth keyboard waking up.
//!
//! The mapping belongs to the running system, not to Handy. It is cleared when
//! Handy quits, and by macOS on restart.

use log::{info, warn};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;

const HIDUTIL: &str = "/usr/bin/hidutil";
/// Consumer usage page (0x0C), Voice Command (0xCF).
const MIC_KEY: u64 = 0xC_0000_00CF;
/// Keyboard usage page (0x07), F18 (0x6D).
const F18: u64 = 0x7_0000_006D;

/// Whether this process set the mapping, and so should clear it on exit.
static APPLIED: AtomicBool = AtomicBool::new(false);

fn hidutil(args: &[&str]) -> Result<String, String> {
    let output = Command::new(HIDUTIL)
        .args(args)
        .output()
        .map_err(|e| format!("Failed to run hidutil: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "hidutil failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Values of `key` in `hidutil property --get` output, e.g.
/// `HIDKeyboardModifierMappingSrc = 51539607759;`.
fn values(output: &str, key: &str) -> Vec<u64> {
    output
        .lines()
        .filter_map(|line| line.trim().strip_prefix(key))
        .filter_map(|rest| {
            rest.trim_start()
                .strip_prefix('=')?
                .trim()
                .trim_end_matches(';')
                .trim_matches('"')
                .parse()
                .ok()
        })
        .collect()
}

/// Setting the property replaces every existing mapping, so a mapping made by
/// the user or another app must be left alone.
fn has_foreign_mapping(output: &str) -> bool {
    values(output, "HIDKeyboardModifierMappingSrc")
        .iter()
        .any(|&src| src != MIC_KEY)
        || values(output, "HIDKeyboardModifierMappingDst")
            .iter()
            .any(|&dst| dst != F18)
}

fn ensure_only_ours() -> Result<(), String> {
    if has_foreign_mapping(&hidutil(&["property", "--get", "UserKeyMapping"])?) {
        return Err("Other key remappings are active; leaving them unchanged".into());
    }
    Ok(())
}

pub fn apply() -> Result<(), String> {
    ensure_only_ours()?;
    let mapping = format!(
        r#"{{"UserKeyMapping":[{{"HIDKeyboardModifierMappingSrc":{MIC_KEY},"HIDKeyboardModifierMappingDst":{F18}}}]}}"#
    );
    hidutil(&["property", "--set", &mapping])?;
    APPLIED.store(true, Ordering::SeqCst);
    info!("Mic key remapped to F18");
    static WATCH: Once = Once::new();
    WATCH.call_once(|| {
        std::thread::spawn(keyboards::watch);
    });
    Ok(())
}

/// Notices keyboards connecting. It sees devices, not key presses.
mod keyboards {
    use super::{apply, APPLIED};
    use log::warn;
    use std::ffi::{c_char, c_void};
    use std::sync::atomic::Ordering;
    use std::time::Duration;

    type Iterator = u32;

    #[link(name = "IOKit", kind = "framework")]
    extern "C" {
        fn IONotificationPortCreate(main_port: u32) -> *mut c_void;
        fn IONotificationPortGetRunLoopSource(port: *mut c_void) -> *mut c_void;
        fn IOServiceMatching(class: *const c_char) -> *mut c_void;
        fn IOServiceAddMatchingNotification(
            port: *mut c_void,
            kind: *const c_char,
            matching: *mut c_void,
            callback: extern "C" fn(*mut c_void, Iterator),
            context: *mut c_void,
            existing: *mut Iterator,
        ) -> i32;
        fn IOIteratorNext(iterator: Iterator) -> u32;
        fn IOObjectRelease(object: u32) -> i32;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRunLoopGetCurrent() -> *mut c_void;
        fn CFRunLoopAddSource(run_loop: *mut c_void, source: *mut c_void, mode: *const c_void);
        fn CFRunLoopRun();
        static kCFRunLoopDefaultMode: *const c_void;
    }

    /// Notifications only keep coming once the devices so far are taken.
    fn take_all(iterator: Iterator) {
        // SAFETY: each object is owned by us and released once.
        unsafe {
            loop {
                match IOIteratorNext(iterator) {
                    0 => break,
                    device => IOObjectRelease(device),
                };
            }
        }
    }

    extern "C" fn connected(_context: *mut c_void, iterator: Iterator) {
        take_all(iterator);
        if !APPLIED.load(Ordering::SeqCst) {
            return;
        }
        // One keyboard appears as several devices; let them all arrive.
        std::thread::sleep(Duration::from_secs(1));
        if let Err(e) = apply() {
            warn!("Failed to remap a newly connected keyboard: {e}");
        }
    }

    pub fn watch() {
        // SAFETY: the port and iterator live as long as this run loop, which
        // runs until Handy exits, and the matching dictionary is consumed.
        unsafe {
            let port = IONotificationPortCreate(0);
            let mut existing = 0;
            let status = IOServiceAddMatchingNotification(
                port,
                c"IOServiceFirstMatch".as_ptr(),
                IOServiceMatching(c"IOHIDEventService".as_ptr()),
                connected,
                std::ptr::null_mut(),
                &mut existing,
            );
            if status != 0 {
                return warn!("Can't watch for keyboards: {status}");
            }
            take_all(existing);
            CFRunLoopAddSource(
                CFRunLoopGetCurrent(),
                IONotificationPortGetRunLoopSource(port),
                kCFRunLoopDefaultMode,
            );
            CFRunLoopRun();
        }
    }
}

/// Clears the mapping if this process set it.
pub fn clear() {
    if !APPLIED.swap(false, Ordering::SeqCst) {
        return;
    }
    let result = ensure_only_ours()
        .and_then(|()| hidutil(&["property", "--set", r#"{"UserKeyMapping":[]}"#]));
    match result {
        Ok(_) => info!("Mic key mapping cleared"),
        Err(e) => warn!("Failed to clear the mic key mapping: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::has_foreign_mapping;

    fn entry(src: u64, dst: u64) -> String {
        format!(
            "100000cb5   UserKeyMapping   (\n        {{\n        HIDKeyboardModifierMappingDst = {dst};\n        HIDKeyboardModifierMappingSrc = {src};\n    }}\n)\n"
        )
    }

    #[test]
    fn no_mapping_is_not_foreign() {
        assert!(!has_foreign_mapping(
            "100000ba7   UserKeyMapping   (null)\n"
        ));
    }

    #[test]
    fn own_mapping_is_not_foreign() {
        assert!(!has_foreign_mapping(&entry(51539607759, 30064771181)));
    }

    #[test]
    fn other_mappings_are_foreign() {
        // Caps Lock to Escape, and the mic key to F5.
        assert!(has_foreign_mapping(&entry(30064771129, 30064771113)));
        assert!(has_foreign_mapping(&entry(51539607759, 30064771134)));
    }
}
