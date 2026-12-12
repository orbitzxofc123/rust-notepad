use eframe::egui;
use std::{fs, io::Read, path::{Path, PathBuf}, sync::mpsc, time::Duration};
use sha2::{Digest, Sha256};

const MAX_FONT: usize = 12 * 1024 * 1024;
const GOOGLE: &[(&str, &str)] = &[
    ("Inter", "inter/Inter%5Bopsz%2Cwght%5D.ttf"),
    ("Roboto", "roboto/Roboto%5Bwdth%2Cwght%5D.ttf"),
    ("Open Sans", "opensans/OpenSans%5Bwdth%2Cwght%5D.ttf"),
    ("Lato", "lato/Lato-Regular.ttf"),
    ("Fira Code", "firacode/FiraCode%5Bwght%5D.ttf"),
];
type FontResult = Result<(String, Vec<u8>), String>;

pub struct FontLab {
    pub open: bool,
    selected: Option<String>,
    status: String,
    task: Option<mpsc::Receiver<FontResult>>,
    pending: Option<(String, Vec<u8>)>,
    applied: bool,
}
impl Default for FontLab {
    fn default() -> Self {
        Self { open: false, selected: None, status: String::new(), task: None, pending: None, applied: false }
    }
}
fn cache_dir() -> Result<PathBuf, String> {
    let root = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("XDG_DATA_HOME"))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share").into_os_string()))
        .ok_or("No user data directory")?;
    let dir = PathBuf::from(root).join("Rusty Notepad").join("fonts");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}
fn valid(data: &[u8]) -> Result<(), String> {
    if data.len() > MAX_FONT { return Err("Font exceeds 12 MB.".into()); }
    let font = ab_glyph::FontArc::try_from_vec(data.to_vec()).map_err(|_| "Unsupported or invalid font. Try a TrueType font with TTF extension.".to_string())?;
    use ab_glyph::Font;
    if font.glyph_id('A').0 == 0 { return Err("Font must contain basic Latin characters.".into()); }
    Ok(())
}
fn read_font(path: &Path) -> Result<Vec<u8>, String> {
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    file.take(MAX_FONT as u64 + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    valid(&bytes)?;
    Ok(bytes)
}
fn safe_name(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ' ' { c } else { '_' }).take(70).collect()
}
fn store(name: &str, data: &[u8]) -> Result<String, String> {
    valid(data)?;
    let hash = format!("{:x}", Sha256::digest(data));
    let key = format!("{}-{}.ttf", safe_name(name), &hash[..16]);
    let dir = cache_dir()?;
    fs::write(dir.join(&key), data).map_err(|e| e.to_string())?;
    fs::write(dir.join("selected.txt"), &key).map_err(|e| e.to_string())?;
    Ok(key)
}
fn display_name(key: &str) -> &str {
    let stem = key.strip_suffix(".ttf").unwrap_or(key);
    stem.rsplit_once('-').map(|(name,_)| name).unwrap_or(stem)
}
fn download(name: &str, path: &str) -> FontResult {
    let url = format!("https://raw.githubusercontent.com/google/fonts/main/ofl/{path}");
    let client = reqwest::blocking::Client::builder().timeout(Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::none()).build().map_err(|e| e.to_string())?;
    let response = client.get(url).send().map_err(|e| e.to_string())?.error_for_status().map_err(|e| e.to_string())?;
    let mut data = Vec::new();
    response.take(MAX_FONT as u64 + 1).read_to_end(&mut data).map_err(|e| e.to_string())?;
    valid(&data)?;
    Ok((name.to_string(), data))
}
impl FontLab {
    pub fn restore(&mut self, _ctx: &egui::Context) {
        if let Ok(dir) = cache_dir() {
            if let Ok(key) = fs::read_to_string(dir.join("selected.txt")) {
                let key = key.trim();
                if !key.is_empty() && Path::new(key).file_name().and_then(|n| n.to_str()) == Some(key) && key.ends_with(".ttf") {
                    match read_font(&dir.join(key)) {
                        Ok(bytes) => { self.pending = Some((key.to_string(), bytes)); }
                        Err(e) => { self.status = format!("Saved font could not be loaded: {e}"); }
                    }
                }
            }
        }
    }
    fn activate(&mut self, ctx: &egui::Context, key: String, data: Vec<u8>) {
        let mut defs = egui::FontDefinitions::default();
        let name = "rusty-editor-custom".to_owned();
        defs.font_data.insert(name.clone(), egui::FontData::from_owned(data).into());
        let mut fallback = defs.families.get(&egui::FontFamily::Monospace).cloned().unwrap_or_default();
        fallback.insert(0, name);
        defs.families.insert(egui::FontFamily::Name("rusty-editor".into()), fallback);
        ctx.set_fonts(defs);
        self.selected = Some(key);
        // Fonts are installed by egui at the start of the next frame.
        self.applied = false;
        ctx.request_repaint();
    }
    pub fn font_id(&self, size: f32) -> egui::FontId {
        if self.applied && self.selected.is_some() {
            egui::FontId::new(size, egui::FontFamily::Name("rusty-editor".into()))
        } else { egui::FontId::monospace(size) }
    }
    fn install(&mut self, name: &str, data: Vec<u8>) {
        match store(name, &data) {
            Ok(key) => { self.pending = Some((key, data)); self.status = format!("{name} saved for offline use."); }
            Err(e) => self.status = format!("Could not save font: {e}"),
        }
    }
    pub fn show(&mut self, ctx: &egui::Context) {
        self.applied = self.selected.is_some();
        if let Some((key, data)) = self.pending.take() { self.activate(ctx, key, data); }
        if let Some(result) = self.task.as_ref().map(|rx| rx.try_recv()) {
            match result {
                Ok(Ok((name, data))) => { self.task = None; self.install(&name, data); ctx.request_repaint(); }
                Ok(Err(e)) => { self.task = None; self.status = format!("Download failed: {e}. Try again online or import a font."); }
                Err(mpsc::TryRecvError::Disconnected) => { self.task = None; self.status = "Download interrupted.".into(); }
                Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
            }
        }
        if !self.open { return; }
        let mut open = self.open;
        let mut reset = false;
        let mut import = false;
        let mut use_cached = None;
        let mut requested = None;
        egui::Window::new("Font Lab").open(&mut open).default_width(460.0).resizable(true).show(ctx, |ui| {
            ui.label(format!("Current font: {}", self.selected.as_deref().map(display_name).unwrap_or("Default monospace")));
            ui.label("Fonts change editor display only. Text files remain plain text.");
            ui.separator();
            ui.heading("Google Fonts");
            ui.label("Choose a font to download from the Google Fonts repository. Internet is needed only for the first download.");
            ui.hyperlink_to("Browse all Google Fonts", "https://fonts.google.com/");
            for &(name, path) in GOOGLE {
                ui.horizontal(|ui| {
                    ui.label(name);
                    if ui.add_enabled(self.task.is_none(), egui::Button::new("Download & use")).clicked() { requested = Some((name, path)); }
                });
            }
            ui.separator();
            ui.heading("Offline fonts");
            if ui.button("Import TTF / OTF...").clicked() { import = true; }
            if let Ok(dir) = cache_dir() {
                let mut keys: Vec<String> = fs::read_dir(dir).into_iter().flatten().filter_map(Result::ok)
                    .filter_map(|e| e.file_name().into_string().ok()).filter(|s| s.ends_with(".ttf")).collect();
                keys.sort();
                egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                    for key in keys {
                        if ui.selectable_label(self.selected.as_ref() == Some(&key), display_name(&key)).clicked() { use_cached = Some(key); }
                    }
                });
            }
            if ui.button("Restore default font").clicked() { reset = true; }
            if self.task.is_some() { ui.spinner(); }
            ui.label(&self.status);
        });
        self.open = open;
        if let Some((name, path)) = requested {
            // Reuse the downloaded copy when offline, without attempting a network request.
            let cached = cache_dir().ok().and_then(|dir| fs::read_dir(dir).ok().and_then(|entries| {
                entries.filter_map(Result::ok).find_map(|e| {
                    let key = e.file_name().into_string().ok()?;
                    if key.ends_with(".ttf") && display_name(&key) == name {
                        read_font(&e.path()).ok().map(|bytes| (key, bytes))
                    } else { None }
                })
            }));
            if let Some((key, bytes)) = cached {
                if let Ok(dir) = cache_dir() { let _ = fs::write(dir.join("selected.txt"), &key); }
                self.pending = Some((key, bytes));
                self.status = format!("Using cached {name}.");
                ctx.request_repaint();
            } else {
                let (tx, rx) = mpsc::channel();
                let repaint = ctx.clone();
                self.task = Some(rx);
                self.status = format!("Downloading {name}...");
                std::thread::spawn(move || { let _ = tx.send(download(name, path)); repaint.request_repaint(); });
            }
        }
        if import {
            if let Some(path) = rfd::FileDialog::new().add_filter("Font files", &["ttf", "otf"]).pick_file() {
                let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Custom font").to_owned();
                match read_font(&path) {
                    Ok(bytes) => { self.install(&name, bytes); ctx.request_repaint(); }
                    Err(e) => self.status = e,
                }
            }
        }
        if let Some(key) = use_cached {
            match cache_dir().and_then(|dir| {
                let data = read_font(&dir.join(&key))?;
                fs::write(dir.join("selected.txt"), &key).map_err(|e| e.to_string())?;
                Ok(data)
            }) {
                Ok(data) => { self.pending = Some((key, data)); ctx.request_repaint(); }
                Err(e) => self.status = e,
            }
        }
        if reset {
            self.pending = None;
            self.task = None;
            self.selected = None;
            self.applied = false;
            ctx.set_fonts(egui::FontDefinitions::default());
            self.status = match cache_dir().and_then(|dir| fs::write(dir.join("selected.txt"), "").map_err(|e| e.to_string())) {
                Ok(()) => "Default font restored.".into(), Err(e) => format!("Default restored for this session: {e}")
            };
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_fonts() { assert!(valid(b"not a font").is_err()); }
    #[test]
    fn cache_names_are_safe() {
        assert_eq!(safe_name("../a/b"), "___a_b");
        assert_eq!(display_name("Open Sans-0123456789abcdef.ttf"), "Open Sans");
    }
}
