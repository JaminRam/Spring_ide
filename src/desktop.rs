use crate::{
    document::Document,
    job::Job,
    syntax,
    tasks::{Settings, Target},
    Result,
};
use eframe::egui::{
    self,
    text::{CCursor, CCursorRange},
    *,
};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

const MINT: Color32 = Color32::from_rgb(94, 228, 178);
const MUTED: Color32 = Color32::from_rgb(153, 167, 182);
const PANEL: Color32 = Color32::from_rgb(19, 23, 28);
const EDITOR: Color32 = Color32::from_rgb(23, 27, 33);

pub fn launch(path: PathBuf) -> Result<()> {
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1180., 760.])
            .with_min_inner_size([760., 480.]),
        ..Default::default()
    };
    eframe::run_native(
        "Spring IDE",
        opts,
        Box::new(move |cc| Ok(Box::new(Workspace::new(&cc.egui_ctx, path)))),
    )?;
    Ok(())
}

#[derive(Clone, Copy)]
enum Action {
    Close(usize),
    Quit,
    Folder,
    Run,
}

#[derive(Default)]
struct Workspace {
    root: PathBuf,
    tabs: Vec<Document>,
    active: usize,
    explorer: bool,
    drawer: bool,
    tree: crate::explorer::Tree,
    jump: Option<usize>,
    output: String,
    status: String,
    cursor: String,
    job: Option<Job>,
    pending: Option<Action>,
    quitting: bool,
    find: bool,
    query: String,
    replacement: String,
    completions: Option<crate::completion::Suggestions>,
    palette: Option<String>,
    next: usize,
    focus_find: bool,
    focus_editor: bool,
    interpreter: Option<PathBuf>,
    revision: u64,
    highlight: Option<(String, egui::text::LayoutJob)>,
}

impl Workspace {
    fn new(ctx: &Context, path: PathBuf) -> Self {
        let mut v = Visuals::dark();
        v.panel_fill = PANEL;
        v.window_fill = EDITOR;
        v.extreme_bg_color = Color32::from_rgb(14, 17, 21);
        v.selection.bg_fill = Color32::from_rgb(33, 78, 69);
        v.selection.stroke.color = MINT;
        v.widgets.active.fg_stroke.color = MINT;
        v.widgets.hovered.fg_stroke.color = MINT;
        v.widgets.inactive.bg_fill = Color32::from_rgb(35, 42, 50);
        v.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(205, 214, 222);
        ctx.set_visuals(v);
        ctx.style_mut(|s| {
            s.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(36, 44, 53);
            s.visuals.widgets.inactive.fg_stroke.color = Color32::from_rgb(215, 223, 232);
            s.spacing.button_padding = vec2(9., 5.);
            s.spacing.item_spacing = vec2(7., 5.);
            s.text_styles
                .insert(TextStyle::Body, FontId::proportional(14.));
            s.text_styles
                .insert(TextStyle::Button, FontId::proportional(14.));
            s.text_styles
                .insert(TextStyle::Monospace, FontId::monospace(14.));
        });
        let file = path.is_file();
        let root = if file {
            path.parent().unwrap().to_owned()
        } else {
            path.clone()
        };
        let mut app = Self {
            root,
            explorer: true,
            status: "Ready".into(),
            ..Default::default()
        };
        if file {
            app.open(path)
        }
        app
    }

    fn error(&mut self, e: impl std::fmt::Display) {
        self.status = "Action failed".into();
        self.output = format!("Error: {e}");
        self.drawer = true;
    }
    fn activate(&mut self, i: usize) {
        self.active = i;
        self.jump = None;
        self.completions = None;
        if let Some(doc) = self.tabs.get(i) {
            self.tree.reveal(&self.root, &doc.path);
        }
        self.next = 0;
        self.focus_editor = true;
        self.cursor.clear();
    }
    fn open(&mut self, path: PathBuf) {
        let path = match path.canonicalize() {
            Ok(p) => p,
            Err(e) => return self.error(e),
        };
        if let Some(i) = self.tabs.iter().position(|t| t.path == path) {
            self.activate(i);
            return;
        }
        match Document::open(&path) {
            Ok(doc) => {
                self.tabs.push(doc);
                self.activate(self.tabs.len() - 1);
            }
            Err(e) => self.error(e),
        }
    }
    fn pick(&mut self, new: bool) {
        let dialog = rfd::FileDialog::new().set_directory(&self.root);
        let path = if new {
            dialog.set_title("Create a new file").save_file()
        } else {
            dialog.pick_file()
        };
        if let Some(path) = path {
            if new {
                if let Err(e) = fs::File::create_new(&path) {
                    return self.error(e);
                }
                self.tree.refresh();
            }
            self.open(path);
        }
    }
    fn save(&mut self) {
        if let Some(doc) = self.tabs.get_mut(self.active) {
            match doc.save() {
                Ok(()) => {
                    self.tree.refresh();
                    self.status = format!("Saved {}", doc.name())
                }
                Err(e) => self.error(e),
            }
        }
    }
    fn request(&mut self, ctx: &Context, action: Action) {
        let confirm = match action {
            Action::Close(i) => self.tabs[i].dirty(),
            Action::Quit | Action::Folder => {
                self.tabs.iter().any(Document::dirty) || self.job.is_some()
            }
            Action::Run => matches!(
                self.tabs[self.active].target,
                Some(Target::Upload | Target::Postgres | Target::MicroPython)
            ),
        };
        if confirm {
            self.pending = Some(action);
            ctx.request_repaint();
        } else {
            self.perform(ctx, action)
        }
    }
    fn perform(&mut self, ctx: &Context, action: Action) {
        match action {
            Action::Quit => {
                self.quitting = true;
                ctx.send_viewport_cmd(ViewportCommand::Close)
            }
            Action::Close(i) => {
                self.tabs.remove(i);
                self.revision += 1;
                let active = if i < self.active {
                    self.active - 1
                } else {
                    self.active.min(self.tabs.len().saturating_sub(1))
                };
                self.activate(active);
            }
            Action::Folder => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_directory(&self.root)
                    .pick_folder()
                {
                    *self = Self::new(ctx, path.canonicalize().unwrap_or(path));
                }
            }
            Action::Run => {
                if let Err(e) = self.start() {
                    self.error(e)
                }
            }
        }
    }
    fn start(&mut self) -> Result<()> {
        let doc = &mut self.tabs[self.active];
        let target = doc
            .target
            .ok_or("Choose a Python, SQL or PlatformIO source file")?;
        doc.save()?;
        self.tree.refresh();
        let mut settings = Settings::load(&self.root)?;
        if self.interpreter.is_some() {
            settings.python = self.interpreter.clone()
        }
        let cmd = target.command(&self.root, &doc.path, &settings)?;
        self.job = Some(Job::start(cmd)?);
        self.output = format!("{}  /  {}\n\n", target.label(), doc.name());
        self.drawer = true;
        self.status = "Running".into();
        Ok(())
    }

    fn show_palette(&mut self, ctx: &Context) {
        if self.pending.is_some() {
            self.palette = None;
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::P)) {
            self.palette = Some(String::new());
        }
        let Some(query) = self.palette.as_mut() else {
            return;
        };
        let mut action = None;
        let response = Modal::new(Id::new("commands")).show(ctx, |ui| {
            ui.set_width(385.);
            ui.colored_label(MINT, "COMMANDS");
            let r = ui.add(
                TextEdit::singleline(query)
                    .desired_width(f32::INFINITY)
                    .hint_text("Filter commands or enter a line number"),
            );
            r.request_focus();
            let mut items = vec![
                "Open folder",
                "Open file",
                "New file",
                "Quick open by path",
                "Search workspace text",
                "Toggle TODO list",
                "Toggle explorer",
                "Toggle output",
                "Save all",
            ];
            if !self.tabs.is_empty() {
                items.extend(["Reveal active file", "Find and replace", "Close active tab"])
            }
            if self.job.is_none() {
                items.extend(["Git status", "Git diff", "Git log"])
            }
            let filter = query.trim().to_lowercase();
            items.retain(|item| item.to_lowercase().contains(&filter));
            if !self.tabs.is_empty() && filter.parse::<usize>().is_ok() {
                items.insert(0, "Go to line")
            }
            if items.is_empty() {
                ui.label("No matching commands");
            }
            for (i, name) in items.into_iter().enumerate() {
                if ui.selectable_label(i == 0, name).clicked()
                    || (i == 0 && ctx.input(|i| i.key_pressed(Key::Enter)))
                {
                    action = Some(name)
                }
            }
        });
        let number = query.trim().parse::<usize>().ok();
        if action.is_some() || response.should_close() {
            self.palette = None;
        }
        match action {
            Some("Open folder") => self.request(ctx, Action::Folder),
            Some("Open file") => self.pick(false),
            Some("New file") => self.pick(true),
            Some("Toggle explorer") => self.explorer = !self.explorer,
            Some("Toggle output") => self.drawer = !self.drawer,
            Some("Toggle TODO list") => {
                self.tree.toggle_tasks();
                self.explorer = true;
            }
            Some("Quick open by path" | "Search workspace text") => {
                self.explorer = true;
                self.tree
                    .focus_search(action == Some("Search workspace text"));
            }
            Some("Reveal active file") => {
                self.explorer = true;
                self.tree.reveal(&self.root, &self.tabs[self.active].path);
            }
            Some("Go to line") => {
                self.jump = number;
                self.focus_editor = true;
            }
            Some("Find and replace") => {
                self.find = true;
                self.focus_find = true;
                self.next = 0;
            }
            Some("Close active tab") => self.request(ctx, Action::Close(self.active)),
            Some("Save all") => {
                for doc in &mut self.tabs {
                    if doc.dirty() {
                        if let Err(e) = doc.save() {
                            let name = doc.name();
                            self.error(format!("{name}: {e}"));
                            return;
                        }
                    }
                }
                self.tree.refresh();
                self.status = "Saved all".into()
            }
            Some(label @ ("Git status" | "Git diff" | "Git log")) => {
                let args: &[&str] = match label {
                    "Git status" => &["status", "--short", "--branch"],
                    "Git diff" => &["diff", "--no-ext-diff", "--no-textconv"],
                    _ => &["log", "--oneline", "-20"],
                };
                let mut cmd = std::process::Command::new("git");
                cmd.current_dir(&self.root)
                    .args(["--no-pager", "--no-optional-locks"])
                    .args(args);
                match Job::start(cmd) {
                    Ok(job) => {
                        self.job = Some(job);
                        self.drawer = true;
                        self.output = format!("{label}\n\n");
                        self.status = "Running".into()
                    }
                    Err(e) => self.error(e),
                }
            }
            _ => {}
        }
    }

    fn toolbar(&mut self, ctx: &Context) {
        let enabled = self.pending.is_none() && self.palette.is_none();
        if enabled {
            let text =
                ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::F));
            if text || ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::P)) {
                self.explorer = true;
                self.tree.focus_search(text);
            }
        }
        let key = |k| enabled && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, k));
        TopBottomPanel::top("tools")
            .exact_height(45.)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(RichText::new("✳  Spring").strong().size(19.).color(MINT));
                    ui.separator();
                    if ui.selectable_label(self.explorer, "Files").clicked() || key(Key::B) {
                        self.explorer = !self.explorer
                    }
                    if ui.button("Folder…").clicked() {
                        self.request(ctx, Action::Folder)
                    }
                    if ui.button("New").clicked() || key(Key::N) {
                        self.pick(true)
                    }
                    if ui.button("Open").clicked() || key(Key::O) {
                        self.pick(false)
                    }
                    if ui.button("Save").clicked() || key(Key::S) {
                        self.save()
                    }
                    if ui.button("Find").clicked() || key(Key::F) {
                        self.find = true;
                        self.focus_find = true;
                        self.next = 0;
                    }
                    if ui.selectable_label(self.drawer, "Output").clicked() || key(Key::J) {
                        self.drawer = !self.drawer
                    }
                    if ui.available_width() > 325.
                        && ui
                            .button("Commands…")
                            .on_hover_text("Ctrl+Shift+P")
                            .clicked()
                    {
                        self.palette = Some(String::new())
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(job) = &mut self.job {
                            if ui
                                .button(RichText::new("■  Stop").color(Color32::LIGHT_RED))
                                .clicked()
                            {
                                job.stop()
                            }
                        } else if let Some(doc) = self.tabs.get_mut(self.active) {
                            if let Some(target) = &mut doc.target {
                                let run = ui
                                    .add(
                                        Button::new(RichText::new("▶  Run").strong().color(PANEL))
                                            .fill(MINT),
                                    )
                                    .on_hover_text("Save and run trusted code (F5)")
                                    .clicked()
                                    || (enabled && ctx.input(|i| i.key_pressed(Key::F5)));
                                ComboBox::from_id_salt("target")
                                    .selected_text(target.label())
                                    .show_ui(ui, |ui| {
                                        for &t in Target::choices(&doc.path) {
                                            ui.selectable_value(target, t, t.label());
                                        }
                                    });
                                if run {
                                    self.request(ctx, Action::Run)
                                }
                            }
                        }
                    });
                });
            });
    }

    fn panels(&mut self, ctx: &Context) {
        TopBottomPanel::bottom("status")
            .exact_height(29.)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.colored_label(MINT, &self.status);
                    ui.separator();
                    let label = self
                        .interpreter
                        .as_deref()
                        .and_then(Path::to_str)
                        .unwrap_or("Python · Auto");
                    if ui
                        .button(label)
                        .on_hover_text("Choose Python executable for this session")
                        .clicked()
                    {
                        if let Some(p) =
                            rfd::FileDialog::new().set_directory(&self.root).pick_file()
                        {
                            self.interpreter = Some(p)
                        }
                    }
                    if self.interpreter.is_some() && ui.small_button("Reset").clicked() {
                        self.interpreter = None
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.colored_label(MUTED, "UTF-8");
                        ui.label(&self.cursor);
                    });
                });
            });
        if self.explorer {
            SidePanel::left("explorer")
                .default_width(275.)
                .width_range(245.0..=540.0)
                .show(ctx, |ui| {
                    let active = self.tabs.get(self.active).map(|d| d.path.as_path());
                    if let Some((path, line)) = self.tree.show(ui, &self.root, active) {
                        self.open(path.clone());
                        if self.tabs.get(self.active).is_some_and(|d| d.path == path) {
                            self.jump = line
                        }
                    }
                });
        }
        if self.drawer {
            TopBottomPanel::bottom("log")
                .resizable(true)
                .default_height(222.)
                .min_height(70.)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.colored_label(MINT, "OUTPUT");
                        if ui.small_button("Copy").clicked() {
                            ctx.copy_text(self.output.clone())
                        }
                        if ui.small_button("Clear").clicked() {
                            self.output.clear()
                        }
                        if ui.small_button("Hide").clicked() {
                            self.drawer = false
                        }
                    });
                    ui.separator();
                    ScrollArea::both()
                        .auto_shrink([false, false])
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            ui.monospace(&self.output);
                        });
                });
        }
    }
    fn editor(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if self.tabs.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.28);
                ui.label(RichText::new("Spring IDE").size(30.).strong().color(MINT));
                ui.add_space(8.);
                ui.label("Open a file from the explorer or start a new project.");
                ui.add_space(15.);
                if ui.button("Open folder…").clicked() {
                    self.request(&ctx, Action::Folder)
                }
                if ui.button("New file…").clicked() {
                    self.pick(true)
                }
                ui.add_space(15.);
                ui.colored_label(
                    MUTED,
                    "Python   /   PostgreSQL   /   SQLite   /   PlatformIO",
                );
            });
            return;
        }
        let mut close = None;
        ScrollArea::horizontal().id_salt("tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                for i in 0..self.tabs.len() {
                    let doc = &self.tabs[i];
                    let title = format!("{}{}", doc.name(), if doc.dirty() { " •" } else { "" });
                    if ui
                        .selectable_label(i == self.active, title)
                        .on_hover_text(doc.path.display().to_string())
                        .clicked()
                    {
                        self.activate(i)
                    }
                    if ui.small_button("×").clicked() {
                        close = Some(i)
                    }
                    ui.separator();
                }
            });
        });
        if self.pending.is_none()
            && self.palette.is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::W))
        {
            close = Some(self.active)
        }
        if let Some(i) = close {
            self.request(&ctx, Action::Close(i));
            return;
        }
        ui.separator();
        let doc = &mut self.tabs[self.active];
        ui.horizontal_wrapped(|ui| {
            for part in doc
                .path
                .ancestors()
                .take_while(|p| p.starts_with(&self.root))
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
            {
                if part != self.root {
                    ui.colored_label(MUTED, "›");
                }
                let name = part
                    .file_name()
                    .unwrap_or(part.as_os_str())
                    .to_string_lossy();
                if ui
                    .add(
                        Button::new(RichText::new(name).size(13.).color(if part == doc.path {
                            MINT
                        } else {
                            MUTED
                        }))
                        .frame(false),
                    )
                    .on_hover_text("Reveal in explorer")
                    .clicked()
                {
                    self.explorer = true;
                    self.tree.reveal(&self.root, part);
                }
            }
            if !doc.path.starts_with(&self.root) {
                ui.colored_label(MUTED, doc.path.display().to_string());
            }
        });
        let mut search = false;
        if self.find {
            ui.horizontal(|ui| {
                let r = ui.add(
                    TextEdit::singleline(&mut self.query)
                        .desired_width(135.)
                        .hint_text("Find in file"),
                );
                if self.focus_find {
                    r.request_focus();
                    self.focus_find = false
                }
                if r.changed() {
                    self.next = 0
                }
                search = ui.button("Next").clicked()
                    || (r.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter)));
                ui.add(
                    TextEdit::singleline(&mut self.replacement)
                        .desired_width(105.)
                        .hint_text("Replace with"),
                );
                if ui
                    .add_enabled(!self.query.is_empty(), Button::new("Replace all"))
                    .clicked()
                {
                    let n = doc.text.matches(&self.query).count();
                    doc.text = doc.text.replace(&self.query, &self.replacement);
                    self.status = format!("{n} replacements");
                    self.next = 0;
                }
                if ui.button("Close").clicked() || ctx.input(|i| i.key_pressed(Key::Escape)) {
                    self.find = false;
                    self.focus_editor = true
                }
            });
        }
        let id = Id::new(("editor", &doc.path, self.revision));
        let mut selection = self.jump.take().map(|line| {
            let start = doc
                .text
                .split_inclusive('\n')
                .take(line.saturating_sub(1))
                .map(str::len)
                .sum::<usize>();
            let index = doc.text[..start].chars().count();
            let end = index
                + doc.text[start..]
                    .lines()
                    .next()
                    .unwrap_or("")
                    .chars()
                    .count();
            CCursorRange::two(CCursor::new(index), CCursor::new(end))
        });
        if search && !self.query.is_empty() {
            let start = doc
                .text
                .get(self.next..)
                .and_then(|s| s.find(&self.query))
                .map(|i| i + self.next)
                .or_else(|| doc.text.find(&self.query));
            if let Some(start) = start {
                let i = doc.text[..start].chars().count();
                self.next = start + self.query.len();
                selection = Some(CCursorRange::two(
                    CCursor::new(i),
                    CCursor::new(i + self.query.chars().count()),
                ));
                self.status = "Match".into();
            } else {
                self.status = "No match".into()
            }
        }
        let complete = ctx.memory(|m| m.has_focus(id))
            && ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Space));
        if ctx.input(|i| i.key_pressed(Key::Escape)) || self.find || self.palette.is_some() {
            self.completions = None
        }
        if let Some(suggestions) = self.completions.take() {
            let mut picked = None;
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(MUTED, "Paths");
                for item in &suggestions.items {
                    if ui.button(item).clicked() {
                        picked = Some(item.clone());
                    }
                }
            });
            if let Some(item) = picked {
                doc.text
                    .replace_range(suggestions.start..suggestions.end, &item);
                let index = doc.text[..suggestions.start + item.len()].chars().count();
                selection = Some(CCursorRange::one(CCursor::new(index)));
            } else {
                self.completions = Some(suggestions)
            }
        }
        let ext = doc.path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let mut layout = |ui: &Ui, text: &str, _: f32| {
            let job = if text.len() < 128 * 1024 {
                // Reuse tokens while the cursor blinks or a background command streams output.
                match &self.highlight {
                    Some((lang, job)) if lang == ext && job.text == text => job.clone(),
                    _ => {
                        let parsed = syntax::layout(text, ext, 15.);
                        self.highlight = Some((ext.to_string(), parsed.clone()));
                        parsed
                    }
                }
            } else {
                egui::text::LayoutJob::simple(
                    text.to_owned(),
                    FontId::monospace(15.),
                    Color32::LIGHT_GRAY,
                    f32::INFINITY,
                )
            };
            ui.fonts(|f| f.layout_job(job))
        };
        ui.add_space(6.);
        ScrollArea::both()
            .id_salt(id)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let width = ui.available_width();
                let height = ui.available_height();
                ui.horizontal_top(|ui| {
                    let gutter = ui.allocate_space(vec2(42., height)).1;
                    let mut out = TextEdit::multiline(&mut doc.text)
                        .code_editor()
                        .id(id)
                        .desired_width((width - 55.).max(200.))
                        .min_size(vec2(width - 55., height))
                        .frame(false)
                        .layouter(&mut layout)
                        .show(ui);
                    if self.focus_editor {
                        out.response.request_focus();
                        self.focus_editor = false
                    }
                    for (i, row) in out.galley.rows.iter().enumerate() {
                        let y = out.galley_pos.y + row.rect.top();
                        if y > ui.clip_rect().bottom() {
                            break;
                        }
                        if y + 20. >= ui.clip_rect().top() {
                            ui.painter().text(
                                pos2(gutter.right() - 6., y),
                                Align2::RIGHT_TOP,
                                (i + 1).to_string(),
                                FontId::monospace(15.),
                                MUTED,
                            );
                        }
                    }
                    if let Some(range) = selection {
                        let rect = out
                            .galley
                            .pos_from_ccursor(range.primary)
                            .translate(out.galley_pos.to_vec2());
                        ui.scroll_to_rect(rect, Some(Align::Center));
                        out.state.cursor.set_char_range(Some(range));
                        out.state.store(&ctx, id);
                        out.response.request_focus();
                    }
                    if let Some(range) = out.cursor_range {
                        if out.response.changed() || complete {
                            let cursor = range.primary.ccursor.index;
                            self.completions = crate::completion::paths(
                                &self.root, &doc.path, &doc.text, cursor, complete,
                            );
                            ctx.request_repaint();
                        } else if out.response.clicked()
                            || selection.is_some()
                            || ctx.input(|i| {
                                [
                                    Key::ArrowLeft,
                                    Key::ArrowRight,
                                    Key::ArrowDown,
                                    Key::ArrowUp,
                                    Key::Home,
                                    Key::End,
                                ]
                                .iter()
                                .any(|k| i.key_pressed(*k))
                            })
                        {
                            self.completions = None;
                        }
                        self.cursor = format!(
                            "Ln {}   Col {}",
                            range.primary.rcursor.row + 1,
                            range.primary.rcursor.column + 1
                        );
                    }
                });
            });
    }
}

impl eframe::App for Workspace {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if let Some(job) = &mut self.job {
            if job.poll(&mut self.output) {
                self.job = None;
                self.status = "Finished".into()
            }
            ctx.request_repaint_after(Duration::from_millis(40));
        }
        if !self.quitting
            && ctx.input(|i| i.viewport().close_requested())
            && (self.job.is_some() || self.tabs.iter().any(Document::dirty))
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.pending = Some(Action::Quit);
        }
        if let Some(action) = self.pending {
            Modal::new(Id::new("confirm")).show(ctx, |ui| {
                let running = matches!(action, Action::Run);
                ui.heading(if running {
                    "Confirm execution"
                } else {
                    "Discard changes?"
                });
                ui.label(match action {
                    Action::Run => format!(
                        "Save and run {} with {}?",
                        self.tabs[self.active].name(),
                        self.tabs[self.active].target.unwrap().label()
                    ),
                    Action::Close(i) => {
                        format!("Unsaved changes to {} will be lost.", self.tabs[i].name())
                    }
                    _ => "Unsaved changes will be lost and running tasks stopped.".to_string(),
                });
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() || ctx.input(|i| i.key_pressed(Key::Escape)) {
                        self.pending = None
                    }
                    if ui
                        .button(if running {
                            "Run"
                        } else {
                            "Discard and continue"
                        })
                        .clicked()
                    {
                        self.pending = None;
                        self.perform(ctx, action);
                    }
                });
            });
            if self.pending.is_none() {
                ctx.request_repaint();
                return;
            }
        }
        self.show_palette(ctx);
        self.toolbar(ctx);
        self.panels(ctx);
        CentralPanel::default()
            .frame(Frame::new().fill(EDITOR).inner_margin(9))
            .show(ctx, |ui| self.editor(ui));
    }
}
