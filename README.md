# ⌨️ retype

A typing trainer for the terminal that takes its text from your own code. Point it at a folder, and it cuts the functions and types of each file into challenges, with syntax colour. It also has the classic tests: timed, a count of words, a quote, and zen.

![retype demo](doc/demo.gif)

## Install

On macOS, with Homebrew:

```sh
brew install gf6599/tap/retype
```

Each [release](https://github.com/GF6599/retype/releases) also carries archives for macOS and Linux, on Intel and ARM. The Linux binaries are static, so they run on any distribution.

From a clone, with the current stable Rust toolchain:

```sh
cargo install --path . --locked
```

## Usage

```sh
retype                  # the menu, with the code of the current folder
retype ~/code/project   # the code of that folder, or of one file
retype --langs rust,py  # only these languages
retype --time 60        # start a 60 second test over common words
retype --list           # print the files that give challenges, then stop
```

`retype --help` lists every flag. The bar at the bottom of each screen names its keys:

| Screen | Keys |
|---|---|
| Menu | `j` / `k` pick a test, `h` / `l` change its length, `Enter` start, `s` history, `q` quit |
| Typing | `Tab` next challenge, `Esc` pause, `Ctrl+R` start again, `Ctrl+C` quit. In zen, `Tab` ends the test |
| Result | `Tab` or `Enter` next, `r` start again, `m` menu, `q` quit |
| History | `j` / `k` scroll, `Esc` menu, `q` quit |

### How code becomes a challenge

retype walks the folder with the rules of `.gitignore`, with or without a git repository. It skips hidden files and folders, so a `.env` file never shows on the screen. It also skips lock files, minified files, binary files and files over 256 KiB. Add a `.retypeignore` file, with the same pattern syntax as `.gitignore`, to leave out more, such as vendored code.

For Rust, TypeScript, JavaScript, Python and Go, a tree-sitter grammar cuts each file into whole items: a function, a type, or a class, with the comments inside it. A Rust item also keeps its attributes. Any other text file gives windows of a few paragraphs. A challenge keeps its line breaks. After `Enter` the cursor skips the indentation, so you type only the code.

### What the score means

A word is five characters, as in every typing test. `wpm` counts the characters you typed correctly, and `raw` counts every key. A key you get wrong stays an error in `accuracy` after you correct it. `consistency` is high when your speed stays the same from second to second. The result chart shows the speed of each second and marks a second with an error under its bar.

### History

Each finished test of at least one second goes to `$XDG_DATA_HOME/retype/history.jsonl`, or to `~/.local/share/retype/history.jsonl`, one JSON line per test. The history screen shows your trend, your personal best for each test, and your speed in each language. `retype --export` prints the file.

## Development

```sh
just          # list every recipe
just tools    # install cargo-deny once, at the version the gate uses
just check    # the quality gate: clippy, the tests, cargo deny, then a format check
just demo     # record doc/demo.gif with vhs
```

## License

MIT. The word list comes from SCOWL by Kevin Atkinson, under the notice in `content/SCOWL-COPYRIGHT`. The quotes come from public domain books of Project Gutenberg. `content/SOURCES.md` names each source.
