use std::collections::HashSet;
use std::path::{Path, PathBuf};

use helix_view::editor::Action;
use helix_view::graphics::{Modifier, Rect};
use helix_view::input::{KeyCode, KeyEvent};
use helix_view::Editor;

use tui::buffer::Buffer as Surface;

/// Width bounds for the panel, in terminal columns.
const MIN_WIDTH: u16 = 15;
const MAX_WIDTH: u16 = 80;

/// A single visible row in the explorer tree.
struct Node {
    path: PathBuf,
    depth: usize,
    is_dir: bool,
}

/// A filesystem operation the panel wants to perform but which needs text
/// input. The panel itself has no compositor access, so it bubbles this up to
/// `EditorView`, which opens a bottom prompt (like Neovim's command line).
pub enum Op {
    /// Key was not handled; let the normal keymap see it.
    Ignored,
    /// Key was handled, nothing further to do.
    Consumed,
    /// Create a file/directory inside this directory (trailing `/` => dir).
    Create(PathBuf),
    /// Rename/move this path.
    Rename(PathBuf),
    /// Delete this path (recursively if a directory).
    Delete(PathBuf),
}

/// A persistent, NvChad-style file tree rendered in a fixed column on the
/// left of the editor. Unlike the built-in `file_explorer` picker this is not
/// a modal overlay: it stays open and the editor is shrunk to make room for it.
pub struct Explorer {
    root: PathBuf,
    /// Whether the panel occupies a column on screen.
    open: bool,
    /// Whether keyboard input is routed to the panel instead of the editor.
    pub focus: bool,
    /// Width of the panel in columns.
    pub width: u16,
    /// Directories the user has expanded.
    expanded: HashSet<PathBuf>,
    /// Flattened, currently visible rows.
    nodes: Vec<Node>,
    selected: usize,
    /// First visible row (scroll offset).
    offset: usize,
    /// True while the user is dragging the divider to resize the panel.
    resizing: bool,
}

impl Explorer {
    pub fn new(root: PathBuf) -> Self {
        let mut explorer = Self {
            root,
            open: true,
            focus: true,
            width: 30,
            expanded: HashSet::new(),
            nodes: Vec::new(),
            selected: 0,
            offset: 0,
            resizing: false,
        };
        explorer.rebuild();
        explorer
    }

    /// Screen column (0-indexed, from the left edge) of the vertical divider
    /// the user can grab to resize the panel.
    pub fn divider_column(&self) -> u16 {
        self.width.saturating_sub(1)
    }

    pub fn is_resizing(&self) -> bool {
        self.resizing
    }

    pub fn begin_resize(&mut self) {
        self.resizing = true;
    }

    pub fn end_resize(&mut self) {
        self.resizing = false;
    }

    /// Set the width so the divider sits at screen column `col`, clamped to
    /// sensible bounds.
    pub fn resize_to(&mut self, col: u16) {
        self.width = col.saturating_add(1).clamp(MIN_WIDTH, MAX_WIDTH);
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Toggle the panel. When opening, focus moves to the panel; when the
    /// panel is open but unfocused, refocus it instead of closing.
    pub fn toggle(&mut self, root: PathBuf) {
        if self.open {
            self.open = false;
            self.focus = false;
        } else {
            if root != self.root {
                self.root = root;
                self.expanded.clear();
                self.selected = 0;
                self.offset = 0;
            }
            self.rebuild();
            self.open = true;
            self.focus = true;
        }
    }

    fn read_dir(path: &Path) -> Vec<(PathBuf, bool)> {
        let mut entries: Vec<(PathBuf, bool)> = match std::fs::read_dir(path) {
            Ok(rd) => rd
                .filter_map(|e| e.ok())
                .filter_map(|e| {
                    let p = e.path();
                    let name = p.file_name()?.to_string_lossy().into_owned();
                    if name.starts_with('.') {
                        return None;
                    }
                    let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                    Some((p, is_dir))
                })
                .collect(),
            Err(_) => Vec::new(),
        };
        // Directories first, then alphabetical.
        entries.sort_by(|(p1, d1), (p2, d2)| (!d1, p1).cmp(&(!d2, p2)));
        entries
    }

    /// Rebuild the flattened node list from the root, descending into any
    /// directory that is currently expanded. Called every frame so external
    /// changes (and our own create/delete) show up immediately.
    fn rebuild(&mut self) {
        let mut nodes = Vec::new();
        Self::walk(&self.root, 0, &self.expanded, &mut nodes);
        self.nodes = nodes;
        if self.selected >= self.nodes.len() {
            self.selected = self.nodes.len().saturating_sub(1);
        }
    }

    fn walk(dir: &Path, depth: usize, expanded: &HashSet<PathBuf>, out: &mut Vec<Node>) {
        for (path, is_dir) in Self::read_dir(dir) {
            let expanded_here = is_dir && expanded.contains(&path);
            out.push(Node {
                path: path.clone(),
                depth,
                is_dir,
            });
            if expanded_here {
                Self::walk(&path, depth + 1, expanded, out);
            }
        }
    }

    fn move_selection(&mut self, delta: isize) {
        if self.nodes.is_empty() {
            return;
        }
        let len = self.nodes.len() as isize;
        let mut idx = self.selected as isize + delta;
        idx = idx.clamp(0, len - 1);
        self.selected = idx as usize;
    }

    /// Act on the selected row: toggle a directory, or open a file.
    fn activate(&mut self, editor: &mut Editor) {
        let Some(node) = self.nodes.get(self.selected) else {
            return;
        };
        if node.is_dir {
            let path = node.path.clone();
            if !self.expanded.remove(&path) {
                self.expanded.insert(path);
            }
            self.rebuild();
        } else {
            let path = node.path.clone();
            if let Err(err) = editor.open(&path, Action::Replace) {
                editor.set_error(format!("Failed to open {}: {}", path.display(), err));
            } else {
                // Hand control back to the editor once a file is opened.
                self.focus = false;
            }
        }
    }

    /// The directory new entries should be created in: the selected directory
    /// itself, the parent of the selected file, or the root.
    fn context_dir(&self) -> PathBuf {
        match self.nodes.get(self.selected) {
            Some(node) if node.is_dir => node.path.clone(),
            Some(node) => node
                .path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| self.root.clone()),
            None => self.root.clone(),
        }
    }

    /// Handle a key while the panel is focused. Returns what, if anything, the
    /// caller still needs to do (e.g. open an input prompt).
    pub fn handle_key(&mut self, key: KeyEvent, editor: &mut Editor) -> Op {
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => self.move_selection(1),
            KeyCode::Char('k') | KeyCode::Up => self.move_selection(-1),
            KeyCode::Char('g') | KeyCode::Home => self.selected = 0,
            KeyCode::Char('G') | KeyCode::End => {
                self.selected = self.nodes.len().saturating_sub(1)
            }
            KeyCode::Char('l') | KeyCode::Enter | KeyCode::Right => self.activate(editor),
            KeyCode::Char('h') | KeyCode::Left => {
                // Collapse the selected directory, or jump to the parent.
                if let Some(node) = self.nodes.get(self.selected) {
                    if node.is_dir && self.expanded.contains(&node.path) {
                        let path = node.path.clone();
                        self.expanded.remove(&path);
                        self.rebuild();
                    } else if let Some(parent_idx) = self.parent_index() {
                        self.selected = parent_idx;
                    }
                }
            }
            // nvim-tree style file operations.
            KeyCode::Char('a') => {
                let dir = self.context_dir();
                // Make sure the new entry will be visible once created.
                self.expanded.insert(dir.clone());
                return Op::Create(dir);
            }
            KeyCode::Char('r') => {
                if let Some(node) = self.nodes.get(self.selected) {
                    return Op::Rename(node.path.clone());
                }
            }
            KeyCode::Char('d') => {
                if let Some(node) = self.nodes.get(self.selected) {
                    return Op::Delete(node.path.clone());
                }
            }
            // Resize from the keyboard, for terminals without mouse support.
            KeyCode::Char('>') | KeyCode::Char('=') => {
                self.width = (self.width + 2).min(MAX_WIDTH);
            }
            KeyCode::Char('<') | KeyCode::Char('-') => {
                self.width = self.width.saturating_sub(2).max(MIN_WIDTH);
            }
            KeyCode::Char('q') | KeyCode::Esc => {
                // Keep the panel visible but return focus to the editor.
                self.focus = false;
            }
            _ => return Op::Ignored,
        }
        Op::Consumed
    }

    fn parent_index(&self) -> Option<usize> {
        let depth = self.nodes.get(self.selected)?.depth;
        if depth == 0 {
            return None;
        }
        (0..self.selected)
            .rev()
            .find(|&i| self.nodes[i].depth < depth)
    }

    /// A Nerd Font glyph for a file based on its name/extension.
    fn file_icon(name: &str) -> &'static str {
        let ext = name.rsplit('.').next().unwrap_or("");
        match ext {
            "rs" => "\u{e7a8}",                                  //
            "ts" | "tsx" => "\u{e628}",                          //
            "js" | "jsx" | "mjs" | "cjs" => "\u{e781}",          //
            "json" => "\u{e60b}",                                //
            "toml" | "ini" | "cfg" | "conf" => "\u{e615}",       //
            "yaml" | "yml" => "\u{e60b}",                        //
            "md" | "markdown" => "\u{e73e}",                     //
            "lock" => "\u{f023}",                                //
            "py" => "\u{e606}",                                  //
            "go" => "\u{e627}",                                  //
            "c" | "h" => "\u{e61e}",                             //
            "cpp" | "cc" | "hpp" => "\u{e61d}",                  //
            "java" => "\u{e738}",                                //
            "rb" => "\u{e739}",                                  //
            "php" => "\u{e73d}",                                 //
            "sh" | "bash" | "zsh" | "fish" => "\u{f489}",        //
            "html" | "htm" => "\u{e60e}",                        //
            "css" | "scss" | "sass" => "\u{e614}",               //
            "lua" => "\u{e620}",                                 //
            "vim" => "\u{e62b}",                                 //
            "git" | "gitignore" | "gitattributes" => "\u{e702}", //
            "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" | "ico" => "\u{f1c5}", //
            "zip" | "tar" | "gz" | "xz" | "zst" | "7z" => "\u{f1c6}", //
            "txt" | "log" => "\u{f15c}",                         //
            _ => "\u{f15b}",                                     //
        }
    }

    pub fn render(&mut self, area: Rect, surface: &mut Surface, editor: &Editor) {
        // Pick up filesystem changes (ours and external) every frame.
        self.rebuild();

        let background = editor.theme.get("ui.background");
        let text_style = editor.theme.get("ui.text");
        let dir_style = editor.theme.get("ui.text.directory");
        let selected_style = editor.theme.get("ui.selection");
        let border_style = editor.theme.get("ui.window");

        surface.set_style(area, background);

        // Reserve the rightmost column for a vertical divider between the
        // panel and the buffer, so the two are visually separated.
        let border_x = area.x + area.width.saturating_sub(1);
        for y in area.y..area.y + area.height {
            surface[(border_x, y)]
                .set_symbol(tui::symbols::line::VERTICAL)
                .set_style(border_style);
        }
        let area = Rect::new(area.x, area.y, area.width.saturating_sub(1), area.height);

        let height = area.height as usize;
        if height == 0 {
            return;
        }

        // Keep the selected row inside the viewport.
        if self.selected < self.offset {
            self.offset = self.selected;
        } else if self.selected >= self.offset + height {
            self.offset = self.selected + 1 - height;
        }

        for (row, node) in self
            .nodes
            .iter()
            .enumerate()
            .skip(self.offset)
            .take(height)
        {
            let y = area.y + (row - self.offset) as u16;
            let is_selected = row == self.selected;

            let mut style = if node.is_dir { dir_style } else { text_style };
            // Only show the selection row while the panel has focus, so the
            // editor and the explorer never both appear to hold a cursor.
            if is_selected && self.focus {
                style = selected_style.add_modifier(Modifier::BOLD);
                surface.set_style(Rect::new(area.x, y, area.width, 1), selected_style);
            }

            let name = node
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();

            let indent = "  ".repeat(node.depth);
            let icon = if node.is_dir {
                if self.expanded.contains(&node.path) {
                    "\u{f07c}" //
                } else {
                    "\u{f07b}" //
                }
            } else {
                Self::file_icon(&name)
            };
            let label = format!("{}{} {}", indent, icon, name);

            surface.set_stringn(
                area.x + 1,
                y,
                label,
                area.width.saturating_sub(1) as usize,
                style,
            );
        }
    }
}
