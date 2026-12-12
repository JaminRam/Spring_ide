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
    collections::HashMap,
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
    tree: HashMap<PathBuf, Vec<(PathBuf, bool)>>,
    output: String,
    status: String,
    cursor: String,
    job: Option<Job>,
    pending: Option<Action>,
    quitting: bool,
    find: bool,
    query: String,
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
                self.tree.clear();
            }
            self.open(path);
        }
    }
    fn save(&mut self) {
        if let Some(doc) = self.tabs.get_mut(self.active) {
            match doc.save() {
                Ok(()) => self.status = format!("Saved {}", doc.name()),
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
                    *self = Self::new(ctx, path);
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

    fn toolbar(&mut self, ctx: &Context) {
        let enabled = self.pending.is_none();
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

    fn directory(&mut self, ui: &mut Ui, dir: &Path, depth: usize) {
        if depth > 30 {
            return;
        }
        let entries = self
            .tree
            .entry(dir.to_owned())
            .or_insert_with(|| {
                let mut list = Vec::new();
                if let Ok(files) = fs::read_dir(dir) {
                    for file in files.flatten() {
                        if matches!(
                            file.file_name().to_str(),
                            Some(
                                ".git"
                                    | "target"
                                    | ".pio"
                                    | ".venv"
                                    | "__pycache__"
                                    | "node_modules"
                            )
                        ) {
                            continue;
                        }
                        if let Ok(kind) = file.file_type() {
                            if !kind.is_symlink() {
                                list.push((file.path(), kind.is_dir()))
                            }
                        }
                    }
                }
                list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
                list
            })
            .clone();
        for (path, folder) in entries {
            let name = path.file_name().unwrap().to_string_lossy();
            if folder {
                CollapsingHeader::new(RichText::new(name.as_ref()).strong())
                    .id_salt(&path)
                    .show(ui, |ui| self.directory(ui, &path, depth + 1));
            } else {
                let selected = self.tabs.get(self.active).is_some_and(|d| d.path == path);
                let color = match path.extension().and_then(|s| s.to_str()) {
                    Some("py") => Color32::from_rgb(137, 196, 247),
                    Some("sql") => Color32::from_rgb(198, 168, 255),
                    Some("c" | "cpp" | "ino" | "h") => MINT,
                    _ => Color32::LIGHT_GRAY,
                };
                if ui
                    .selectable_label(selected, RichText::new(format!("    {name}")).color(color))
                    .clicked()
                {
                    self.open(path)
                }
            }
        }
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
                .default_width(220.)
                .width_range(140.0..=400.0)
                .show(ctx, |ui| {
                    ui.add_space(9.);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("EXPLORER").size(12.).strong().color(MUTED));
                        if ui.small_button("Refresh").clicked() {
                            self.tree.clear()
                        }
                    });
                    ui.add_space(7.);
                    ui.strong(self.root.file_name().unwrap_or_default().to_string_lossy())
                        .on_hover_text(self.root.display().to_string());
                    ui.separator();
                    ScrollArea::both().show(ui, |ui| self.directory(ui, &self.root.clone(), 0));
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
        if self.pending.is_none() && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::W)) {
            close = Some(self.active)
        }
        if let Some(i) = close {
            self.request(&ctx, Action::Close(i));
            return;
        }
        ui.separator();
        let doc = &mut self.tabs[self.active];
        ui.label(
            RichText::new(
                doc.path
                    .strip_prefix(&self.root)
                    .unwrap_or(&doc.path)
                    .display()
                    .to_string(),
            )
            .size(12.)
            .color(MUTED),
        );
        let mut search = false;
        if self.find {
            ui.horizontal(|ui| {
                let r = ui.add(TextEdit::singleline(&mut self.query).hint_text("Find in file"));
                if self.focus_find {
                    r.request_focus();
                    self.focus_find = false
                }
                if r.changed() {
                    self.next = 0
                }
                search = ui.button("Next").clicked()
                    || (r.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter)));
                if ui.button("Close").clicked() || ctx.input(|i| i.key_pressed(Key::Escape)) {
                    self.find = false;
                    self.focus_editor = true
                }
            });
        }
        let id = Id::new(("editor", &doc.path, self.revision));
        let mut selection = None;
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
        self.toolbar(ctx);
        self.panels(ctx);
        CentralPanel::default()
            .frame(Frame::new().fill(EDITOR).inner_margin(9))
            .show(ctx, |ui| self.editor(ui));
    }
}
