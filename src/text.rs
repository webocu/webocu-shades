//! Text with the TV's own fonts (LG Smart UI, as the web panel's font-family asks first), rasterised
//! with ab_glyph into white coverage masks that are tinted when drawn. ab_glyph reads a glyph only
//! when it is drawn: LG's fonts are large, and parsing all of them up front took seconds on the TV.

use crate::paint::Rgba;
use ab_glyph::{point, Font, FontVec, GlyphId, PxScale, ScaleFont};

pub struct Face {
    font: FontVec,
    /// ab_glyph scales by ascent - descent; CSS sizes by the em square.
    em_to_height: f32,
    pub path: String,
}

/// A line of text drawn into an image: `baseline` is where the baseline sits in it, `left` how far
/// the pen starts from the image's left edge, `advance` the width CSS would give the text.
pub struct Line {
    pub img: Rgba,
    pub baseline: i32,
    pub left: i32,
    pub advance: f32,
}

impl Face {
    pub fn load(path: &str) -> Option<Face> {
        let t0 = std::time::Instant::now();
        let bytes = std::fs::read(path).ok()?;
        let read = t0.elapsed().as_millis();
        let font = FontVec::try_from_vec(bytes).ok()?;
        let em = font.units_per_em().unwrap_or(1000.0);
        let em_to_height = font.height_unscaled() / em;
        crate::log!("font {path}: read {read} ms, parse {} ms", t0.elapsed().as_millis() - read);
        Some(Face { font, em_to_height, path: path.to_string() })
    }

    /// The scale for a CSS font-size of `px`.
    fn scale(&self, px: f32) -> PxScale {
        PxScale::from(px * self.em_to_height)
    }

    /// Ascent and descent (positive, below the baseline) at `px`.
    pub fn extent(&self, px: f32) -> (f32, f32) {
        let s = self.font.as_scaled(self.scale(px));
        (s.ascent(), -s.descent())
    }

    /// Where the baseline sits in a CSS line box `line_height` tall (half-leading above and below).
    pub fn baseline_in(&self, px: f32, line_height: f32) -> f32 {
        let (asc, desc) = self.extent(px);
        (line_height - (asc + desc)) / 2.0 + asc
    }

    fn glyphs(&self, s: &str, px: f32) -> (Vec<(GlyphId, f32)>, f32) {
        let scaled = self.font.as_scaled(self.scale(px));
        let mut pen = 0.0;
        let mut prev: Option<GlyphId> = None;
        let mut out = Vec::new();
        for c in s.chars() {
            let g = scaled.glyph_id(c);
            if let Some(p) = prev {
                pen += scaled.kern(p, g);
            }
            out.push((g, pen));
            pen += scaled.h_advance(g);
            prev = Some(g);
        }
        (out, pen)
    }

    pub fn measure(&self, s: &str, px: f32) -> f32 {
        self.glyphs(s, px).1
    }

    pub fn line(&self, s: &str, px: f32) -> Line {
        let (asc, desc) = self.extent(px);
        let pad = (px * 0.25).ceil() as i32 + 2;
        let (glyphs, advance) = self.glyphs(s, px);
        let baseline = asc.ceil() as i32 + pad;
        let w = advance.ceil() as i32 + 2 * pad;
        let h = (asc + desc).ceil() as i32 + 2 * pad;
        let mut img = Rgba::new(w.max(1), h.max(1));
        let scale = self.scale(px);
        for (id, x) in glyphs {
            let glyph = id.with_scale_and_position(scale, point(pad as f32 + x, baseline as f32));
            let Some(outline) = self.font.outline_glyph(glyph) else {
                continue;
            };
            let b = outline.px_bounds();
            let (ox, oy) = (b.min.x as i32, b.min.y as i32);
            outline.draw(|gx, gy, cover| {
                let (tx, ty) = (ox + gx as i32, oy + gy as i32);
                if tx < 0 || ty < 0 || tx >= img.w || ty >= img.h {
                    return;
                }
                let a = (cover.clamp(0.0, 1.0) * 255.0).round() as u8;
                let old = img.get(tx, ty)[3];
                img.set(tx, ty, [255, 255, 255, old.max(a)]);
            });
        }
        Line { img, baseline, left: pad, advance }
    }

    /// Words wrapped to `max` pixels (CSS white-space: normal).
    pub fn wrap(&self, s: &str, px: f32, max: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut cur = String::new();
        for word in s.split_whitespace() {
            let next = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if !cur.is_empty() && self.measure(&next, px) > max {
                lines.push(std::mem::take(&mut cur));
                cur = word.to_string();
            } else {
                cur = next;
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
        lines
    }
}

/// The fonts: by CSS weight, 400 (`faces[0]`), 600 (`faces[1]`, the window's titles) and 700
/// (`faces[2]`: the clock, the date, the letter tiles).
pub struct Fonts {
    pub faces: [Face; 3],
}

impl Fonts {
    /// LG Smart UI from the dirs (the TV's /usr/share/fonts), else any TrueType font there, else the
    /// desktop's DejaVu (simulator without fixtures).
    pub fn find(dirs: &[String]) -> Option<Fonts> {
        let pick = |names: &[&str]| {
            dirs.iter().flat_map(|d| names.iter().map(move |n| format!("{d}/{n}"))).find_map(|p| Face::load(&p))
        };
        let any = || {
            dirs.iter().find_map(|d| {
                let mut files: Vec<_> = std::fs::read_dir(d)
                    .ok()?
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ttf")))
                    .collect();
                files.sort();
                files.iter().find_map(|p| Face::load(&p.to_string_lossy()))
            })
        };
        let regular = pick(&["LG_Smart_UI-Regular.ttf", "DejaVuSans.ttf"]).or_else(any)?;
        let bold = pick(&["LG_Smart_UI-Bold.ttf", "LG_Smart_UI-SemiBold.ttf", "DejaVuSans-Bold.ttf"])
            .or_else(|| Face::load(&regular.path))?;
        let semi = pick(&["LG_Smart_UI-SemiBold.ttf"]).or_else(|| Face::load(&bold.path))?;
        Some(Fonts { faces: [regular, semi, bold] })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dejavu_metrics_and_drawing() {
        let Some(f) = Face::load("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf") else {
            return; // no desktop font here
        };
        let (asc, desc) = f.extent(28.0);
        assert!(asc > 20.0 && asc < 30.0 && desc > 4.0 && desc < 10.0, "{asc} {desc}");
        let w = f.measure("Starting", 28.0);
        assert!(w > 90.0 && w < 140.0, "{w}");
        let line = f.line("Hi", 28.0);
        assert!(line.img.px.chunks(4).any(|p| p[3] == 255), "glyphs are drawn");
        assert_eq!(f.wrap("one two three", 28.0, 80.0).len(), 3);
    }
}
