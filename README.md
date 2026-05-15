<div align="center">

<h1>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="logo_dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="logo_light.svg">
  <img alt="Helix" height="128" src="logo_light.svg">
</picture>
</h1>

[![Build status](https://github.com/helix-editor/helix/actions/workflows/build.yml/badge.svg)](https://github.com/helix-editor/helix/actions)
[![GitHub Release](https://img.shields.io/github/v/release/helix-editor/helix)](https://github.com/helix-editor/helix/releases/latest)
[![Documentation](https://shields.io/badge/-documentation-452859)](https://docs.helix-editor.com/)
[![GitHub contributors](https://img.shields.io/github/contributors/helix-editor/helix)](https://github.com/helix-editor/helix/graphs/contributors)
[![Matrix Space](https://img.shields.io/matrix/helix-community:matrix.org)](https://matrix.to/#/#helix-community:matrix.org)

</div>

![Screenshot](./screenshot.png)

A [Kakoune](https://github.com/mawww/kakoune) / [Neovim](https://github.com/neovim/neovim) inspired editor, written in Rust.

The editing model is very heavily based on Kakoune; during development I found
myself agreeing with most of Kakoune's design decisions.

For more information, see the [website](https://helix-editor.com) or
[documentation](https://docs.helix-editor.com/).

All shortcuts/keymaps can be found [in the documentation on the website](https://docs.helix-editor.com/keymap.html).

[Troubleshooting](https://github.com/helix-editor/helix/wiki/Troubleshooting)

# Fork additions

This fork adds a persistent, NvChad-style file explorer panel and a few
quality-of-life tweaks on top of upstream Helix.

![File explorer](./file-explorer.png)

### Persistent file explorer

A file tree that stays docked in a column on the left instead of opening as a
modal picker. The editor is shrunk to make room for it, and the statusline
spans the full width.

- **`Space e`** — toggle the panel (rebinds the old modal `file_explorer`;
  the new command is `toggle_file_explorer`).
- **Navigation** (while focused): `j`/`k` move, `g`/`G` jump to top/bottom,
  `l`/`Enter` open a file or expand a directory, `h` collapse or go to parent.
- **File operations**: `a` create (trailing `/` makes a directory), `r`
  rename/move, `d` delete — each opens a bottom input prompt.
- **Focus switching**: `Ctrl-h` focuses the panel, `Ctrl-l` focuses the
  editor; `q`/`Esc` hands focus back without closing the panel.
- **Resizable**: drag the divider between the panel and the editor with the
  mouse, or use `<` / `>` (also `-` / `=`) while focused. Width is clamped to
  15–80 columns.
- **Nerd Font icons** per file type and for open/closed directories (requires
  a Nerd Font in your terminal).

### Smaller hover/info popup

The auto-info / hover popup is capped to roughly a third of the viewport width
and half its height so it no longer dominates the screen on large documents.

# Features

- Vim-like modal editing
- Multiple selections
- Built-in language server support
- Smart, incremental syntax highlighting and code editing via tree-sitter

Although it's primarily a terminal-based editor, I am interested in exploring
a custom renderer (similar to Emacs) using wgpu.

Note: Only certain languages have indentation definitions at the moment. Check
`runtime/queries/<lang>/` for `indents.scm`.

# Installation

[Installation documentation](https://docs.helix-editor.com/install.html).

[![Packaging status](https://repology.org/badge/vertical-allrepos/helix-editor.svg?exclude_unsupported=1)](https://repology.org/project/helix-editor/versions)

# Contributing

Contributing guidelines can be found [here](./docs/CONTRIBUTING.md).

# Getting help

Your question might already be answered on the [FAQ](https://github.com/helix-editor/helix/wiki/FAQ).

Discuss the project on the community [Matrix Space](https://matrix.to/#/#helix-community:matrix.org) (make sure to join `#helix-editor:matrix.org` if you're on a client that doesn't support Matrix Spaces yet).

# Credits

Thanks to [@jakenvac](https://github.com/jakenvac) for designing the logo!
