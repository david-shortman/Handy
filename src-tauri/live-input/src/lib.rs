//! Puts dictated text into the focused field, live or all at once, without
//! ever losing it.
//!
//! The text goes through Handy's macOS input method. Whatever happens there,
//! [`Dictation::finish`] first saves the transcript, and puts it on the
//! clipboard unless every word is known to have been accepted by the field.

mod protocol;
mod socket;

#[cfg(target_os = "macos")]
pub mod clipboard;

pub use protocol::{EndReason, Request, Response, Status};
pub use socket::{restart, status, Socket};

/// How long a restarted input method gets to connect to the field.
const RESTART_TRIES: u32 = 20;
const RESTART_WAIT: std::time::Duration =
    std::time::Duration::from_millis(if cfg!(test) { 0 } else { 50 });

/// The connection to the input method.
pub trait Link {
    fn send(&mut self, request: &Request) -> std::io::Result<Response>;
}

/// Where a transcript is kept safe.
pub trait Backup {
    /// Stores the transcript for good, e.g. in Handy's history.
    fn save(&mut self, transcript: &str) -> Result<(), String>;
    /// Puts the transcript on the clipboard.
    fn copy(&mut self, transcript: &str) -> Result<(), String>;
}

/// Why the text did not all reach the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// The input method is not running, or stopped answering.
    Unavailable,
    /// No text field was active when dictation started.
    NoField,
    /// The input method is busy with another dictation.
    Busy,
    Ended(EndReason),
    /// The final transcript differs from words already inserted.
    Changed,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Every word went into the field. The clipboard was not touched.
    Inserted,
    /// The whole transcript is on the clipboard.
    Copied(Problem),
    /// Not inserted and not copied; only the saved copy exists.
    SavedOnly(Problem, String),
    /// Nothing worked. The caller still owns the transcript.
    Failed(Problem, String),
}

/// One dictation, from key press to final transcript.
pub struct Dictation<L: Link> {
    link: Option<L>,
    /// Settled text the field has accepted.
    inserted: String,
    problem: Option<Problem>,
}

impl<L: Link> Dictation<L> {
    /// Attaches to the focused field. If the input method is not answering,
    /// calls `restart` and tries again, which can take over a second: start
    /// recording first. A problem here does not stop the dictation; its
    /// transcript is then saved and copied.
    pub fn begin(
        mut connect: impl FnMut() -> std::io::Result<L>,
        restart: impl FnOnce(),
        allow_line_breaks: bool,
    ) -> Self {
        let mut dictation = Self::attach(connect(), allow_line_breaks);
        if dictation.problem == Some(Problem::Unavailable) {
            restart();
            for _ in 0..RESTART_TRIES {
                std::thread::sleep(RESTART_WAIT);
                dictation = Self::attach(connect(), allow_line_breaks);
                if dictation.problem != Some(Problem::Unavailable) {
                    break;
                }
            }
        }
        dictation
    }

    fn attach(link: std::io::Result<L>, allow_line_breaks: bool) -> Self {
        let mut dictation = Self {
            link: link.ok(),
            inserted: String::new(),
            problem: None,
        };
        dictation.send(&Request::Begin { allow_line_breaks });
        dictation
    }

    /// Set once text can no longer reach the field, so the caller can tell the
    /// user while they are still speaking.
    pub fn problem(&self) -> Option<Problem> {
        self.problem
    }

    /// Shows the transcript so far: all `settled` text, then the `changing`
    /// words after it.
    pub fn update(&mut self, settled: &str, changing: &str) {
        if self.problem.is_some() {
            return;
        }
        let Some(new) = settled.strip_prefix(self.inserted.as_str()) else {
            // Inserted text is never rewritten.
            return self.stop(Problem::Changed);
        };
        if self.send(&Request::Update {
            settled: new,
            changing,
        }) {
            self.inserted = settled.to_owned();
        }
    }

    /// Saves the transcript, then inserts what is missing. Copies it to the
    /// clipboard if any of it may not have arrived.
    pub fn finish(mut self, transcript: &str, backup: &mut impl Backup) -> Outcome {
        let saved = backup.save(transcript);
        self.update(transcript, "");
        if self.problem.is_none() {
            // Everything was accepted already, so its result does not matter.
            if let Some(link) = &mut self.link {
                let _ = link.send(&Request::End);
            }
        }
        let Some(problem) = self.problem else {
            return Outcome::Inserted;
        };
        match (backup.copy(transcript), saved) {
            (Ok(()), _) => Outcome::Copied(problem),
            (Err(copy), Ok(())) => Outcome::SavedOnly(problem, copy),
            (Err(copy), Err(save)) => Outcome::Failed(problem, format!("{save}; {copy}")),
        }
    }

    /// Drops the words still changing. Settled words stay in the field.
    pub fn cancel(mut self) {
        if self.problem.is_none() {
            self.send(&Request::Cancel);
        }
    }

    fn stop(&mut self, problem: Problem) {
        self.problem = Some(problem);
        // Hanging up makes the input method keep the words on screen.
        self.link = None;
    }

    /// Whether the field accepted the request.
    fn send(&mut self, request: &Request) -> bool {
        let problem = match self.link.as_mut().map(|link| link.send(request)) {
            None | Some(Err(_)) => Problem::Unavailable,
            Some(Ok(response)) => match (response.status, response.reason) {
                (Status::Active, _) => return true,
                (Status::Ended, Some(reason)) => Problem::Ended(reason),
                (Status::Ended, None) | (Status::Starting, _) => Problem::Unavailable,
                (Status::NoField, _) => Problem::NoField,
                (Status::Busy, _) => Problem::Busy,
            },
        };
        self.stop(problem);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, io, rc::Rc};

    /// Accepts requests until `fail_at`, and records them with the backup's
    /// steps so their order can be checked.
    struct Fake {
        log: Rc<RefCell<Vec<String>>>,
        fail_at: usize,
        failure: fn() -> io::Result<Response>,
        sent: usize,
    }
    impl Link for Fake {
        fn send(&mut self, request: &Request) -> io::Result<Response> {
            self.log
                .borrow_mut()
                .push(serde_json::to_string(request).unwrap());
            self.sent += 1;
            if self.sent > self.fail_at {
                return (self.failure)();
            }
            Ok(response(Status::Active, None))
        }
    }
    struct Store {
        log: Rc<RefCell<Vec<String>>>,
        save: Result<(), String>,
        copy: Result<(), String>,
    }
    impl Backup for Store {
        fn save(&mut self, transcript: &str) -> Result<(), String> {
            self.log.borrow_mut().push(format!("save {transcript}"));
            self.save.clone()
        }
        fn copy(&mut self, transcript: &str) -> Result<(), String> {
            self.log.borrow_mut().push(format!("copy {transcript}"));
            self.copy.clone()
        }
    }
    fn response(status: Status, reason: Option<EndReason>) -> Response {
        Response {
            status,
            reason,
            app: None,
        }
    }
    fn setup(
        fail_at: usize,
        failure: fn() -> io::Result<Response>,
    ) -> (Dictation<Fake>, Store, Rc<RefCell<Vec<String>>>) {
        let log = Rc::new(RefCell::new(Vec::new()));
        let fake = Fake {
            log: log.clone(),
            fail_at,
            failure,
            sent: 0,
        };
        let store = Store {
            log: log.clone(),
            save: Ok(()),
            copy: Ok(()),
        };
        (Dictation::attach(Ok(fake), false), store, log)
    }
    fn dead() -> io::Result<Response> {
        Err(io::ErrorKind::BrokenPipe.into())
    }
    fn focus() -> io::Result<Response> {
        Ok(response(Status::Ended, Some(EndReason::Focus)))
    }

    #[test]
    fn live_text_is_saved_before_the_rest_is_inserted() {
        let (mut d, mut store, log) = setup(99, dead);
        d.update("", "helo");
        d.update("hello ", "wor");
        assert_eq!(d.finish("hello world", &mut store), Outcome::Inserted);
        assert_eq!(
            *log.borrow(),
            [
                r#"{"op":"begin","allowLineBreaks":false}"#,
                r#"{"op":"update","settled":"","changing":"helo"}"#,
                r#"{"op":"update","settled":"hello ","changing":"wor"}"#,
                "save hello world",
                r#"{"op":"update","settled":"world","changing":""}"#,
                r#"{"op":"end"}"#,
            ]
        );
    }

    #[test]
    fn losing_focus_copies_the_whole_transcript() {
        let (mut d, mut store, log) = setup(2, focus);
        d.update("one ", "");
        d.update("one two ", "");
        assert_eq!(d.problem(), Some(Problem::Ended(EndReason::Focus)));
        d.update("one two three", "");
        assert_eq!(
            d.finish("one two three", &mut store),
            Outcome::Copied(Problem::Ended(EndReason::Focus))
        );
        assert_eq!(log.borrow().last().unwrap(), "copy one two three");
        assert_eq!(
            log.borrow().iter().filter(|l| l.contains("op")).count(),
            3 + 1
        );
    }

    #[test]
    fn input_method_missing_or_dying_copies() {
        let (_, mut store, _) = setup(99, dead);
        let d = Dictation::<Fake>::attach(Err(io::ErrorKind::NotFound.into()), false);
        assert_eq!(
            d.finish("text", &mut store),
            Outcome::Copied(Problem::Unavailable)
        );
        for step in 1..3 {
            let (mut d, mut store, _) = setup(step, dead);
            d.update("a ", "b");
            assert_eq!(
                d.finish("a b", &mut store),
                Outcome::Copied(Problem::Unavailable)
            );
        }
    }

    #[test]
    fn a_crashed_input_method_is_restarted_once() {
        let (restarts, mut tries) = (RefCell::new(0), 0);
        let d = Dictation::begin(
            || {
                tries += 1;
                // Not running, then up but not connected to a field, then ready.
                match tries {
                    1 | 2 => Err(io::ErrorKind::NotFound.into()),
                    _ => Ok(Fake {
                        log: Rc::default(),
                        fail_at: if tries == 3 { 0 } else { 99 },
                        failure: || Ok(response(Status::Starting, None)),
                        sent: 0,
                    }),
                }
            },
            || *restarts.borrow_mut() += 1,
            false,
        );
        assert_eq!((d.problem(), *restarts.borrow(), tries), (None, 1, 4));
    }

    #[test]
    fn no_text_field_does_not_restart_anything() {
        let d = Dictation::begin(
            || {
                Ok(Fake {
                    log: Rc::default(),
                    fail_at: 0,
                    failure: || Ok(response(Status::NoField, None)),
                    sent: 0,
                })
            },
            || panic!("restarted"),
            false,
        );
        assert_eq!(d.problem(), Some(Problem::NoField));
    }

    #[test]
    fn a_final_transcript_that_rewrites_inserted_words_is_copied() {
        let (mut d, mut store, _) = setup(99, dead);
        d.update("their ", "");
        assert_eq!(
            d.finish("there it is", &mut store),
            Outcome::Copied(Problem::Changed)
        );
    }

    #[test]
    fn a_failed_copy_is_reported() {
        let (d, mut store, _) = setup(0, dead);
        store.copy = Err("no clipboard".into());
        assert_eq!(
            d.finish("x", &mut store),
            Outcome::SavedOnly(Problem::Unavailable, "no clipboard".into())
        );
        let (d, mut store, _) = setup(0, dead);
        (store.copy, store.save) = (Err("no clipboard".into()), Err("disk full".into()));
        assert_eq!(
            d.finish("x", &mut store),
            Outcome::Failed(Problem::Unavailable, "disk full; no clipboard".into())
        );
    }

    #[test]
    fn a_failed_save_still_inserts() {
        let (d, mut store, _) = setup(99, dead);
        store.save = Err("disk full".into());
        assert_eq!(d.finish("x", &mut store), Outcome::Inserted);
    }

    #[test]
    fn reads_the_input_methods_replies() {
        let reply: Response = serde_json::from_str(r#"{"status":"noField"}"#).unwrap();
        assert_eq!(reply, response(Status::NoField, None));
        let reply: Response =
            serde_json::from_str(r#"{"status":"ended","reason":"secure"}"#).unwrap();
        assert_eq!(reply, response(Status::Ended, Some(EndReason::Secure)));
    }
}
