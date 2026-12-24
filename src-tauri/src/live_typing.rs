//! Types a dictation into the focused text field through Handy's macOS input
//! method (`macos-input-method`), without watching the keyboard or controlling
//! other apps.
//!
//! While the user speaks, the whole live transcript is shown as provisional
//! text. The finished transcript then replaces it in one step, so word
//! corrections and filler removal can still change any of it. Text that can't
//! be typed is put on the clipboard.

use crate::input::EnigoState;
use crate::managers::audio::AudioRecordingManager;
use crate::settings::{get_settings, AppSettings, ClipboardHandling, OverlayStyle};
use crate::{clipboard, utils};
use handy_live_input::{Backup, Dictation, Outcome, Problem, Socket};
use log::{debug, info, warn};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tauri::{AppHandle, Manager};

const INPUT_METHOD: &str = "com.pais.handy.dev.inputmethod.live";

/// What became of a finished transcript.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    Typed,
    /// Typing it failed, so it's on the clipboard.
    Copied,
}

enum Command {
    Show(String),
    Finish {
        transcript: String,
        saved: bool,
        /// `None` when the usual paste should be used instead.
        reply: Sender<Option<Outcome>>,
    },
    Cancel,
}

/// One dictation's hold on a text field. The slow part (another app taking
/// text) runs on its own thread. Dropping it leaves the words already shown.
pub struct Typing {
    commands: Sender<Command>,
    reaches_field: Arc<AtomicBool>,
}

/// The dictation being spoken, if it is typed live.
#[derive(Default)]
pub struct LiveTyping(Mutex<Option<Typing>>);

fn current(app: &AppHandle) -> MutexGuard<'_, Option<Typing>> {
    app.state::<LiveTyping>()
        .inner()
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// Whether to type at all. The input method can't press Return for
/// auto-submit, and the other paste methods are a different choice.
fn is_on(settings: &AppSettings) -> bool {
    settings.live_typing && !settings.auto_submit && clipboard::sends_keys(settings.paste_method)
}

/// Takes hold of the focused field for a dictation that streams. Returns
/// whether live typing is on; finding the field happens in the background.
pub fn start(app: &AppHandle) -> bool {
    let on = is_on(&get_settings(app));
    *current(app) = on.then(|| Typing::open(app, true));
    on
}

/// Shows the transcript so far. Never waits.
pub fn show(app: &AppHandle, transcript: String) {
    if let Some(typing) = &*current(app) {
        let _ = typing.commands.send(Command::Show(transcript));
    }
}

/// Whether live words are reaching the field.
pub fn is_typing(app: &AppHandle) -> bool {
    current(app)
        .as_ref()
        .is_some_and(|typing| typing.reaches_field.load(Ordering::Acquire))
}

/// Removes the provisional words, for a dictation the user cancelled or that
/// turned out empty.
pub fn cancel(app: &AppHandle) {
    if let Some(typing) = take(app) {
        typing.cancel();
    }
}

/// Lets go of the field, leaving any words shown: they may be all there is.
pub fn release(app: &AppHandle) {
    take(app);
}

/// Hands over the live dictation so its transcript can be delivered.
pub fn take(app: &AppHandle) -> Option<Typing> {
    current(app).take()
}

/// Delivers a finished transcript: typed over the live words, or typed at the
/// cursor when there were none. Pastes the usual way when typing is off or the
/// input method isn't running. Call from a worker thread.
pub fn deliver(
    app: &AppHandle,
    typing: Option<Typing>,
    transcript: String,
    saved: bool,
) -> Result<Delivery, String> {
    let settings = get_settings(app);
    if typing.is_none() && !is_on(&settings) {
        return utils::paste(transcript, app.clone()).map(|_| Delivery::Typed);
    }
    let typing = typing.unwrap_or_else(|| Typing::open(app, false));
    let text = if settings.append_trailing_space {
        format!("{transcript} ")
    } else {
        transcript.clone()
    };
    let (reply, outcome) = mpsc::channel();
    let _ = typing.commands.send(Command::Finish {
        transcript: text,
        saved,
        reply,
    });
    match outcome.recv() {
        Ok(Some(Outcome::Inserted)) => {
            if settings.clipboard_handling == ClipboardHandling::CopyToClipboard {
                clipboard::write_text_to_clipboard(app, &transcript)?;
            }
            Ok(Delivery::Typed)
        }
        Ok(None) | Err(_) => {
            warn!("Handy's input method isn't available; pasting instead");
            utils::paste(transcript, app.clone()).map(|_| Delivery::Typed)
        }
        Ok(Some(Outcome::Copied(problem))) => {
            info!("The transcript was copied instead of typed: {problem:?}");
            Ok(Delivery::Copied)
        }
        Ok(Some(Outcome::SavedOnly(problem, e) | Outcome::Failed(problem, e))) => {
            Err(format!("Not typed ({problem:?}) and not copied: {e}"))
        }
    }
}

/// Turns the input method on if the user has allowed it.
pub fn prepare() -> Result<(), String> {
    match handy_live_input::status().as_deref() {
        Some("selected") => Ok(()),
        Some("enabled") => {
            handy_live_input::restart();
            Ok(())
        }
        _ => Err("Handy's input method isn't installed or allowed on this Mac yet".into()),
    }
}

impl Typing {
    fn open(app: &AppHandle, live: bool) -> Self {
        let (commands, receiver) = mpsc::channel();
        let reaches_field = Arc::new(AtomicBool::new(true));
        let worker = Worker {
            app: app.clone(),
            reaches_field: Arc::clone(&reaches_field),
            live,
        };
        if let Err(e) = std::thread::Builder::new()
            .name("live-typing".into())
            .spawn(move || worker.run(receiver))
        {
            // Its receiver is gone, so `deliver` pastes instead.
            warn!("Failed to start live typing: {e}");
        }
        Self {
            commands,
            reaches_field,
        }
    }

    pub fn cancel(self) {
        let _ = self.commands.send(Command::Cancel);
    }
}

struct Worker {
    app: AppHandle,
    reaches_field: Arc<AtomicBool>,
    live: bool,
}

impl Worker {
    fn attach() -> Dictation<Socket> {
        Dictation::begin(
            || Socket::connect(INPUT_METHOD),
            handy_live_input::restart,
            false,
        )
    }

    fn run(self, commands: Receiver<Command>) {
        let mut dictation = Self::attach();
        // Pasting would repeat words already in the field, and does nothing
        // visible without permission to press keys.
        let can_paste = dictation.problem() == Some(Problem::Unavailable)
            && self.app.try_state::<EnigoState>().is_some();
        self.check(&dictation);
        let mut next = commands.recv().ok();
        while let Some(command) = next.take() {
            match command {
                Command::Show(mut transcript) => {
                    // Only the newest text matters if the app is slow.
                    while let Ok(later) = commands.try_recv() {
                        match later {
                            Command::Show(newer) => transcript = newer,
                            other => {
                                next = Some(other);
                                break;
                            }
                        }
                    }
                    dictation.update("", transcript.trim_start());
                    self.check(&dictation);
                }
                Command::Finish {
                    transcript,
                    saved,
                    reply,
                } => {
                    // With no field at the start, use one chosen since.
                    if dictation.problem() == Some(Problem::NoField) {
                        dictation = Self::attach();
                    }
                    let outcome = (!can_paste)
                        .then(|| dictation.finish(&transcript, &mut Clipboard { saved }));
                    let _ = reply.send(outcome);
                    return;
                }
                Command::Cancel => return dictation.cancel(),
            }
            if next.is_none() {
                next = commands.recv().ok();
            }
        }
    }

    /// Notes when live words stop reaching the field, and shows them in
    /// Handy's own panel from then on.
    fn check(&self, dictation: &Dictation<Socket>) {
        let Some(problem) = dictation.problem() else {
            return;
        };
        if !self.reaches_field.swap(false, Ordering::AcqRel) || !self.live {
            return;
        }
        debug!("Live words can't be typed: {problem:?}");
        let recording = self
            .app
            .state::<Arc<AudioRecordingManager>>()
            .is_recording();
        if recording && get_settings(&self.app).overlay_style == OverlayStyle::Live {
            utils::show_streaming_overlay(&self.app);
        }
    }
}

struct Clipboard {
    /// The history entry is written before the transcript is delivered.
    saved: bool,
}

impl Backup for Clipboard {
    fn save(&mut self, _transcript: &str) -> Result<(), String> {
        if self.saved {
            Ok(())
        } else {
            Err("not in history".into())
        }
    }
    fn copy(&mut self, transcript: &str) -> Result<(), String> {
        handy_live_input::clipboard::copy(transcript)
    }
}
