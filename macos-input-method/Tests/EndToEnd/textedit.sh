#!/bin/zsh
# Drives the installed input method in TextEdit. Takes focus while it runs.
zmodload zsh/datetime
cd "${0:a:h}/../.."
CTL=../src-tauri/live-input/target/release/live-ctl
DOC=$(mktemp -d)/live.txt; echo -n > $DOC
WANT="The quick brown fox jumps over the lazy dog."
text() { osascript -e 'tell application "TextEdit" to get text of document "live.txt"' }
# TextEdit refuses to set its text while words are still marked, so go to the
# front first and try again.
reset() {
  open -a TextEdit; sleep 0.5
  for i in 1 2 3; do osascript -e 'tell application "TextEdit" to set text of document "live.txt" to ""' >/dev/null 2>&1 && break; sleep 0.5; done
  [[ -z "$(text)" ]] || echo "FAIL could not clear TextEdit"
}
check() { [[ "$2" == "$3" ]] && echo "PASS $1" || { echo "FAIL $1"; echo "  want: $2"; echo "  got:  $3" } }
SAVED=$(pbpaste); MARK="clipboard-untouched"
open -a TextEdit $DOC; sleep 2

reset; print -n $MARK | pbcopy
OUT=$($CTL live 200 | tail -1); check "live: outcome" Inserted "$OUT"; check "live: text" "$WANT" "$(text)"
check "live: clipboard untouched" $MARK "$(pbpaste)"
reset; OUT=$($CTL whole | tail -1); check "whole: outcome" Inserted "$OUT"; check "whole: text" "$WANT" "$(text)"
reset; $CTL lines >/dev/null; check "lines allowed" $'Line one.\nLine two.' "$(text)"
reset; $CTL cancel 200 >/dev/null; check "cancel keeps settled words" "The quick brown fox " "$(text)"

reset; $CTL live 400 > $DOC.out & sleep 1.4; open -a Finder; wait $!
check "focus lost: outcome" "Copied(Ended(Focus))" "$(tail -1 $DOC.out)"; check "focus lost: clipboard" "$WANT" "$(pbpaste)"
echo "  TextEdit kept: $(text)"

reset; print -n $MARK | pbcopy; $CTL live 400 > $DOC.out & sleep 1.4; pkill -9 -x HandyInput; wait $!
check "crash: outcome" "Copied(Unavailable)" "$(tail -1 $DOC.out)"; check "crash: clipboard" "$WANT" "$(pbpaste)"
echo "  TextEdit kept: $(text)"
reset
for n in 1 2 3; do
  pkill -9 -x HandyInput; sleep 0.3
  START=$EPOCHREALTIME; OUT=$($CTL whole | tail -1)
  check "recovers from crash $n in the same field ($(printf %.1f $((EPOCHREALTIME - START)))s)" Inserted "$OUT"
done

osascript -e 'tell application "TextEdit" to close document "live.txt" saving no' >/dev/null
print -rn -- "$SAVED" | pbcopy; rm -rf ${DOC:h}
