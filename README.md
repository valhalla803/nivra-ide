<div align="center">

# NIVRA

**A fast, modular terminal-based code editor built in Rust.**

[![Rust](https://img.shields.io/badge/Rust-1.75%2B-orange?style=for-the-badge&logo=rust)](https://www.rust-lang.org/)
[![Ratatui](https://img.shields.io/badge/UI-Ratatui-blue?style=for-the-badge)](https://ratatui.rs/)
[![License](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-green?style=for-the-badge)](#license)

LSP Support · Embedded Terminal · Git Source Control · File Explorer · Full Mouse & Keyboard Navigation

<br />

![NIVRA Main Interface](assets/screenshot-main.png)

</div>

---

## Features

- **LSP Integration** — Real-time diagnostics (errors & warnings), autocompletion, hover documentation, go-to-definition, and symbol renaming.
- **Embedded Terminal** — Full PTY terminal (`portable-pty` + `vt100`) running your default shell inside the project root, with mouse-drag and keyboard resizing.
- **Git Source Control** — Dedicated sidebar tab to inspect changes (`M`, `U`, `D`), stage/unstage files, restore changes, and write commits directly without leaving the editor.
- **File Explorer & Quick Finder** — Tree view with recursive file/folder creation, renaming, deletion, and fuzzy quick-open (`Ctrl+P`).
- **Search & Replace** — Fast in-file find/replace and project-wide text search.
- **Command Palette** — Scrollable command palette (`F1`) for quick access to all editor actions and color themes.
- **Full Mouse Support** — Click tabs, select text by dragging, scroll lists, switch sidebar views, and drag the terminal border to resize.

---

## Showcase

| Command Palette | Embedded Terminal | Git Source Control |
| :---: | :---: | :---: |
| ![Command Palette](assets/screenshot-palette.png) | ![Embedded Terminal](assets/screenshot-terminal.png) | ![Git Source Control](assets/screenshot-git.png) |

---

## Keybindings

### General & Navigation
| Shortcut | Action |
| :--- | :--- |
| `F1` | Open Command Palette |
| `Ctrl+P` | Quick File Finder |
| `Ctrl+B` | Toggle Sidebar |
| `Ctrl+E` | Focus / Toggle File Explorer |
| `Ctrl+Shift+F` | Project-Wide Search |
| `Alt+G` | Open Git Source Control |
| `F4` / `` Ctrl+` `` | Toggle Embedded Terminal |
| `Ctrl+S` | Save File |
| `Ctrl+Q` | Quit NIVRA |

### Editor & LSP
| Shortcut | Action |
| :--- | :--- |
| `Ctrl+N` / `Ctrl+W` | New Tab / Close Tab |
| `Alt+←` / `Alt+→` | Previous / Next Tab (or Jump Back) |
| `Ctrl+F` / `Ctrl+H` | Find / Replace in File |
| `Ctrl+G` | Go to Line |
| `Ctrl+/` | Toggle Line Comment |
| `Alt+↑` / `Alt+↓` | Move Line Up / Down |
| `F12` | Go to Definition (LSP) |
| `F3` / `Ctrl+K` | Hover Documentation (LSP) |
| `F2` | Rename Symbol (LSP) / Rename File (Explorer) |
| `Ctrl+Space` | Trigger Autocomplete |

### Embedded Terminal & Git
| Context | Shortcut | Action |
| :--- | :--- | :--- |
| **Terminal** | `Alt+↑` / `Alt+↓` | Increase / Decrease Terminal Height |
| **Git Tab** | `Space` / `s` | Stage / Unstage Selected File |
| **Git Tab** | `a` | Stage All Changes (`git add -A`) |
| **Git Tab** | `u` | Restore / Discard File Changes |
| **Git Tab** | `c` | Write Commit Message (`Enter` to commit) |
| **Git Tab** | `r` | Refresh Git Status |

---

## Architecture

NIVRA is structured as a modular Cargo workspace:

```text
nivra/
├── crates/
│   ├── nivra-core/   # Core editor logic, workspace, explorer, search, and Git state
│   ├── nivra-lsp/    # Language Server Protocol client & message handling
│   └── nivra-tui/    # Ratatui UI, input/mouse handling, themes, and embedded PTY terminal
└── assets/           # Screenshots and media for documentation
```

---

## Getting Started

### Prerequisites
- [Rust & Cargo](https://rustup.rs/) (1.75 or later)
- `git` (for Source Control features)
- Optional: Language servers such as `rust-analyzer` or `pyright` for LSP features

### Build & Run
```bash
git clone https://github.com/valhalla803/nivra-ide.git
cd nivra-ide
cargo run --release -- main.py
```

---

## License

Dual-licensed under either of:

- MIT License ([LICENSE-MIT](LICENSE-MIT) or http://opensource.org/licenses/MIT)
- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)

at your option.