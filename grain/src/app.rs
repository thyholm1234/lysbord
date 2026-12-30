//! The window: the photo, and a few sliders.
use crate::{film::FILMS, grain::*, icc::ToScreen, store, tif::Photo};
use eframe::egui::{self, Color32, Rect, RichText, Sense, Vec2, pos2, vec2};
use rayon::prelude::*;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};

const GROUND: Color32 = Color32::from_rgb(0x16, 0x16, 0x16);
const LIGHT: Color32 = Color32::from_rgb(0xf2, 0xf2, 0xf2);
const DIM: Color32 = Color32::from_rgb(0xa0, 0xa0, 0xa0);
/// made grain to start from: name, strength, size
const MADE: [(&str, f32, f32); 3] = [("Fint", 22.0, 0.9), ("Mellem", 32.0, 1.5), ("Groft", 45.0, 2.4)];

/// strength shown against the film's own
const FILM: &str = "film";
const SAVING: &str = "Gemmer …";

enum News { Photo(Box<(Photo, Option<Settings>)>), Saved, Scan(PathBuf), File(PathBuf), Failed(String) }
struct App {
    path: Option<PathBuf>, photo: Option<Arc<Photo>>, screen: ToScreen, s: Settings,
    scan: Option<(PathBuf, Arc<(Vec<f32>, usize)>)>, tile: Option<(Settings, Arc<Tile>)>, scans: Vec<PathBuf>,
    /// screen pixels to one of the photo's; none: all of it
    zoom: Option<f32>, middle: Vec2, shown: Option<egui::TextureHandle>, key: String, busy: Option<&'static str>, said: String, saved: bool, leaving: bool,
    tx: mpsc::Sender<News>, rx: mpsc::Receiver<News>,
}

pub fn run(path: Option<PathBuf>) -> Result<(), String> {
    let o = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_title("Lysbord Korn").with_app_id("lysbord-korn").with_inner_size([1240.0, 800.0]).with_min_inner_size([640.0, 460.0]), ..Default::default() };
    eframe::run_native("Lysbord Korn", o, Box::new(|c| {
        style(&c.egui_ctx);
        let (tx, rx) = mpsc::channel();
        let mut a = App { path: None, photo: None, screen: ToScreen::new(None), s: store::last(), scan: None, tile: None, scans: store::scans(), zoom: None, middle: vec2(0.5, 0.5), shown: None, key: String::new(), busy: None, said: String::new(), saved: false, leaving: false, tx, rx };
        if a.s.scan.as_ref().is_some_and(|p| !p.is_file()) { a.s = Settings::default(); }
        if let Some(p) = path { a.open(&c.egui_ctx, p); }
        Ok(Box::new(a))
    })).map_err(|e| format!("Vinduet kunne ikke åbnes: {e}"))
}
fn style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = vec2(8.0, 10.0);
        s.spacing.button_padding = vec2(14.0, 8.0);
        s.spacing.interact_size.y = 30.0;
        s.spacing.slider_width = 272.0;
        for f in s.text_styles.values_mut() { f.size *= 1.12; }
        let v = &mut s.visuals;
        v.panel_fill = GROUND;
        v.override_text_color = Some(LIGHT);
        v.selection.bg_fill = LIGHT;
        v.selection.stroke.color = GROUND;
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.noninteractive] { w.corner_radius = 8.into(); w.expansion = 0.0; }
    });
}

fn choice(ui: &mut egui::Ui, on: bool, name: &str) -> bool { ui.selectable_label(on, RichText::new(name).color(if on { GROUND } else { LIGHT })).clicked() }

impl App {
    fn work(&mut self, ctx: &egui::Context, what: &'static str, f: impl FnOnce() -> Option<News> + Send + 'static) {
        self.busy = Some(what);
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || { let _ = tx.send(f().unwrap_or(News::Failed(String::new()))); ctx.request_repaint(); });
    }
    fn open(&mut self, ctx: &egui::Context, p: PathBuf) {
        self.path = Some(p.clone());
        self.said.clear();
        self.work(ctx, "Åbner …", move || Some(match crate::open(&p) { Ok(x) => News::Photo(Box::new(x)), Err(e) => News::Failed(e) }));
    }
    fn news(&mut self, ctx: &egui::Context) {
        while let Ok(n) = self.rx.try_recv() {
            self.busy = None;
            match n {
                News::Photo(x) => {
                    let (p, s) = *x;
                    self.screen = ToScreen::new(p.icc.as_deref());
                    self.photo = Some(Arc::new(p));
                    (self.zoom, self.saved, self.key) = (None, false, String::new());
                    if let Some(s) = s.filter(|s| s.scan.as_ref().is_none_or(|p| p.is_file())) { self.s = s; self.said = "Skyderne står, som da du gemte. Nyt korn erstatter det gamle.".into(); }
                }
                News::Saved => { self.saved = true; self.said = "Gemt. Gå tilbage til LightCraft, så er kornet med.".into(); }
                News::Scan(p) => { self.scans = store::scans(); let s = if self.s.film.is_some() { Settings { seed: self.s.seed, ..Settings::default() } } else { self.s.clone() }; self.s = Settings { scan: Some(p), size: 1.0, ..s }; self.saved = false; self.said.clear(); }
                News::File(p) => self.open(ctx, p),
                News::Failed(e) => { if self.photo.is_none() && !e.is_empty() { self.path = None; } self.said = e; }
            }
        }
    }
    /// The tile for the settings now, made again only when it must be.
    fn tile(&mut self) -> Option<Arc<Tile>> {
        let long = self.photo.as_ref().map(|p| p.w.max(p.h))?;
        if let Some((s, t)) = &self.tile && (&s.film, &s.scan, s.size, s.seed) == (&self.s.film, &self.s.scan, self.s.size, self.s.seed) { return Some(t.clone()); }
        let made = (|| {
            if let Some(p) = &self.s.scan && self.scan.as_ref().is_none_or(|x| x.0 != *p) { self.scan = Some((p.clone(), Arc::new(store::read_scan(p)?))); }
            Tile::new(&self.s, self.s.scan.as_ref().and(self.scan.as_ref()).map(|x| &*x.1), long)
        })();
        match made {
            Ok(t) => { let t = Arc::new(t); self.tile = Some((self.s.clone(), t.clone())); Some(t) }
            Err(e) => { self.said = e; let old = self.tile.as_ref().map(|t| t.0.clone()).unwrap_or_default(); self.s = old; self.tile.as_ref().map(|t| t.1.clone()) }
        }
    }
    fn picture(&mut self, ui: &mut egui::Ui) {
        let Some(p) = self.photo.clone() else {
            ui.centered_and_justified(|ui| ui.label(RichText::new(if self.busy.is_some() { "Åbner …" } else { "Vælg Photo ▸ Edit In ▸ Other Editor i LightCraft,\neller træk en TIFF-fil hertil." }).color(DIM)));
            return;
        };
        let (area, r) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let dots = ui.ctx().pixels_per_point();
        let (aw, ah) = (area.width() * dots, area.height() * dots);
        let fit = (aw / p.w as f32).min(ah / p.h as f32).min(1.0);
        let z = self.zoom.unwrap_or(fit);
        // where a point of the window is in the photo, 0..1
        let size = vec2(p.w as f32, p.h as f32);
        let spot = |m: egui::Pos2, mid: Vec2, z: f32| mid + (m - area.center()) * dots / z / size;
        let turn = |a: &mut App, m: egui::Pos2, to: f32| { let at = spot(m, a.middle, z); if to <= fit { a.zoom = None; } else { a.zoom = Some(to); a.middle = at - (m - area.center()) * dots / to / size; } };
        if self.zoom.is_none() { self.middle = vec2(0.5, 0.5); }
        if r.clicked() && let Some(m) = r.interact_pointer_pos() { if self.zoom.is_some() { self.zoom = None; } else { let at = spot(m, self.middle, z); self.zoom = Some(1.0); self.middle = at; } }
        else if r.dragged() && self.zoom.is_some() { self.middle -= r.drag_delta() * dots / z / size; }
        else if r.hovered() && let Some(m) = r.hover_pos() { let d = ui.input(|i| i.smooth_scroll_delta.y); if d != 0.0 { turn(self, m, (z * (d / 250.0).exp()).min(4.0)); } }
        let z = self.zoom.unwrap_or(fit);
        let half = vec2(aw, ah) / z / size / 2.0;
        for k in 0..2 { self.middle[k] = if half[k] >= 0.5 { 0.5 } else { self.middle[k].clamp(half[k], 1.0 - half[k]) }; }
        r.clone().on_hover_cursor(if self.zoom.is_some() { egui::CursorIcon::Grab } else { egui::CursorIcon::ZoomIn });
        let bare = ui.input(|i| i.key_down(egui::Key::Space)) || ui.data(|d| d.get_temp::<bool>(egui::Id::unique("bare")).unwrap_or(false));
        // the part of the photo in view, in its own pixels, on whole pixels of the screen
        let (w, h) = ((size.x * z).min(aw).round().max(1.0), (size.y * z).min(ah).round().max(1.0));
        let from = (self.middle * size - vec2(w, h) / z / 2.0).max(Vec2::ZERO);
        let key = format!("{:?}{w}{h}{from:?}{z}{bare}", self.s);
        if key != self.key && let Some(t) = self.tile() {
            let look = Look::new(&self.s, &t);
            // several of the photo's pixels under one of the screen's: their mean, as LightCraft shows it
            let n = (1.0 / z).ceil().clamp(1.0, 5.0) as usize;
            let screen = &self.screen;
            let px: Vec<Color32> = (0..h as usize * w as usize).into_par_iter().with_min_len(4096).map(|i| {
                let (x, y) = ((i % w as usize) as f32, (i / w as usize) as f32);
                let mut c = [0.0f32; 3];
                for j in 0..n { for k in 0..n {
                    let sx = ((from.x + (x + (k as f32 + 0.5) / n as f32) / z) as usize).min(p.w - 1);
                    let sy = ((from.y + (y + (j as f32 + 0.5) / n as f32) / z) as usize).min(p.h - 1);
                    let o = (sy * p.w + sx) * 3;
                    let v: [f32; 3] = std::array::from_fn(|k| f32::from(p.px[o + k]) / 65535.0);
                    let v = if bare { v } else { look.put(v, look.grain(&t, sx, sy)) };
                    for k in 0..3 { c[k] += v[k]; }
                }}
                let [r, g, b] = screen.show(c.map(|v| v / (n * n) as f32));
                Color32::from_rgb(r, g, b)
            }).collect();
            let img = egui::ColorImage::new([w as usize, h as usize], px);
            self.shown = Some(ui.ctx().load_texture("photo", img, egui::TextureOptions::NEAREST));
            self.key = key;
        }
        if let Some(t) = &self.shown {
            let min = area.min.to_vec2() * dots + (vec2(aw, ah) - vec2(w, h)) / 2.0;
            let min = pos2(min.x.round(), min.y.round()) / dots;
            ui.painter().with_clip_rect(area).image(t.id(), Rect::from_min_size(min, vec2(w, h) / dots), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        let text = if bare { "Uden korn".into() } else { format!("{} %", (z * 100.0).round()) };
        let g = ui.painter().layout_no_wrap(text, egui::FontId::proportional(13.0), LIGHT);
        let at = area.left_bottom() + vec2(12.0, -34.0);
        ui.painter().rect_filled(Rect::from_min_size(at, g.size() + vec2(16.0, 8.0)), 6.0, Color32::from_black_alpha(170));
        ui.painter().galley(at + vec2(8.0, 4.0), g, LIGHT);
    }
    fn controls(&mut self, ui: &mut egui::Ui) {
        let was = self.s.clone();
        ui.add_space(14.0);
        ui.label(RichText::new("Korn").size(22.0).strong());
        if let Some(p) = &self.path { ui.add(egui::Label::new(RichText::new(p.file_name().unwrap_or_default().to_string_lossy()).color(DIM)).truncate()); }
        ui.add_space(6.0);
        let film = self.s.film();
        // free grain after a film starts from its own balance of tones and colour
        let free = |s: &Settings| if film.is_some() { Settings { seed: s.seed, ..Settings::default() } } else { s.clone() };
        ui.label(RichText::new("Filmens eget korn").color(DIM));
        egui::ComboBox::from_id_salt("film").width(ui.available_width()).height(420.0).selected_text(film.map_or("Vælg film …", |f| f.name.as_str())).show_ui(ui, |ui| {
            for f in FILMS.iter() {
                let on = self.s.film.as_deref() == Some(f.name.as_str());
                if choice(ui, on, &f.name) && !on { self.s = Settings::of_film(f, self.s.seed); }
            }
        });
        ui.label(RichText::new("Frit korn").color(DIM));
        ui.horizontal_wrapped(|ui| {
            for (name, amount, size) in MADE {
                if choice(ui, film.is_none() && self.s.scan.is_none() && self.s.size == size, name) { self.s = Settings { scan: None, amount, size, ..free(&self.s) }; }
            }
        });
        if !self.scans.is_empty() { ui.label(RichText::new("Mit eget korn").color(DIM)); ui.horizontal_wrapped(|ui| for p in &self.scans {
            let mut name = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
            if name.chars().count() > 26 { name = name.chars().take(25).chain(['…']).collect(); }
            if choice(ui, self.s.scan.as_ref() == Some(p), &name) && self.s.scan.as_ref() != Some(p) { self.s = Settings { scan: Some(p.clone()), size: 1.0, ..free(&self.s) }; }
        }); }
        if ui.add_enabled(self.busy.is_none(), egui::Button::new("Tilføj eget korn …")).on_hover_text("Et billede af filmkorn, for eksempel en scanning af en jævnt grå flade. Mindst 500 × 500 punkter.").clicked() {
            self.work(ui.ctx(), "Vælg et billede …", || { let p = rfd::FileDialog::new().set_title("Vælg et billede af korn").add_filter("Billeder", &["png", "jpg", "jpeg", "tif", "tiff", "webp"]).pick_file()?; Some(match store::add_scan(&p) { Ok(p) => News::Scan(p), Err(e) => News::Failed(e) }) });
        }
        ui.add_space(6.0);
        let film = self.s.film();
        let slide = |ui: &mut egui::Ui, name: &str, v: &mut f32, lo: f32, hi: f32, one: bool, unit: &str| {
            ui.horizontal(|ui| { ui.label(name); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(RichText::new(if one { format!("{v:.1}{unit}").replace('.', ",") } else { if unit == FILM { format!("{:.0} %", *v * 2.0) } else { format!("{v:.0}{unit}") } }).color(DIM))); });
            let r = ui.add(egui::Slider::new(v, lo..=hi).step_by(if one { 0.1 } else { 1.0 }).show_value(false));
            r.widget_info(|| egui::WidgetInfo::slider(true, f64::from(*v), name));
        };
        slide(ui, "Styrke", &mut self.s.amount, 0.0, 100.0, false, if film.is_some() { FILM } else { "" });
        slide(ui, "Størrelse", &mut self.s.size, 0.3, 5.0, true, if film.is_some() || self.s.scan.is_some() { " ×" } else { "" });
        if film.is_none_or(|f| !f.mono) { slide(ui, "Farve i kornet", &mut self.s.colour, 0.0, 100.0, false, " %"); }
        slide(ui, "I skygger", &mut self.s.shadows, 0.0, 200.0, false, " %");
        slide(ui, "I højlys", &mut self.s.highlights, 0.0, 200.0, false, " %");
        if self.s != was { self.saved = false; self.said.clear(); }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let b = ui.button("Vis uden korn").on_hover_text("Hold knappen eller mellemrumstasten nede.");
            ui.data_mut(|d| d.insert_temp(egui::Id::unique("bare"), b.is_pointer_button_down_on()));
            if ui.button("Nyt mønster").clicked() { self.s.seed = self.s.seed.wrapping_add(1); self.saved = false; }
        });
        ui.add_space(8.0);
        let ready = self.photo.is_some() && self.busy.is_none() && !self.saved;
        let go = egui::Button::new((egui::Atom::grow(), RichText::new(self.busy.unwrap_or(if self.saved { "Gemt" } else { "Gem til LightCraft" })).color(GROUND).strong(), egui::Atom::grow())).fill(LIGHT).min_size(vec2(ui.available_width(), 42.0));
        if (ui.add_enabled(ready, go).clicked() || ready && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S))) && let (Some(p), Some(path), Some(t)) = (self.photo.clone(), self.path.clone(), self.tile()) {
            let s = self.s.clone();
            self.said.clear();
            self.work(ui.ctx(), SAVING, move || Some(match crate::save(&path, &p, &t, &s) { Ok(()) => News::Saved, Err(e) => News::Failed(e) }));
        }
        if !self.said.is_empty() { ui.label(&self.said); }
        if film.is_some() { ui.label(RichText::new("100 % og 1,0 × er som filmen i dens eget format, set i fuld størrelse.").color(DIM).size(13.0)); }
        ui.label(RichText::new("Klik på fotoet for at se kornet i fuld størrelse.").color(DIM).size(13.0));
    }
}
impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.news(&ctx);
        if self.busy == Some(SAVING) && ctx.input(|i| i.viewport().close_requested()) { self.leaving = true; ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose); }
        if self.leaving && self.busy.is_none() { self.leaving = false; if self.saved { ctx.send_viewport_cmd(egui::ViewportCommand::Close); } }
        if self.busy.is_none() && let Some(p) = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf())) { let _ = self.tx.send(News::File(p)); ctx.request_repaint(); }
        egui::Panel::right("valg").exact_size(290.0).resizable(false).show(ui, |ui| egui::ScrollArea::vertical().show(ui, |ui| self.controls(ui)));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_rgb(0x0c, 0x0c, 0x0c))).show(ui, |ui| self.picture(ui));
    }
}
