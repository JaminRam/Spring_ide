//! Flatten only expanded directories. Rebuild on navigation, never on idle frames.
use crate::Result;
use std::{
    collections::HashSet,
    fs,
    path::{Component, Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Folder,
    File,
    Note,
}

struct Row {
    path: PathBuf,
    name: String,
    depth: usize,
    kind: Kind,
}

#[derive(Default)]
pub struct Tree {
    expanded: HashSet<PathBuf>,
    rows: Vec<Row>,
    selected: PathBuf,
    show_generated: bool,
    rebuild: bool,
    scroll: bool,
    create: Option<Create>,
    search: Search,
}

fn entries(dir: &Path, show_generated: bool) -> std::io::Result<Vec<(PathBuf, bool)>> {
    let mut children = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if !kind.is_file() && !kind.is_dir() {
            continue;
        }
        if !show_generated
            && kind.is_dir()
            && matches!(
                entry.file_name().to_str(),
                Some(".git" | "target" | ".pio" | ".venv" | "__pycache__" | "node_modules")
            )
        {
            continue;
        }
        children.push((entry.path(), kind.is_dir()));
    }
    children.sort_by_cached_key(|(path, dir)| {
        (
            !*dir,
            path.file_name().unwrap().to_string_lossy().to_lowercase(),
        )
    });
    Ok(children)
}

impl Tree {
    pub fn refresh(&mut self) {
        self.rebuild = true;
        self.search.invalidate();
    }

    pub fn reveal(&mut self, root: &Path, path: &Path) {
        if !path.starts_with(root) {
            return;
        }
        if !self.search.tasks {
            self.search.clear();
        }
        self.selected = path.to_owned();
        if path.strip_prefix(root).unwrap().components().any(|c| {
            matches!(
                c.as_os_str().to_str(),
                Some(".git" | "target" | ".pio" | ".venv" | "__pycache__" | "node_modules")
            )
        }) {
            self.show_generated = true;
        }
        for parent in path.ancestors().skip(1).take_while(|p| p.starts_with(root)) {
            self.expanded.insert(parent.to_owned());
        }
        self.rebuild = true;
        self.scroll = true;
    }

    fn toggle(&mut self, path: &Path) {
        if !self.expanded.remove(path) {
            self.expanded.insert(path.to_owned());
        }
        self.rebuild = true;
    }

    fn load(&mut self, root: &Path) {
        if self.rows.is_empty() {
            self.expanded.insert(root.to_owned());
            if self.selected.as_os_str().is_empty() {
                self.selected = root.to_owned()
            }
        }
        if !self.rebuild && !self.rows.is_empty() {
            return;
        }
        self.rows.clear();
        self.rebuild = false;
        // Iterative pre-order traversal avoids a recursion limit on deep projects.
        let mut stack = vec![(root.to_owned(), true, 0)];
        while let Some((path, folder, depth)) = stack.pop() {
            let name = path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned();
            self.rows.push(Row {
                path: path.clone(),
                name,
                depth,
                kind: if folder { Kind::Folder } else { Kind::File },
            });
            if !folder || !self.expanded.contains(&path) {
                continue;
            }
            let note = match entries(&path, self.show_generated) {
                Ok(files) if files.is_empty() => "Empty folder".into(),
                Ok(files) => {
                    stack.extend(files.into_iter().rev().map(|(p, d)| (p, d, depth + 1)));
                    continue;
                }
                Err(e) => format!("Cannot read: {e}"),
            };
            self.rows.push(Row {
                path,
                name: note,
                depth: depth + 1,
                kind: Kind::Note,
            });
        }
    }
}

struct Create {
    parent: PathBuf,
    folder: bool,
    name: String,
    error: String,
    focus: bool,
}

impl Create {
    fn save(&self, root: &Path) -> Result<PathBuf> {
        let name = self.name.trim();
        let mut parts = Path::new(name).components();
        if !matches!(parts.next(), Some(Component::Normal(_)))
            || parts.next().is_some()
            || name.contains(['/', '\\'])
        {
            return Err("Enter one file or folder name".into());
        }
        let parent = self.parent.canonicalize()?;
        if !parent.starts_with(root) {
            return Err("Destination moved outside the workspace".into());
        }
        let path = parent.join(name);
        if self.folder {
            fs::create_dir(&path)?
        } else {
            fs::File::create_new(&path)?;
        }
        Ok(path)
    }
}

use eframe::egui::*;
use std::{
    sync::mpsc::{self, Receiver},
    thread,
};

// Line comments in the primary languages. Ignore markers inside quoted strings.
fn task_comment(line: &str) -> bool {
    let mut quote = None;
    let mut escaped = false;
    for (i, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if let Some(q) = quote {
            if ch == '\\' {
                escaped = true
            }
            if q == ch {
                quote = None
            }
        } else if matches!(ch, '\'' | '"' | '`') {
            quote = Some(ch)
        } else if ["#", "//", "--", "/*", "<!--"]
            .iter()
            .any(|prefix| line[i..].starts_with(prefix))
        {
            return line[i..]
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .any(|word| {
                    word.eq_ignore_ascii_case("todo") || word.eq_ignore_ascii_case("fixme")
                });
        }
    }
    false
}

#[test]
fn task_markers_are_words_in_comments() {
    assert!(task_comment("x = 'a' # TODO: add tests"));
    assert!(task_comment("SELECT 1; -- FIXME"));
    assert!(task_comment("/* todo(owner) */"));
    assert!(!task_comment("print('# TODO')"));
    assert!(!task_comment("// todo_count"));
}

struct Hit {
    path: PathBuf,
    line: Option<usize>,
    preview: String,
}
#[derive(Default)]
struct Search {
    text: String,
    tasks: bool,
    contents: bool,
    focus: bool,
    hits: Vec<Hit>,
    token: std::sync::Arc<()>,
    rx: Option<Receiver<Hit>>,
    changed: Option<std::time::Instant>,
}

impl Search {
    fn invalidate(&mut self) {
        self.rx = None;
        self.token = std::sync::Arc::new(());
        self.hits.clear();
        self.changed = Some(std::time::Instant::now());
    }
    fn clear(&mut self) {
        self.tasks = false;
        self.text.clear();
        self.invalidate();
    }
    fn update(&mut self, ctx: &Context, root: &Path, show_generated: bool) {
        if self.text.is_empty() && !self.tasks {
            return;
        }
        if let Some(time) = self.changed {
            if time.elapsed().as_millis() < 170 {
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
                return;
            }
            self.changed = None;
            let (tx, rx) = mpsc::sync_channel(128);
            self.rx = Some(rx);
            let query = self.text.to_lowercase();
            let root = root.to_owned();
            let tasks = self.tasks;
            let contents = self.contents || tasks;
            let ctx = ctx.clone();
            let token = std::sync::Arc::downgrade(&self.token);
            thread::spawn(move || {
                let mut stack = vec![root.clone()];
                while let Some(dir) = stack.pop() {
                    let Ok(list) = entries(&dir, show_generated) else {
                        continue;
                    };
                    for (path, folder) in list {
                        if token.upgrade().is_none() {
                            return;
                        }
                        if folder {
                            stack.push(path);
                            continue;
                        }
                        if contents {
                            if !path.metadata().is_ok_and(|m| m.len() <= 2 * 1024 * 1024) {
                                continue;
                            }
                            let Ok(text) = fs::read_to_string(&path) else {
                                continue;
                            };
                            if text.contains('\0') {
                                continue;
                            }
                            for (n, line) in text.lines().enumerate() {
                                if (!tasks || task_comment(line))
                                    && line.to_lowercase().contains(&query)
                                {
                                    let preview = line.trim().chars().take(120).collect();
                                    if tx
                                        .send(Hit {
                                            path: path.clone(),
                                            line: Some(n + 1),
                                            preview,
                                        })
                                        .is_err()
                                    {
                                        return;
                                    }
                                }
                            }
                        } else if path
                            .strip_prefix(&root)
                            .unwrap()
                            .to_string_lossy()
                            .to_lowercase()
                            .contains(&query)
                            && tx
                                .send(Hit {
                                    path,
                                    line: None,
                                    preview: String::new(),
                                })
                                .is_err()
                        {
                            return;
                        }
                    }
                }
                ctx.request_repaint();
            });
        }
        if let Some(rx) = &self.rx {
            while self.hits.len() < 200 {
                match rx.try_recv() {
                    Ok(hit) => self.hits.push(hit),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(_) => {
                        self.rx = None;
                        break;
                    }
                }
            }
            if self.hits.len() == 200 {
                self.token = std::sync::Arc::new(());
                self.rx = None
            }
            if self.rx.is_some() {
                ctx.request_repaint_after(std::time::Duration::from_millis(80))
            }
        }
    }
}

const MINT: Color32 = Color32::from_rgb(94, 228, 178);
const MUTED: Color32 = Color32::from_rgb(144, 162, 179);
type Open = Option<(PathBuf, Option<usize>)>;

impl Tree {
    pub fn toggle_tasks(&mut self) {
        let enable = !self.search.tasks;
        self.search.clear();
        self.search.tasks = enable;
    }

    pub fn focus_search(&mut self, contents: bool) {
        self.search.tasks = false;
        self.search.contents = contents;
        self.search.focus = true;
        self.search.invalidate();
    }
    fn begin_create(&mut self, parent: PathBuf, folder: bool) {
        self.create = Some(Create {
            parent,
            folder,
            name: String::new(),
            error: String::new(),
            focus: true,
        });
    }
    fn create_row(&mut self, ui: &mut Ui, root: &Path) -> Open {
        let c = self.create.as_mut()?;
        ui.label(format!(
            "New {} in {}",
            if c.folder { "folder" } else { "file" },
            c.parent.file_name().unwrap_or_default().to_string_lossy()
        ));
        let r = ui.text_edit_singleline(&mut c.name);
        if c.focus {
            r.request_focus();
            c.focus = false
        }
        if !c.error.is_empty() {
            ui.colored_label(Color32::LIGHT_RED, &c.error);
        }
        let mut submit = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let mut cancel = ui.input(|i| i.key_pressed(Key::Escape));
        ui.horizontal(|ui| {
            submit |= ui.button("Create").clicked();
            cancel |= ui.button("Cancel").clicked();
        });
        if cancel {
            self.create = None;
            return None;
        }
        if submit {
            match c.save(root) {
                Ok(path) => {
                    let folder = c.folder;
                    self.create = None;
                    self.reveal(root, &path);
                    if folder {
                        self.expanded.insert(path);
                    } else {
                        return Some((path, None));
                    }
                }
                Err(e) => {
                    c.error = e.to_string();
                    c.focus = true;
                }
            }
        }
        None
    }
    pub fn show(&mut self, ui: &mut Ui, root: &Path, active: Option<&Path>) -> Open {
        self.load(root);
        ui.add_space(7.);
        ui.horizontal(|ui| {
            ui.label(RichText::new("EXPLORER").strong().size(12.).color(MUTED));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button("•••", |ui| {
                    if ui
                        .checkbox(&mut self.show_generated, "Show ignored folders")
                        .changed()
                    {
                        self.refresh()
                    }
                    if ui.button("Copy workspace path").clicked() {
                        ui.ctx().copy_text(root.display().to_string());
                        ui.close_menu()
                    }
                });
                if ui
                    .small_button(if self.search.tasks { "Tree" } else { "TODO" })
                    .on_hover_text("Toggle TODO and FIXME comments")
                    .clicked()
                {
                    self.toggle_tasks()
                }
                if ui.small_button("Refresh").clicked() {
                    self.refresh()
                }
            });
        });
        ui.horizontal(|ui| {
            let parent = if self.expanded.contains(&self.selected)
                || self
                    .rows
                    .iter()
                    .any(|r| r.path == self.selected && r.kind == Kind::Folder)
            {
                self.selected.clone()
            } else {
                self.selected.parent().unwrap_or(root).to_owned()
            };
            if ui.small_button("+ File").clicked() {
                self.begin_create(parent.clone(), false)
            }
            if ui.small_button("+ Folder").clicked() {
                self.begin_create(parent, true)
            }
            if ui.small_button("Collapse").clicked() {
                self.search.clear();
                self.expanded.clear();
                self.expanded.insert(root.to_owned());
                self.selected = root.to_owned();
                self.rebuild = true;
            }
            if ui
                .add_enabled(active.is_some(), Button::new("Reveal").small())
                .clicked()
            {
                if let Some(path) = active {
                    self.reveal(root, path)
                }
            }
        });
        if let Some(open) = self.create_row(ui, root) {
            return Some(open);
        }
        let mut enter = false;
        ui.horizontal(|ui| {
            let text = &mut self.search;
            let r = ui.add(
                TextEdit::singleline(&mut text.text)
                    .desired_width((ui.available_width() - 100.).max(80.))
                    .hint_text(if text.tasks {
                        "Filter TODO / FIXME"
                    } else if text.contents {
                        "Search file contents"
                    } else {
                        "Find files  ·  Ctrl P"
                    }),
            );
            if text.focus {
                r.request_focus();
                text.focus = false
            }
            if r.changed() {
                text.invalidate()
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                enter = true
            }
            if ui
                .small_button(if text.tasks {
                    "Tasks"
                } else if text.contents {
                    "Text"
                } else {
                    "Files"
                })
                .on_hover_text("Switch between path and content search")
                .clicked()
            {
                text.tasks = false;
                text.contents = !text.contents;
                text.invalidate();
                text.focus = true
            }
            if ui.small_button("×").clicked()
                || (r.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape)))
            {
                text.clear()
            }
        });
        ui.separator();
        if self.search.tasks || !self.search.text.is_empty() {
            self.search.update(ui.ctx(), root, self.show_generated);
            let s = &self.search;
            ui.colored_label(
                MUTED,
                if s.rx.is_some() || s.changed.is_some() {
                    "Searching…".into()
                } else if s.hits.len() == 200 {
                    "First 200 results".into()
                } else {
                    format!("{} results", s.hits.len())
                },
            );
            let mut choice = None;
            ScrollArea::vertical().id_salt("hits").show(ui, |ui| {
                for (i, hit) in s.hits.iter().enumerate() {
                    let suffix = hit.line.map(|n| format!(" : {n}")).unwrap_or_default();
                    let name = hit.path.strip_prefix(root).unwrap().display();
                    if ui
                        .selectable_label(
                            false,
                            RichText::new(format!("{name}{suffix}")).color(MINT),
                        )
                        .clicked()
                        || (i == 0 && enter)
                    {
                        choice = Some((hit.path.clone(), hit.line));
                    }
                    if hit.line.is_some()
                        && ui
                            .add(
                                Label::new(RichText::new(&hit.preview).monospace().size(12.))
                                    .sense(Sense::click()),
                            )
                            .clicked()
                    {
                        choice = Some((hit.path.clone(), hit.line));
                    }
                }
            });
            return choice;
        }
        let focus = ui.id().with("tree-focus");
        let mut action = None;
        if ui.memory(|m| m.has_focus(focus)) {
            let current = self
                .rows
                .iter()
                .position(|r| r.path == self.selected)
                .unwrap_or(0);
            let row = &self.rows[current];
            let key = |k| ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
            let new = if key(Key::ArrowDown) {
                self.rows
                    .iter()
                    .skip(current + 1)
                    .find(|r| r.kind != Kind::Note)
            } else if key(Key::ArrowUp) {
                self.rows[..current]
                    .iter()
                    .rev()
                    .find(|r| r.kind != Kind::Note)
            } else if key(Key::ArrowLeft) {
                if self.expanded.contains(&row.path) {
                    action = Some((row.path.clone(), true));
                    None
                } else {
                    self.rows
                        .iter()
                        .find(|r| Some(r.path.as_path()) == row.path.parent())
                }
            } else if key(Key::ArrowRight) && row.kind == Kind::Folder {
                if self.expanded.contains(&row.path) {
                    self.rows
                        .get(current + 1)
                        .filter(|r| r.kind != Kind::Note && r.depth > row.depth)
                } else {
                    action = Some((row.path.clone(), true));
                    None
                }
            } else {
                if key(Key::Enter) {
                    action = Some((row.path.clone(), row.kind == Kind::Folder))
                }
                None
            };
            if let Some(row) = new {
                self.selected = row.path.clone();
                self.scroll = true
            }
        }
        ui.interact(Rect::NOTHING, focus, Sense::focusable_noninteractive());
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                focus,
                EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..Default::default()
                },
            )
        });
        let mut create = None;
        let width = ui.available_width();
        ui.spacing_mut().item_spacing.y = 0.;
        ScrollArea::both()
            .id_salt("folders")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for row in &self.rows {
                    let folder = row.kind == Kind::Folder;
                    let is_active = active == Some(row.path.as_path()) && !folder;
                    let selected = self.selected == row.path && row.kind != Kind::Note;
                    let indent = 16. * row.depth as f32;
                    let font = FontId::proportional(if row.depth == 0 { 15. } else { 14. });
                    let color = if row.kind == Kind::Note {
                        MUTED
                    } else if is_active {
                        MINT
                    } else {
                        Color32::from_rgb(211, 219, 230)
                    };
                    let label = ui.painter().layout_no_wrap(row.name.clone(), font, color);
                    let (rect, r) = ui.allocate_exact_size(
                        vec2(width.max(indent + 56. + label.size().x), 26.),
                        Sense::click(),
                    );
                    if selected && self.scroll {
                        r.scroll_to_me(Some(Align::Center));
                        self.scroll = false
                    }
                    if !ui.is_rect_visible(rect) {
                        continue;
                    }
                    let p = ui.painter();
                    if is_active || selected || r.hovered() {
                        p.rect_filled(
                            rect,
                            4.,
                            if is_active {
                                Color32::from_rgb(30, 66, 60)
                            } else {
                                Color32::from_rgb(39, 48, 59)
                            },
                        );
                    }
                    let y = rect.center().y;
                    let x = rect.left() + indent + 9.;
                    for i in 0..row.depth {
                        let guide = rect.left() + 9. + i as f32 * 16.;
                        p.vline(
                            guide,
                            rect.y_range(),
                            Stroke::new(1., Color32::from_rgb(48, 58, 69)),
                        );
                    }
                    if folder {
                        let open = self.expanded.contains(&row.path);
                        let points = if open {
                            vec![pos2(x - 4., y - 2.), pos2(x + 4., y - 2.), pos2(x, y + 3.)]
                        } else {
                            vec![pos2(x - 2., y - 4.), pos2(x - 2., y + 4.), pos2(x + 3., y)]
                        };
                        p.add(Shape::convex_polygon(points, MUTED, Stroke::NONE));
                        let tint = if open {
                            MINT
                        } else {
                            Color32::from_rgb(126, 158, 185)
                        };
                        p.rect_filled(
                            Rect::from_min_size(pos2(x + 10., y - 6.), vec2(7., 5.)),
                            1.,
                            tint,
                        );
                        p.rect_filled(
                            Rect::from_min_size(pos2(x + 10., y - 4.), vec2(15., 10.)),
                            2.,
                            tint,
                        );
                    } else if row.kind == Kind::File {
                        let (tag, tint) = match row.path.extension().and_then(|s| s.to_str()) {
                            Some("py") => ("Py", Color32::from_rgb(127, 193, 255)),
                            Some("sql") => ("DB", Color32::from_rgb(193, 157, 252)),
                            Some("cpp" | "h" | "ino" | "c") => ("C+", MINT),
                            Some("rs") => ("Rs", Color32::from_rgb(245, 176, 123)),
                            Some("toml" | "json" | "ini") => {
                                ("{}", Color32::from_rgb(229, 199, 134))
                            }
                            _ => ("≡", MUTED),
                        };
                        p.text(
                            pos2(x + 17., y),
                            Align2::CENTER_CENTER,
                            tag,
                            FontId::monospace(12.),
                            tint,
                        );
                    }
                    p.galley(pos2(x + 33., y - label.size().y / 2.), label, color);
                    if row.kind == Kind::Note {
                        continue;
                    }
                    let r = r
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(row.path.display().to_string());
                    if r.clicked() {
                        ui.memory_mut(|m| m.request_focus(focus));
                        action = Some((row.path.clone(), folder))
                    }
                    r.context_menu(|ui| {
                        if folder {
                            for (label, dir) in [("New file", false), ("New folder", true)] {
                                if ui.button(label).clicked() {
                                    create = Some((row.path.clone(), dir));
                                    ui.close_menu()
                                }
                            }
                        } else if ui.button("Open").clicked() {
                            action = Some((row.path.clone(), false));
                            ui.close_menu()
                        }
                        for (label, path) in [
                            ("Copy relative path", row.path.strip_prefix(root).unwrap()),
                            ("Copy absolute path", row.path.as_path()),
                        ] {
                            if ui.button(label).clicked() {
                                ui.ctx().copy_text(path.display().to_string());
                                ui.close_menu()
                            }
                        }
                    });
                }
            });
        if let Some((parent, folder)) = create {
            self.begin_create(parent, folder)
        }
        if let Some((path, folder)) = action {
            self.selected = path.clone();
            if folder {
                self.toggle(&path)
            } else {
                return Some((path, None));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deep_reveal_collapse_and_refresh() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().canonicalize()?;
        let mut nested = root.clone();
        for _ in 0..35 {
            nested.push("a")
        }
        fs::create_dir_all(&nested)?;
        let file = nested.join("main.py");
        fs::write(&file, "pass")?;
        let mut tree = Tree::default();
        tree.load(&root);
        assert_eq!(tree.rows.len(), 2);
        tree.reveal(&root, &file);
        tree.load(&root);
        assert_eq!(tree.rows.last().unwrap().depth, 36);
        tree.toggle(&root.join("a"));
        tree.load(&root);
        assert_eq!(tree.rows.len(), 2);
        tree.toggle(&root.join("a"));
        tree.load(&root);
        assert_eq!(tree.rows.last().unwrap().path, file);
        fs::remove_file(&file)?;
        tree.refresh();
        tree.load(&root);
        assert_eq!(tree.rows.last().unwrap().kind, Kind::Note);
        Ok(())
    }

    #[test]
    fn folders_first_and_creation_is_exclusive() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().canonicalize()?;
        let mut form = Create {
            folder: true,
            parent: root.clone(),
            name: "src".into(),
            focus: false,
            error: String::new(),
        };
        form.save(&root)?;
        form.folder = false;
        form.name = "a.py".into();
        form.save(&root)?;
        assert!(form.save(&root).is_err());
        form.name = "../escape.py".into();
        assert!(form.save(&root).is_err());
        let list = entries(&root, false)?;
        assert_eq!(list[0], (root.join("src"), true));
        Ok(())
    }
    #[test]
    fn search_finds_nested_unicode_content() -> Result<()> {
        let dir = tempfile::tempdir()?;
        fs::create_dir(dir.path().join("src"))?;
        fs::write(dir.path().join("src/a.py"), "a\n# Café")?;
        let ctx = Context::default();
        let mut search = Search {
            contents: true,
            text: "café".into(),
            changed: Some(std::time::Instant::now() - std::time::Duration::from_secs(1)),
            ..Default::default()
        };
        for _ in 0..100 {
            search.update(&ctx, dir.path(), false);
            if !search.hits.is_empty() {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(search.hits[0].line, Some(2));
        Ok(())
    }
}
