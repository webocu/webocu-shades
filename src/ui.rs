//! Drawing: textures cached by what they show (rounded shapes, lines of text, glyphs, the panel's and
//! the Settings window's backgrounds) and the toast, the primitives of the other webocu apps, in the
//! theme's colours (`pal`). Everything is laid out at 1920×1080 and scaled to the window by the
//! renderer.

use crate::ease::{self, Glide};
use crate::paint::{self, Colour, Layer, Rgba};
use crate::prefs::{Palette, DANGER};
use crate::sdl::{self, FRect, Renderer, Tex};
use crate::strings::t;
use crate::text::Fonts;
use std::collections::HashMap;

pub const LAYOUT_W: f32 = 1920.0;
pub const LAYOUT_H: f32 = 1080.0;

pub const W400: usize = 0;
pub const W600: usize = 1;
pub const W700: usize = 2;

const TOAST_MS: f32 = 160.0;
const TOAST_HOLD_MS: f32 = 2500.0;
pub const WHITE: Colour = [255, 255, 255, 255];
/// No translation, no scale.
pub const NO_TF: [f32; 5] = [0.0, 0.0, 1.0, 0.0, 0.0];

/// A baked background: width, height, kind (0 the panel, 1 the Settings window), the palette's
/// generation.
pub type BackKey = (i32, i32, u8, u32);

struct Text {
    tex: Tex,
    baseline: i32,
    left: i32,
    advance: f32,
}

pub struct Toast {
    pub text: String,
    pub hide_at: Option<f32>,
    shown: Glide,
}

/// A question with Cancel and a red Confirm, as webocu-dock's.
pub struct Dialog {
    pub text: String,
    pub confirm: String,
    pub on_confirm: bool,
    pub opened: f32,
}

pub struct Ui {
    ren: *mut Renderer,
    fonts: Fonts,
    texts: HashMap<(String, u32, usize), Text>,
    shapes: HashMap<(i32, i32, i32, i32), Tex>,
    glyphs: HashMap<&'static str, Option<Tex>>,
    backs: HashMap<BackKey, Tex>,
    /// The theme's colours; `generation` counts their changes, so a background baked for older
    /// colours is not used.
    pub pal: Palette,
    generation: u32,
    /// What is drawn now is this opaque, besides its own alpha (Settings → Appearance →
    /// Transparency, for the panels; the picture and the layer take none).
    pub opacity: f32,
    pub toast: Option<Toast>,
    /// Translation, scale and the scale's origin of what is drawn now (the panel's entrance, the
    /// Settings window's opening).
    tf: [f32; 5],
    /// The simulator's stand-in for the picture under the layer.
    pub backdrop: Option<Tex>,
    /// The dialog's Cancel and Confirm where the last frame put them, for the pointer.
    pub dialog_btns: Option<[FRect; 2]>,
}

fn tex(ren: *mut Renderer, img: &Rgba) -> Tex {
    Tex::from_rgba(ren, img.w, img.h, &img.px).unwrap_or_else(|| {
        crate::log!("texture {}x{} failed: {}", img.w, img.h, sdl::error());
        std::process::abort()
    })
}

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> FRect {
    FRect { x, y, w, h }
}

pub fn contains(r: &FRect, x: f32, y: f32) -> bool {
    x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h
}

/// The glyphs (tools/glyphs.sh; Lucide's power and x, WebOCU Dock's app, common, look, about, WebOCU
/// Settings' tweaks).
fn glyph_png(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "power" => include_bytes!("../assets/icon-power.png"),
        "x" => include_bytes!("../assets/icon-x.png"),
        "app" => include_bytes!("../assets/icon-app.png"),
        "common" => include_bytes!("../assets/icon-common.png"),
        "look" => include_bytes!("../assets/icon-look.png"),
        "tweaks" => include_bytes!("../assets/icon-tweaks.png"),
        "about" => include_bytes!("../assets/icon-about.png"),
        _ => return None,
    })
}

impl Ui {
    pub fn new(ren: *mut Renderer, fonts: Fonts, pal: Palette) -> Ui {
        Ui {
            ren,
            fonts,
            texts: HashMap::new(),
            shapes: HashMap::new(),
            glyphs: HashMap::new(),
            backs: HashMap::new(),
            pal,
            generation: 0,
            opacity: 1.0,
            toast: None,
            tf: NO_TF,
            backdrop: None,
            dialog_btns: None,
        }
    }

    /// A new theme: what was baked in the old colours goes.
    pub fn set_palette(&mut self, pal: Palette) {
        if pal != self.pal {
            self.pal = pal;
            self.backs.clear();
            self.generation += 1;
        }
    }

    /// The language changed: every text is drawn again.
    pub fn forget_texts(&mut self) {
        self.texts.clear();
    }

    // ---------------------------------------------------------------- primitives ---

    /// Translation, scale and the scale's origin for what is drawn next: `[dx, dy, s, ox, oy]`.
    pub fn set_tf(&mut self, tf: [f32; 5]) {
        self.tf = tf;
    }

    fn place(&self, r: FRect) -> FRect {
        let [dx, dy, s, ox, oy] = self.tf;
        FRect { x: ox + (r.x - ox) * s + dx, y: oy + (r.y - oy) * s + dy, w: r.w * s, h: r.h * s }
    }

    /// Drawing kept inside `r` (None: everywhere).
    pub fn clip(&self, r: Option<FRect>) {
        let r = r.map(|r| self.place(r)).map(|r| {
            let (x, y) = (r.x.floor(), r.y.floor());
            let (w, h) = ((r.x + r.w - x).ceil().max(0.0), (r.y + r.h - y).ceil().max(0.0));
            sdl::Rect { x: x as i32, y: y as i32, w: w as i32, h: h as i32 }
        });
        unsafe {
            sdl::SDL_RenderSetClipRect(self.ren, r.as_ref().map_or(std::ptr::null(), |r| r as *const _));
        }
    }

    fn draw(&self, t: &Tex, r: FRect, c: Colour, alpha: f32) {
        t.draw(self.ren, self.place(r), [c[0], c[1], c[2]], c[3] as f32 / 255.0 * alpha * self.opacity);
    }

    pub fn fill(&self, r: FRect, c: Colour, alpha: f32) {
        let a = (c[3] as f32 * alpha * self.opacity).round().clamp(0.0, 255.0) as u8;
        if a > 0 {
            unsafe {
                sdl::SDL_SetRenderDrawColor(self.ren, c[0], c[1], c[2], a);
                sdl::SDL_RenderFillRectF(self.ren, &self.place(r));
            }
        }
    }

    /// A rounded rectangle in colour `c`: filled (`border` 0), or its border inside the edge.
    pub fn rrect(&mut self, r: FRect, radius: f32, border: f32, c: Colour, alpha: f32) {
        if radius <= 0.0 && border <= 0.0 {
            return self.fill(r, c, alpha);
        }
        let (w, h) = (r.w.round().max(1.0) as i32, r.h.round().max(1.0) as i32);
        let key = (w, h, (radius * 4.0) as i32, (border * 4.0) as i32);
        if !self.shapes.contains_key(&key) {
            let img = if border > 0.0 {
                paint::ring(w, h, radius, border, WHITE)
            } else {
                paint::rounded(w, h, radius, WHITE)
            };
            self.shapes.insert(key, tex(self.ren, &img));
        }
        self.draw(&self.shapes[&key], r, c, alpha);
    }

    fn text_tex(&mut self, s: &str, px: f32, weight: usize) -> (String, u32, usize) {
        let key = (s.to_string(), (px * 4.0) as u32, weight);
        if !self.texts.contains_key(&key) {
            if self.texts.len() > 400 {
                self.texts.clear();
            }
            let line = self.fonts.faces[weight].line(s, px);
            let t =
                Text { tex: tex(self.ren, &line.img), baseline: line.baseline, left: line.left, advance: line.advance };
            self.texts.insert(key.clone(), t);
        }
        key
    }

    pub fn measure(&self, s: &str, px: f32, weight: usize) -> f32 {
        self.fonts.faces[weight].measure(s, px)
    }

    /// Where the baseline sits in a line box `line_h` tall.
    pub fn baseline(&self, px: f32, weight: usize, line_h: f32) -> f32 {
        self.fonts.faces[weight].baseline_in(px, line_h)
    }

    /// A line of text with its pen at `x` and its baseline at `base`; returns its width.
    pub fn put(&mut self, s: &str, px: f32, weight: usize, x: f32, base: f32, c: Colour, alpha: f32) -> f32 {
        if s.is_empty() {
            return 0.0;
        }
        let key = self.text_tex(s, px, weight);
        let t = &self.texts[&key];
        let r = rect((x - t.left as f32).round(), (base - t.baseline as f32).round(), t.tex.w as f32, t.tex.h as f32);
        self.draw(&t.tex, r, c, alpha);
        t.advance
    }

    /// `s` cut with an ellipsis to fit `max` pixels.
    pub fn ellipsize(&self, s: &str, px: f32, weight: usize, max: f32) -> String {
        if self.measure(s, px, weight) <= max {
            return s.to_string();
        }
        let mut cut: String = s.to_string();
        while !cut.is_empty() && self.measure(&format!("{cut}…"), px, weight) > max {
            cut.pop();
        }
        format!("{}…", cut.trim_end())
    }

    pub fn wrap(&self, s: &str, px: f32, weight: usize, max: f32) -> Vec<String> {
        s.split('\n').flat_map(|p| self.fonts.faces[weight].wrap(p, px, max)).collect()
    }

    /// A glyph (a 24-unit Lucide SVG rendered at 80px), tinted.
    pub fn glyph(&mut self, name: &'static str, r: FRect, c: Colour, alpha: f32) {
        if !self.glyphs.contains_key(name) {
            let t = glyph_png(name).and_then(|b| paint::decode_png(b).ok()).map(|img| tex(self.ren, &img));
            self.glyphs.insert(name, t);
        }
        if let Some(Some(t)) = self.glyphs.get(name) {
            self.draw(t, r, c, alpha);
        }
    }

    /// The panel's box: the webocu panels' gradient, a 1px line round it, rounded corners.
    pub fn panel_back(&mut self, r: FRect, radius: f32, alpha: f32) {
        let key = (r.w.round() as i32, r.h.round() as i32, 0, self.generation);
        if !self.backs.contains_key(&key) {
            let p = self.pal;
            let img = paint::panel(key.0, key.1, radius, p.panel1, p.panel2, p.line, &[]);
            self.backs.insert(key, tex(self.ren, &img));
        }
        self.draw(&self.backs[&key], r, WHITE, alpha);
    }

    /// The work of baking the Settings window's background (`w`×`h`, a rail `rail` wide), to run here
    /// or on a worker: its key and what makes the pixels.
    pub fn background_job(&self, w: i32, h: i32, rail: i32) -> (BackKey, impl FnOnce() -> Rgba + Send) {
        let pal = self.pal;
        let job = move || {
            let layers = [Layer { x0: 1, x1: rail, fill: Some(pal.rail), pic: None, alpha: 1.0 }];
            let t0 = std::time::Instant::now();
            let img = paint::panel(w, h, 18.0, pal.panel1, pal.panel2, pal.line, &layers);
            crate::log!("baked a {w}x{h} background in {} ms", t0.elapsed().as_millis());
            img
        };
        ((w, h, 1, self.generation), job)
    }

    /// A background baked elsewhere; one baked in older colours is dropped.
    pub fn put_background(&mut self, key: BackKey, img: &Rgba) {
        if key.3 == self.generation {
            self.backs.insert(key, tex(self.ren, img));
        }
    }

    pub fn has_background(&self, w: i32, h: i32) -> bool {
        self.backs.contains_key(&(w, h, 1, self.generation))
    }

    /// The Settings window's background, baked here when it was not baked ahead.
    pub fn background(&mut self, r: FRect, rail: i32, alpha: f32) {
        let (w, h) = (r.w.round() as i32, r.h.round() as i32);
        let key = (w, h, 1, self.generation);
        if !self.backs.contains_key(&key) {
            let (key, job) = self.background_job(w, h, rail);
            let img = job();
            self.put_background(key, &img);
        }
        self.draw(&self.backs[&key], r, WHITE, alpha);
    }

    /// The whole window in one colour, as it is (no blending): on the TV the layer, premultiplied.
    pub fn clear(&self, c: Colour) {
        unsafe {
            sdl::SDL_SetRenderDrawColor(self.ren, c[0], c[1], c[2], c[3]);
            sdl::SDL_RenderClear(self.ren);
        }
    }

    /// The simulator's picture under the layer.
    pub fn draw_backdrop(&self) {
        if let Some(b) = &self.backdrop {
            b.draw(self.ren, rect(0.0, 0.0, LAYOUT_W, LAYOUT_H), [255, 255, 255], 1.0);
        }
    }

    // ------------------------------------------------------------------- toast ---

    pub fn toast(&mut self, text: &str, now: f32) {
        let mut shown = self.toast.as_ref().map(|t| t.shown).unwrap_or(Glide::new(0.0));
        shown.go(1.0, now, TOAST_MS, ease::ease_out);
        self.toast = Some(Toast { text: text.to_string(), hide_at: Some(now + TOAST_HOLD_MS), shown });
    }

    /// The toast is coming or going (while it is held no frame is needed: toast_due says when it goes).
    pub fn toast_animating(&self, now: f32) -> bool {
        self.toast.as_ref().is_some_and(|t| t.shown.moving(now))
    }

    /// When the toast next changes, for the loop's timeout.
    pub fn toast_due(&self) -> Option<f32> {
        self.toast.as_ref().and_then(|t| t.hide_at)
    }

    pub fn tick(&mut self, now: f32) {
        if let Some(t) = &mut self.toast {
            if t.hide_at.is_some_and(|h| now >= h) {
                t.hide_at = None;
                t.shown.go(0.0, now, TOAST_MS, ease::ease_out);
            }
            if t.shown.target() == 0.0 && !t.shown.moving(now) {
                self.toast = None;
            }
        }
    }

    /// The dialog over everything: a scrim, a box of 860px, Cancel and a red Confirm. It comes in
    /// over 160 ms.
    pub fn draw_dialog(&mut self, d: &Dialog, now: f32) {
        let pal = self.pal;
        let k = ((now - d.opened) / 160.0).clamp(0.0, 1.0);
        self.fill(rect(0.0, 0.0, LAYOUT_W, LAYOUT_H), pal.scrim, k);
        let (bw, px, lh) = (860.0, 38.0, 38.0 * 1.3);
        let lines = self.wrap(&d.text, px, W400, bw - 120.0 - 2.0);
        let (bpx, bh) = (30.0, (30.0f32 * 1.3 + 48.0).round());
        let cancel = t("dialog.cancel");
        let cw = (self.measure(&cancel, bpx, W400) + 80.0).max(260.0).ceil();
        let fw = (self.measure(&d.confirm, bpx, W400) + 80.0).max(260.0).ceil();
        let h = (57.0 + lines.len() as f32 * lh + 44.0 + bh + 45.0f32).round();
        let (x, y) = (((LAYOUT_W - bw) / 2.0).round(), ((LAYOUT_H - h) / 2.0).round());
        self.tf = [0.0, 0.0, 0.96 + 0.04 * ease::ease_out(k), x + bw / 2.0, y + h / 2.0];
        // The panels are a little see-through; the dialog is not, so that the rows behind it do not
        // show through its text.
        let solid = [pal.panel2[0], pal.panel2[1], pal.panel2[2], 255];
        self.rrect(rect(x, y, bw, h), 24.0, 0.0, solid, k);
        self.panel_back(rect(x, y, bw, h), 24.0, k);
        let base = self.baseline(px, W400, lh);
        for (i, s) in lines.iter().enumerate() {
            let w = self.measure(s, px, W400);
            self.put(s, px, W400, x + (bw - w) / 2.0, y + 57.0 + i as f32 * lh + base, pal.text, k);
        }
        let by = y + 57.0 + lines.len() as f32 * lh + 44.0;
        let mut bx = x + (bw - cw - 24.0 - fw) / 2.0;
        let bb = self.baseline(bpx, W400, 30.0 * 1.3);
        let mut btns = [rect(0.0, 0.0, 0.0, 0.0); 2];
        for (i, (label, w)) in [(cancel.as_str(), cw), (d.confirm.as_str(), fw)].into_iter().enumerate() {
            let b = rect(bx, by, w, bh);
            let (bg, fg, ring) =
                if i == 0 { (pal.hover, pal.text, pal.focus) } else { (pal.danger_bg, pal.danger_text, DANGER) };
            self.rrect(b, 14.0, 0.0, bg, k);
            let tw = self.measure(label, bpx, W400);
            self.put(label, bpx, W400, bx + (w - tw) / 2.0, by + 24.0 + bb, fg, k);
            if (i == 1) == d.on_confirm {
                self.rrect(b, 14.0, 3.0, ring, k);
            }
            btns[i] = b;
            bx += w + 24.0;
        }
        self.tf = NO_TF;
        self.dialog_btns = Some(btns);
    }

    /// The dialog's button under the pointer: Some(false) Cancel, Some(true) Confirm.
    pub fn dialog_hit(&self, x: f32, y: f32) -> Option<bool> {
        self.dialog_btns?.iter().position(|r| contains(r, x, y)).map(|i| i == 1)
    }

    /// The balloon at the top of the screen, in the middle, and no further left than `min_x` (beside
    /// the panel while it is out).
    pub fn draw_toast(&mut self, now: f32, min_x: f32) {
        let Some(t) = &self.toast else { return };
        let shown = t.shown.at(now, ease::ease_out);
        if shown <= 0.0 {
            return;
        }
        let text = t.text.clone();
        let (px, lh) = (28.0f32, 28.0f32 * 1.3);
        let w = (self.measure(&text, px, W400) + 2.0 * 34.0 + 2.0).ceil();
        let h = (lh + 2.0 * 18.0 + 2.0).round();
        let x = ((LAYOUT_W - w) / 2.0).max(min_x).round();
        let y = 60.0 - 20.0 * (1.0 - shown);
        let p = self.pal;
        self.rrect(rect(x, y, w, h), h / 2.0, 0.0, p.toast, shown);
        self.rrect(rect(x, y, w, h), h / 2.0, 1.0, p.line, shown);
        let base = y + 1.0 + 18.0 + self.baseline(px, W400, lh);
        self.put(&text, px, W400, x + 1.0 + 34.0, base, p.text, shown);
    }
}

/// The simulator's stand-in for the picture: warm glows over diagonal bands, as the web panels paint
/// their backdrop in a desktop browser.
pub fn backdrop() -> Rgba {
    let (w, h) = (480, 270);
    let mut img = Rgba::new(w, h);
    let glows: [(f32, f32, [u8; 3], f32, f32); 3] = [
        (0.26, 0.32, [255, 148, 42], 0.38, 0.46),
        (0.68, 0.72, [74, 140, 214], 0.42, 0.44),
        (0.84, 0.14, [247, 236, 222], 0.32, 0.38),
    ];
    let diag = ((w * w + h * h) as f32).sqrt() / std::f32::consts::SQRT_2;
    for y in 0..h {
        for x in 0..w {
            let band = (((x + y) as f32 * 1920.0 / w as f32 / std::f32::consts::SQRT_2) / 40.0) as i32 % 2 == 0;
            img.set(x, y, if band { [0x3a, 0x40, 0x4c, 255] } else { [0x2a, 0x2f, 0x38, 255] });
            for (gx, gy, c, a, r) in glows.iter().rev() {
                let d = ((x as f32 - gx * w as f32).powi(2) + (y as f32 - gy * h as f32).powi(2)).sqrt() / diag;
                img.over(x, y, [c[0], c[1], c[2], 255], a * (1.0 - d / r).clamp(0.0, 1.0));
            }
        }
    }
    img
}
