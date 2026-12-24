# Handy input method (macOS prototype)

Puts dictated text into the focused text field, live or all at once, without
Accessibility or System & App Protection Override. Apple's own Dictation is the
same kind of input method (`InputMethodType` = `palette`).

- Words still changing are shown as marked (provisional) text. The finished
  transcript replaces them.
- It stops when another app or field becomes active, the user edits the field,
  or a password field is active. Handy then puts the transcript on the clipboard.
- Line breaks become spaces unless the caller asks for them, and always in
  terminals.

## What it can see

It inserts text, asks which app a field belongs to, and checks the length of its
own marked text. It has no key handling, never reads what is in a field, and
makes no network connections. See `Sources/HandyInput/InputController.swift`.

macOS still warns that an input source can access what you type. It shows that
for every third-party one.

## Who can use it

Handy talks to it over a Unix socket in the user's Library folder. Callers must
be signed by the same team as the input method (`Sources/HandyInput/Caller.swift`),
so an ad-hoc build refuses everyone.

## Try it

```bash
./build.sh                                  # needs a signing certificate
cp -R build/HandyInput.app ~/Library/Input\ Methods/
build/enable-input                          # macOS asks once; log out and in if it doesn't
```

Handy must be signed with the same certificate. Then turn on Advanced >
Experimental > Type Into the Text Field.

Tests: `swift test`. The scripts in `Tests/EndToEnd` drive real apps and take
focus while they run.

## Known gaps

- Handy doesn't install, update or remove it yet.
- Safari accepted text in some runs and refused it in others.
- Bundle IDs are for a development build.
