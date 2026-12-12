#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod updater;
use eframe::egui;
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use std::{fs, path::PathBuf};

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([960.0, 650.0])
            .with_min_inner_size([420.0, 260.0]),
        ..Default::default()
    };
    eframe::run_native("Rust Notepad", options, Box::new(|cc| {
        cc.egui_ctx.set_visuals(egui::Visuals::light());
        let mut app = Notepad::default();
        if let Some(path) = std::env::args_os().nth(1) {
            app.load(PathBuf::from(path));
        }
        if cfg!(windows) { app.check_updates(&cc.egui_ctx, false); }
        Ok(Box::new(app))
    }))
}

struct Notepad {
    text: String,
    saved: String,
    path: Option<PathBuf>,
    dark: bool,
    wrap: bool,
    font_size: f32,
    crlf: bool,
    bom: bool,
    generation: u64,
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
            text: String::new(), saved: String::new(), path: None,
            dark: false, wrap: true, font_size: 16.0, crlf: cfg!(windows),
            bom: false, generation: 0, focus_editor: true,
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
                ui.label("Notepad will close before the installer updates it. Save any open work first.");
                install = ui.button("Install and close Notepad").clicked();
            }
        });
        self.update_window = open;
        if download {
            if let Some(update) = self.update_available.clone() {
                self.update_message = "Downloading and verifying installer...".into();
                self.update_task = Some(updater::download_async(ctx, update));
            }
        }
        if install && self.confirm_discard() {
            if let Some(path) = &self.downloaded_installer {
                match std::process::Command::new(path).arg("/NORESTART").spawn() {
                    Ok(_) => { self.allow_close = true; ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
                    Err(e) => self.update_message = format!("Could not launch installer: {e}"),
                }
            }
        }
    }

    fn dirty(&self) -> bool { self.text != self.saved }

    fn name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".into())
    }

    fn error(&mut self, message: String) {
        self.status = message.clone();
        MessageDialog::new().set_title("Rust Notepad")
            .set_level(MessageLevel::Error).set_description(&message).show();
    }

    fn confirm_discard(&mut self) -> bool {
        if !self.dirty() { return true; }
        let result = MessageDialog::new()
            .set_title("Unsaved changes")
            .set_description(format!("Save changes to {}?", self.name()))
            .set_buttons(MessageButtons::YesNoCancel).show();
        match result {
            MessageDialogResult::Yes => self.save(false),
            MessageDialogResult::No => true,
            _ => false,
        }
    }

    fn new_document(&mut self) {
        if !self.confirm_discard() { return; }
        self.text.clear(); self.saved.clear(); self.path = None;
        self.crlf = cfg!(windows); self.bom = false;
        self.generation += 1; self.focus_editor = true;
        self.status = "New document".into();
    }

    fn open(&mut self) {
        if !self.confirm_discard() { return; }
        if let Some(path) = FileDialog::new()
            .add_filter("Text files", &["txt", "log", "md", "csv", "rs", "json", "toml"])
            .add_filter("All files", &["*"]).pick_file() {
            self.load(path);
        }
    }

    fn load(&mut self, path: PathBuf) {
        match fs::read_to_string(&path) {
            Ok(raw) => {
                self.bom = raw.starts_with('\u{feff}');
                self.crlf = raw.contains("\r\n");
                self.text = raw.strip_prefix('\u{feff}').unwrap_or(&raw)
                    .replace("\r\n", "\n");
                self.saved = self.text.clone(); self.path = Some(path);
                self.generation += 1; self.focus_editor = true;
                self.status = "Opened".into();
            }
            Err(e) => self.error(format!("Could not open file: {e}")),
        }
    }

    fn save(&mut self, save_as: bool) -> bool {
        let path = if save_as || self.path.is_none() {
            let name = if self.path.is_some() { self.name() } else { "Untitled.txt".into() };
            let mut dialog = FileDialog::new().set_file_name(&name)
                .add_filter("Text files", &["txt"]).add_filter("All files", &["*"]);
            if let Some(dir) = self.path.as_ref().and_then(|p| p.parent()) {
                dialog = dialog.set_directory(dir);
            }
            match dialog.save_file() { Some(p) => p, None => return false }
        } else { self.path.clone().unwrap() };
        let mut data = if self.crlf { self.text.replace('\n', "\r\n") } else { self.text.clone() };
        if self.bom { data.insert(0, '\u{feff}'); }
        match fs::write(&path, data.as_bytes()) {
            Ok(()) => {
                self.saved = self.text.clone(); self.path = Some(path);
                self.status = "Saved".into(); true
            }
            Err(e) => { self.error(format!("Could not save file: {e}")); false }
        }
    }

    fn close(&mut self, ctx: &egui::Context) {
        if self.confirm_discard() {
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for Notepad {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close && self.dirty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.close(ctx);
        }
        let (new, open, save_as, save) = ctx.input_mut(|i| (
            i.consume_key(egui::Modifiers::COMMAND, egui::Key::N),
            i.consume_key(egui::Modifiers::COMMAND, egui::Key::O),
            i.consume_key(egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT), egui::Key::S),
            i.consume_key(egui::Modifiers::COMMAND, egui::Key::S),
        ));
        if new { self.new_document(); }
        if open { self.open(); }
        if save_as { self.save(true); } else if save { self.save(false); }

        egui::TopBottomPanel::top("menu").show(ctx, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("New                 Ctrl+N").clicked() { ui.close(); self.new_document(); }
                    if ui.button("Open...            Ctrl+O").clicked() { ui.close(); self.open(); }
                    if ui.button("Save                Ctrl+S").clicked() { ui.close(); self.save(false); }
                    if ui.button("Save as...   Ctrl+Shift+S").clicked() { ui.close(); self.save(true); }
                    ui.separator();
                    if ui.button("Exit").clicked() { ui.close(); self.close(ctx); }
                });
                ui.menu_button("Help", |ui| {
                    ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                    if ui.button("Check for updates...").clicked() { ui.close(); self.check_updates(ctx, true); }
                });
                ui.menu_button("View", |ui| {
                    if ui.checkbox(&mut self.dark, "Dark mode").changed() {
                        ctx.set_visuals(if self.dark { egui::Visuals::dark() } else { egui::Visuals::light() });
                    }
                    ui.checkbox(&mut self.wrap, "Word wrap");
                    ui.separator();
                    ui.add(egui::Slider::new(&mut self.font_size, 10.0..=32.0).text("Font size"));
                    if ui.button("Reset zoom").clicked() { self.font_size = 16.0; }
                });
            });
        });

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(&self.status);
                ui.separator();
                ui.label(format!("{} lines", self.text.bytes().filter(|&b| b == b'\n').count() + 1));
                ui.separator();
                ui.label(format!("{} words", self.text.split_whitespace().count()));
                ui.separator();
                ui.label(format!("{} characters", self.text.chars().count()));
                ui.separator();
                ui.label(if self.crlf { "Windows (CRLF)" } else { "Unix (LF)" });
                ui.separator();
                ui.label(if self.bom { "UTF-8 BOM" } else { "UTF-8" });
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            let size = ui.available_size();
            egui::ScrollArea::new([!self.wrap, true]).auto_shrink([false, false]).show(ui, |ui| {
                let width = if self.wrap { size.x.max(1.0) } else { f32::INFINITY };
                let rows = (size.y / (self.font_size * 1.3)).floor().max(1.0) as usize;
                let response = ui.add(egui::TextEdit::multiline(&mut self.text)
                    .id(egui::Id::new(("editor", self.generation)))
                    .font(egui::FontId::monospace(self.font_size))
                    .desired_width(width).desired_rows(rows).frame(false));
                if self.focus_editor { response.request_focus(); self.focus_editor = false; }
                if response.changed() { self.status = "Editing".into(); }
            });
        });
        self.update_ui(ctx);
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!("{}{} - Rust Notepad", if self.dirty() { "*" } else { "" }, self.name())));
    }
}
