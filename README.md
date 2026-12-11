# `snip`

[![CI](https://github.com/7bryan/snip/actions/workflows/ci.yml/badge.svg)](https://github.com/7bryan/snip/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/7bryan/snip)](https://github.com/7bryan/snip/releases/latest)
[![License: MIT](https://img.shields.io/github/license/7bryan/snip)](LICENSE)
![Platform](https://img.shields.io/badge/platform-Windows-0078D6?logo=windows&logoColor=white)
[![Downloads](https://img.shields.io/github/downloads/7bryan/snip/total)](https://github.com/7bryan/snip/releases)

A fast, keyboard-driven terminal snippet manager and command launcher built in Rust. Save your most-used `git`, `docker`, `ffmpeg`, and PowerShell commands in a plain TOML file, search them live as you type, fill in `{{placeholders}}`, and copy or run them straight away.

**Demo:** fuzzy search, `{{placeholders}}`, copy or run.

https://github.com/user-attachments/assets/cf125c91-6257-4beb-a286-bd18802050af

---

## Features

- **Fuzzy Search:** Filter snippets as you type by title, tag, or command. Abbreviations work (`dkr` finds "Docker Prune"), words can be in any order, and matched letters are underlined. Case-insensitive.
- **Split-Pane TUI:** Snippet list on the left, full preview (command, description, required variables) on the right.
- **Dynamic Placeholders:** Use `{{variable}}` syntax (e.g. `taskkill /PID {{pid}} /F`) and get prompted for each value before the command is copied or run.
- **Clipboard & Direct Execution:** Press `Enter` to copy to the clipboard, or `Ctrl+X` to run the command in PowerShell.
- **In-App Add & Delete:** Create and remove snippets without leaving the TUI (delete asks for confirmation).
- **Human-Readable Storage:** Everything lives in one `snippets.toml` file. Edit it in any editor or sync it via Git.
- **Zero-Config Setup:** The config folder and a set of starter snippets are created on first launch.

---

## Prerequisites (Windows)

1. **Rust toolchain:** install via [rustup.rs](https://rustup.rs/).
2. **Terminal (recommended):** [Windows Terminal](https://aka.ms/terminal) for 24-bit colors and clean Unicode borders. The legacy `conhost.exe` also works.

---

## Installation

### Option 1: Prebuilt binary (Windows, no Rust needed)

1. Download `snip-v0.2.0-windows-x64.zip` from the [latest release](https://github.com/7bryan/snip/releases/latest).
2. Unzip it and put `snip.exe` in a folder that is on your `PATH`.
3. Run `snip` from any terminal.

> Windows SmartScreen may warn about an unrecognized app, because the binary isn't code-signed. Choose **More info → Run anyway**, or build from source below.

### Option 2: Build from source

Clone the repository and install the binary into your Cargo bin folder (`%USERPROFILE%\.cargo\bin`, which rustup adds to your `PATH`):

```powershell
git clone https://github.com/7bryan/snip.git
cd snip
cargo install --path .
```

To update after pulling or changing the code, reinstall:

```powershell
cargo install --path . --force
```

> On Windows the install fails if `snip.exe` is still running (the file is locked). Close any open `snip` sessions first.

---

## Usage

Run `snip` from any terminal to open the interactive TUI.

### CLI commands

| Command                 | Description                                                      |
| ----------------------- | ---------------------------------------------------------------- |
| `snip`                  | Launch the interactive TUI                                       |
| `snip list`             | Print all saved snippets                                         |
| `snip list --tag <TAG>` | Print only snippets with the given tag                           |
| `snip edit`             | Open `snippets.toml` in `%EDITOR%` (falls back to `notepad.exe`) |
| `snip path`             | Print the path to `snippets.toml`                                |
| `snip --help`           | Show help (also `snip help <command>`)                           |
| `snip --version`        | Print the version                                                |

### TUI keybindings

| Key                              | Action                                                       |
| -------------------------------- | ------------------------------------------------------------ |
| _Type anything_                  | Fuzzy-search snippets                                        |
| `↑` / `↓` or `Ctrl+P` / `Ctrl+N` | Move the selection (wraps around)                            |
| `Enter`                          | Copy the selected command to the clipboard and exit          |
| `Ctrl+X`                         | Run the selected command in PowerShell and exit              |
| `Ctrl+A`                         | Open the "Add Snippet" form                                  |
| `Ctrl+D`                         | Delete the selected snippet (asks `[y/N]` first)             |
| `Esc` / `Ctrl+C`                 | Quit without doing anything (close the popup if one is open) |

### Search

Type to filter. Results are ranked best first, and an empty search box shows your original order.

| You type                         | What happens                                                            |
| -------------------------------- | ----------------------------------------------------------------------- |
| `dkr`                            | Fuzzy: letters in order, gaps allowed. Finds "**D**oc**k**e**r** prune" |
| `docker prune` or `prune docker` | Each word is matched separately, in any order                           |
| `venv`                           | An exact word match ranks above a scattered fuzzy match                 |
| `{{` or `--soft`                 | Special characters are matched literally                                |

Each word must match inside a single field (title, tags, or command). Exact word matches rank highest, then title matches count more than tag matches, which count more than command matches. Matched letters in the title are underlined. Matching is powered by [nucleo-matcher](https://crates.io/crates/nucleo-matcher), the matcher used by the Helix editor.

### Placeholders

If a command contains `{{variables}}`, a popup asks for each value in order. Press `Enter` to confirm each one; the last `Enter` copies or runs the resolved command. `Esc` cancels. Values can't be empty.

```text
taskkill /PID {{pid}} /F      ->  prompts for "pid"
```

### Adding a snippet

Press `Ctrl+A`, then fill in the four fields (title, command, description, tags). `Enter` moves to the next field, and `Enter` on the last field saves. Tags are comma-separated. `Esc` cancels. Title and command are required; an error appears at the bottom if you leave them empty

---

## Configuration

Snippets are stored at:

```text
%APPDATA%\snip\snippets.toml
```

(Run `snip path` to print the exact location.) You can edit the file by hand:

```toml
[[snippets]]
title = "Git log pretty"
command = "git log --oneline --graph -n {{count}}"
description = "Compact commit graph."
tags = ["git"]
```

`title` and `command` are required. `description` and `tags` are optional. If the TOML is invalid, `snip` exits with an error naming the file.

Reinstalling `snip` never touches your snippets, since the config is separate from the binary.

### Starter snippets

On first launch these are created for you:

- Find process using a port (Windows)
- Force kill process by PID
- Git undo last commit (keep staged)
- Docker prune unused data

---

## Development

```powershell
cargo run                      # run the TUI from source
cargo run -- list --tag git    # pass CLI args after --
cargo check                    # check for compile errors without building

# CI checks
cargo test                     # run the unit tests
cargo fmt --all                # format code (CI runs `cargo fmt --all --check`)
cargo clippy --all-targets -- -D warnings  # lint and treat warnings as errors
```

### Project structure

```text
src/
├── main.rs      # CLI parsing (clap), terminal lifecycle, event loop
├── model.rs     # Snippet struct, AppMode, search and variable logic
├── search.rs    # Fuzzy matching and ranking (nucleo-matcher), title highlights
├── storage.rs   # Config path resolution, TOML load/save, starter snippets
└── ui.rs        # Stateless Ratatui rendering (layout, panes, modals)
```

---

## Known Limitations

- Command execution is hardcoded to PowerShell, so `Ctrl+X` is Windows-focused for now.
- Fuzzy matching can return loosely related results at the bottom of the list (the same trade-off as fzf). Exact matches always rank first.
- `snip edit` does not support an `EDITOR` value that includes arguments (e.g. `code --wait`).

## Roadmap

- [x] `[y/N]` confirmation before deleting a snippet
- [x] Panic hook to always restore the terminal
- [x] Input validation (no empty titles, commands, or variable values)
- [x] Fuzzy search with highlighting
- [ ] Cross-platform command execution

## License

[MIT](LICENSE)
