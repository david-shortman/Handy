//! Plays a scripted dictation into the focused field, standing in for Handy.
//! `live-ctl live|whole|lines|cancel [step ms]`. Saved transcripts go to stdout.

#[cfg(target_os = "macos")]
fn main() {
    use handy_live_input::{clipboard, restart, Backup, Dictation, Socket};
    use std::{env, thread::sleep, time::Duration};

    struct Demo;
    impl Backup for Demo {
        fn save(&mut self, transcript: &str) -> Result<(), String> {
            println!("saved: {transcript:?}");
            Ok(())
        }
        fn copy(&mut self, transcript: &str) -> Result<(), String> {
            clipboard::copy(transcript)
        }
    }

    let mode = env::args().nth(1).unwrap_or_else(|| "live".into());
    let step = Duration::from_millis(
        env::args()
            .nth(2)
            .and_then(|ms| ms.parse().ok())
            .unwrap_or(500),
    );
    let text = "The quick brown fox jumps over the lazy dog.";
    let connect = || Socket::connect("com.pais.handy.dev.inputmethod.live");
    let mut dictation = Dictation::begin(connect, restart, mode == "lines");
    if mode == "live" || mode == "cancel" {
        for (settled, changing) in [
            ("", "The quick"),
            ("", "The quick brown fax"),
            ("", "The quick brown fox"),
            ("The quick brown fox ", "jumps ovr"),
            ("The quick brown fox ", "jumps over the lazy"),
        ] {
            dictation.update(settled, changing);
            sleep(step);
        }
    }
    match mode.as_str() {
        "cancel" => dictation.cancel(),
        "lines" => println!("{:?}", dictation.finish("Line one.\nLine two.", &mut Demo)),
        _ => println!("{:?}", dictation.finish(text, &mut Demo)),
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("macOS only");
}
