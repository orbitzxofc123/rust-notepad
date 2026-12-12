#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod updater;
mod font_lab;
use eframe::egui;
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use std::{fs, path::PathBuf, time::{Duration, Instant}};

const SECURITY_NOTICE: &str = "Microsoft Defender reportedly flagged the v0.2.0 installer. SmartScreen may also warn about unsigned releases. We are investigating and exploring code signing and Microsoft's file review process. A false positive has not been confirmed. Do not run flagged files or disable security protection.";
const ADVISORY_URL: &str = "https://github.com/orbitzxofc123/rust-notepad#security-advisory";

fn app_icon() -> egui::IconData {
    let image = image::load_from_memory(include_bytes!("../assets/rusty-notepad.png"))
        .expect("Bundled app icon must be a valid PNG").into_rgba8();
    let (width, height) = image.dimensions();
    egui::IconData { rgba: image.into_raw(), width, height }
}

struct Document {
    id: u64,
    text: String,
    saved: String,
    path: Option<PathBuf>,
    crlf: bool,
    bom: bool,
}
impl Document {
    fn new(id: u64) -> Self {
        Self { id, text: String::new(), saved: String::new(), path: None, crlf: cfg!(windows), bom: false }
    }
    fn dirty(&self) -> bool { self.text != self.saved }
    fn name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Untitled".into())
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([960.0, 650.0])
            .with_min_inner_size([420.0, 260.0])
            .with_icon(app_icon()),
        ..Default::default()
    };
    eframe::run_native("Rusty Notepad", options, Box::new(|cc| {
        cc.egui_ctx.set_visuals(egui::Visuals::light());
        let mut app = Notepad::default();
        if let Some(path) = std::env::args_os().nth(1) {
            app.load(PathBuf::from(path));
        }
        let icon = app_icon();
        app.logo = Some(cc.egui_ctx.load_texture("rusty-logo", egui::ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba), egui::TextureOptions::LINEAR));
        app.fonts.restore(&cc.egui_ctx);
        app.splash_start = Instant::now();
        Ok(Box::new(app))
    }))
}

struct Notepad {
    docs: Vec<Document>,
    active: usize,
    next_id: u64,
    logo: Option<egui::TextureHandle>,
    splash_start: Instant,
    security_notice_open: bool,
    started_updates: bool,
    dark: bool,
    wrap: bool,
    font_size: f32,
    fonts: font_lab::FontLab,
    focus_editor: bool,
    allow_close: bool,
    status: String,
    update_task: Option<std::sync::mpsc::Receiver<updater::Event>>,
    update_available: Option<updater::Update>,
    update_message: String,
    update_window: bool,
    downloaded_installer: Option<PathBuf>,
}

impl Default for Notepad {
    fn default() -> Self {
        Self {
            docs: vec![Document::new(0)], active: 0, next_id: 1,
            logo: None, splash_start: Instant::now(), security_notice_open: true, started_updates: false,
            dark: false, wrap: true, font_size: 16.0, focus_editor: true,
            fonts: font_lab::FontLab::default(),
            allow_close: false, status: "Ready".into(),
            update_task: None, update_available: None, update_message: String::new(),
            update_window: false, downloaded_installer: None,
        }
    }
}

impl Notepad {
    fn check_updates(&mut self, ctx: &egui::Context, manual: bool) {
        if manual { self.update_window = true; }
        if self.update_task.is_some() { return; }
        if !cfg!(windows) { self.update_message = "Updates are available on Windows only.".into(); return; }
        self.update_available = None;
        self.downloaded_installer = None;
        self.update_message = "Checking for updates...".into();
        self.update_task = Some(updater::check_async(ctx));
    }

    fn update_ui(&mut self, ctx: &egui::Context) {
        use std::sync::mpsc::TryRecvError;
        let event = self.update_task.as_ref().map(|rx| rx.try_recv());
        match event {
            Some(Ok(event)) => {
                self.update_task = None;
                match event {
                    updater::Event::Checked(Ok(Some(update))) => {
                        self.update_message = format!("Version {} is available.", update.version);
                        self.update_available = Some(update);
                        self.update_window = true;
                    }
                    updater::Event::Checked(Ok(None)) => self.update_message = "You're up to date.".into(),
                    updater::Event::Checked(Err(e)) => self.update_message = format!("Update check failed: {e}"),
                    updater::Event::Downloaded(Ok(path)) => {
                        self.downloaded_installer = Some(path);
                        self.update_message = "Download verified. Ready to install.".into();
                        self.update_window = true;
                    }
                    updater::Event::Downloaded(Err(e)) => self.update_message = format!("Download failed: {e}"),
                }
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.update_task = None;
                self.update_message = "Update worker stopped unexpectedly.".into();
            }
            Some(Err(TryRecvError::Empty)) => ctx.request_repaint_after(std::time::Duration::from_millis(250)),
            None => {}
        }
        let mut open = self.update_window;
        let mut download = false;
        let mut install = false;
        egui::Window::new("Software update").open(&mut open).collapsible(false).resizable(true).show(ctx, |ui| {
            ui.label(format!("Installed version: {}", env!("CARGO_PKG_VERSION")));
            ui.label(&self.update_message);
            if self.update_available.is_some() && self.downloaded_installer.is_none() && self.update_task.is_none() {
                download = ui.button("Download update").clicked();
            }
            if self.downloaded_installer.is_some() {
                ui.label("This updates your existing installation. Rusty Notepad will close, then the installer will open. Save every open document first.");
                install = ui.button("Apply update to existing app").clicked();
            }
        });
        self.update_window = open;
        if download {
            if let Some(update) = self.update_available.clone() {
                self.update_message = "Downloading and verifying installer...".into();
                self.update_task = Some(updater::download_async(ctx, update));
            }
        }
        if install && self.confirm_all() {
            if let Some(path) = &self.downloaded_installer {
                match std::process::Command::new(path).arg("/NORESTART").spawn() {
                    Ok(_) => { self.allow_close = true; ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
                    Err(e) => self.update_message = format!("Could not launch installer: {e}"),
                }
            }
        }
    }

    fn dirty(&self) -> bool { self.docs.iter().any(Document::dirty) }
    fn name(&self) -> String { self.docs[self.active].name() }
    fn error(&mut self, message: String) {
        self.status = message.clone();
        MessageDialog::new().set_title("Rusty Notepad").set_level(MessageLevel::Error).set_description(&message).show();
    }
    fn confirm_discard(&mut self) -> bool {
        if !self.docs[self.active].dirty() { return true; }
        match MessageDialog::new().set_title("Unsaved changes")
            .set_description(format!("Save changes to {}?", self.name()))
            .set_buttons(MessageButtons::YesNoCancel).show() {
            MessageDialogResult::Yes => self.save(false),
            MessageDialogResult::No => true,
            _ => false,
        }
    }
    fn confirm_all(&mut self) -> bool {
        let previous = self.active;
        for i in 0..self.docs.len() {
            self.active = i;
            if !self.confirm_discard() { self.focus_editor = true; return false; }
        }
        self.active = previous;
        true
    }
    fn new_document(&mut self) {
        let id = self.next_id;
        self.next_id += 1;
        self.docs.push(Document::new(id));
        self.active = self.docs.len() - 1;
        self.focus_editor = true;
        self.status = "New tab".into();
    }
    fn close_tab(&mut self, index: usize) {
        let previous = self.active;
        self.active = index;
        if !self.confirm_discard() { self.active = previous; return; }
        self.docs.remove(index);
        if self.docs.is_empty() {
            self.new_document();
        } else {
            self.active = if previous > index { previous - 1 } else { previous.min(self.docs.len() - 1) };
        }
        self.focus_editor = true;
    }
    fn open(&mut self) {
        if let Some(paths) = FileDialog::new()
            .add_filter("Text files", &["txt", "log", "md", "csv", "rs", "json", "toml"])
            .add_filter("All files", &["*"]).pick_files() {
            for path in paths { self.load(path); }
        }
    }
    fn load(&mut self, path: PathBuf) {
        if let Some(i) = self.docs.iter().position(|d| d.path.as_ref() == Some(&path)) {
            self.active = i; self.focus_editor = true; return;
        }
        match fs::read_to_string(&path) {
            Ok(raw) => {
                let current = &self.docs[self.active];
                if current.path.is_some() || current.dirty() || !current.text.is_empty() { self.new_document(); }
                let doc = &mut self.docs[self.active];
                doc.bom = raw.starts_with('\u{feff}');
                doc.crlf = raw.contains("\r\n");
                doc.text = raw.strip_prefix('\u{feff}').unwrap_or(&raw).replace("\r\n", "\n");
                doc.saved = doc.text.clone();
                doc.path = Some(path);
                self.focus_editor = true;
                self.status = "Opened".into();
            }
            Err(e) => self.error(format!("Could not open file: {e}")),
        }
    }
    fn save(&mut self, save_as: bool) -> bool {
        let doc = &self.docs[self.active];
        let path = if save_as || doc.path.is_none() {
            let name = if doc.path.is_some() { doc.name() } else { "Untitled.txt".into() };
            let mut dialog = FileDialog::new().set_file_name(&name)
                .add_filter("Text files", &["txt"]).add_filter("All files", &["*"]);
            if let Some(dir) = doc.path.as_ref().and_then(|p| p.parent()) { dialog = dialog.set_directory(dir); }
            match dialog.save_file() { Some(p) => p, None => return false }
        } else { doc.path.clone().unwrap() };
        if self.docs.iter().enumerate().any(|(i, d)| i != self.active && d.path.as_ref() == Some(&path)) {
            self.error("That file is already open in another tab.".into()); return false;
        }
        let mut data = if doc.crlf { doc.text.replace('\n', "\r\n") } else { doc.text.clone() };
        if doc.bom { data.insert(0, '\u{feff}'); }
        match fs::write(&path, data.as_bytes()) {
            Ok(()) => {
                let doc = &mut self.docs[self.active];
                doc.saved = doc.text.clone(); doc.path = Some(path);
                self.status = "Saved".into(); true
            }
            Err(e) => { self.error(format!("Could not save file: {e}")); false }
        }
    }
    fn close(&mut self, ctx: &egui::Context) {
        if self.confirm_all() {
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
    fn splash(&self, ctx: &egui::Context) {
        let progress = (self.splash_start.elapsed().as_secs_f32() / 3.0).clamp(0.0, 1.0);
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(egui::Color32::from_rgb(24, 25, 29))).show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space((ui.available_height() - 270.0).max(0.0) * 0.5);
                if let Some(logo) = &self.logo { ui.add(egui::Image::new(logo).fit_to_exact_size(egui::vec2(112.0,112.0))); }
                ui.add_space(18.0);
                ui.label(egui::RichText::new("Rusty Notepad").size(34.0).strong().color(egui::Color32::WHITE));
                ui.label(egui::RichText::new("A little lighter. A little faster.").size(15.0).color(egui::Color32::from_gray(180)));
                ui.add_space(30.0);
                ui.add(egui::ProgressBar::new(progress).desired_width(230.0).fill(egui::Color32::from_rgb(223, 106, 43)));
                ui.add_space(10.0);
                ui.label(egui::RichText::new(format!("Starting up  •  v{}", env!("CARGO_PKG_VERSION"))).color(egui::Color32::from_gray(180)));
            });
        });
        ctx.request_repaint_after(Duration::from_millis(16));
    }
    fn notice(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(24.0);
                if let Some(logo) = &self.logo { ui.add(egui::Image::new(logo).fit_to_exact_size(egui::vec2(48.0,48.0))); }
                ui.heading("Rusty Notepad");
            });
        });
        egui::Window::new("Windows Security Notice").anchor(egui::Align2::CENTER_CENTER, [0.0,0.0])
            .collapsible(false).resizable(false).default_width(430.0).show(ctx, |ui| {
                ui.heading("A message from the developers");
                ui.add_space(8.0);
                ui.label(SECURITY_NOTICE);
                ui.hyperlink_to("Read the latest advisory on GitHub", ADVISORY_URL);
                ui.add_space(12.0);
                if ui.button("OK").clicked() { self.security_notice_open = false; }
            });
    }

}

impl eframe::App for Notepad {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close && self.dirty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.close(ctx);
        }
        if self.splash_start.elapsed() < Duration::from_secs(3) { self.splash(ctx); return; }
        if self.security_notice_open { self.notice(ctx); return; }
        if !self.started_updates { self.started_updates = true; if cfg!(windows) { self.check_updates(ctx, false); } }
        let (new, open, save_as, save, close_tab) = ctx.input_mut(|i| (
            i.consume_key(egui::Modifiers::COMMAND, egui::Key::T) || i.consume_key(egui::Modifiers::COMMAND, egui::Key::N),
            i.consume_key(egui::Modifiers::COMMAND, egui::Key::O),
            i.consume_key(egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT), egui::Key::S),
            i.consume_key(egui::Modifiers::COMMAND, egui::Key::S),
            i.consume_key(egui::Modifiers::COMMAND, egui::Key::W),
        ));
        if close_tab { self.close_tab(self.active); }
        if new { self.new_document(); }
        if open { self.open(); }
        if save_as { self.save(true); } else if save { self.save(false); }

        egui::TopBottomPanel::top("menu").show(ctx, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                if let Some(logo) = &self.logo { ui.add(egui::Image::new(logo).fit_to_exact_size(egui::vec2(18.0,18.0))); }
                ui.menu_button("File", |ui| {
                    if ui.button("New tab             Ctrl+T").clicked() { ui.close(); self.new_document(); }
                    if ui.button("Open...            Ctrl+O").clicked() { ui.close(); self.open(); }
                    if ui.button("Save                Ctrl+S").clicked() { ui.close(); self.save(false); }
                    if ui.button("Save as...   Ctrl+Shift+S").clicked() { ui.close(); self.save(true); }
                    ui.separator();
                    if ui.button("Close tab           Ctrl+W").clicked() { ui.close(); self.close_tab(self.active); }
                    if ui.button("Exit").clicked() { ui.close(); self.close(ctx); }
                });
                ui.menu_button("Help", |ui| {
                    ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                    if ui.button("Check for updates...").clicked() { ui.close(); self.check_updates(ctx, true); }
                    if ui.button("Windows Security Notice").clicked() { ui.close(); self.security_notice_open = true; }
                });
                ui.menu_button("View", |ui| {
                    if ui.checkbox(&mut self.dark, "Dark mode").changed() {
                        ctx.set_visuals(if self.dark { egui::Visuals::dark() } else { egui::Visuals::light() });
                    }
                    ui.checkbox(&mut self.wrap, "Word wrap");
                    ui.separator();
                    ui.add(egui::Slider::new(&mut self.font_size, 10.0..=32.0).text("Font size"));
                    if ui.button("Reset zoom").clicked() { self.font_size = 16.0; }
                    ui.separator();
                    if ui.button("Font Lab...").clicked() { self.fonts.open = true; ui.close(); }
                });
            });
        });

        egui::TopBottomPanel::top("tabs").show(ctx, |ui| {
            let mut select = None;
            let mut close = None;
            let mut add = false;
            ui.horizontal(|ui| {
                egui::ScrollArea::horizontal().id_salt("tab-scroll").show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (i, doc) in self.docs.iter().enumerate() {
                            ui.push_id(doc.id, |ui| {
                                let label = format!("{}{}", if doc.dirty() { "• " } else { "" }, doc.name());
                                if ui.selectable_label(i == self.active, label).clicked() { select = Some(i); }
                                if ui.small_button("×").on_hover_text("Close tab").clicked() { close = Some(i); }
                                ui.separator();
                            });
                        }
                        add = ui.button("+").on_hover_text("New tab (Ctrl+T)").clicked();
                    });
                });
            });
            if let Some(i) = select { self.active = i; self.focus_editor = true; }
            if let Some(i) = close { self.close_tab(i); }
            if add { self.new_document(); }
        });

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            let doc = &self.docs[self.active];
            ui.horizontal_wrapped(|ui| {
                ui.label(&self.status);
                ui.separator();
                ui.label(format!("{} lines", doc.text.bytes().filter(|&b| b == b'\n').count() + 1));
                ui.separator();
                ui.label(format!("{} words", doc.text.split_whitespace().count()));
                ui.separator();
                ui.label(format!("{} characters", doc.text.chars().count()));
                ui.separator();
                ui.label(if doc.crlf { "Windows (CRLF)" } else { "Unix (LF)" });
                ui.separator();
                ui.label(if doc.bom { "UTF-8 BOM" } else { "UTF-8" });
            });
        });

        self.fonts.show(ctx);
        let editor_font = self.fonts.font_id(self.font_size);
        egui::CentralPanel::default().show(ctx, |ui| {
            let size = ui.available_size();
            egui::ScrollArea::new([!self.wrap, true]).auto_shrink([false, false]).show(ui, |ui| {
                let width = if self.wrap { size.x.max(1.0) } else { f32::INFINITY };
                let rows = (size.y / (self.font_size * 1.3)).floor().max(1.0) as usize;
                let doc = &mut self.docs[self.active];
                let response = ui.add(egui::TextEdit::multiline(&mut doc.text)
                    .id(egui::Id::new(("editor", doc.id)))
                    .font(editor_font.clone())
                    .desired_width(width).desired_rows(rows).frame(false));
                if self.focus_editor { response.request_focus(); self.focus_editor = false; }
                if response.changed() { self.status = "Editing".into(); }
            });
        });
        self.update_ui(ctx);
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!("{}{} - Rusty Notepad", if self.docs[self.active].dirty() { "*" } else { "" }, self.name())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_tabs_preserve_content_and_identity() {
        let mut app = Notepad::default();
        app.docs[0].text = "First document".into();
        app.new_document();
        app.docs[1].text = "Second document".into();
        assert_eq!(app.docs[0].text, "First document");
        assert_ne!(app.docs[0].id, app.docs[1].id);
        assert!(app.dirty());
    }
    #[test]
    fn closing_clean_tabs_leaves_an_editor() {
        let mut app = Notepad::default();
        app.new_document();
        app.close_tab(0);
        assert_eq!(app.docs.len(), 1);
        assert_eq!(app.active, 0);
        app.close_tab(0);
        assert_eq!(app.docs.len(), 1);
        assert!(!app.dirty());
    }
}
