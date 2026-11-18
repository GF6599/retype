# retype demo, recorded with vhs (https://github.com/charmbracelet/vhs)
# Usage: just demo
# doc/demo holds one function, so each recording types the same challenge. A
# throwaway data folder keeps the demo test out of the real history.

Output doc/demo.gif

Set FontSize 14
Set Width 1300
Set Height 700
Set Theme "Rose Pine"
Set Framerate 10
Set TypingSpeed 90ms

Hide
Type "export XDG_DATA_HOME=$(mktemp -d) && clear && ./target/release/retype doc/demo"
Enter
Sleep 1500ms
Show

# The menu, then the code test
Sleep 2000ms
Enter
Sleep 1500ms

# The cursor skips the indentation after each Enter
Type "pub fn greet(name: &str) -> String {"
Enter
Type "let trimed"
Sleep 600ms
Backspace 2
Type "med = name.trim();"
Enter
Type `format!("Hello, {trimmed}!")`
Enter
Type "}"
Sleep 3500ms

# Back to the menu, pick a longer timed test, then the history
Type "m"
Sleep 1200ms
Type "j"
Sleep 600ms
Type "l"
Sleep 1200ms
Type "s"
Sleep 3000ms
Escape
Sleep 600ms
Type "q"
Sleep 300ms
