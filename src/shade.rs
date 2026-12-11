//! The layer: how dark and in which colour it lies over the picture.
//!
//! The compositor only lays our surface over the screen ("over" with our alpha); it cannot multiply
//! the picture, so a tint is coloured light mixed in, as screen filter apps do. With dimming `d` and a
//! tint `c` of strength `s` the screen shows
//!
//!   under · (1 − d) · (1 − s)  +  c · s
//!
//! which is one premultiplied colour: alpha `1 − (1 − d)(1 − s)`, colour `c · s`.

use crate::paint::Colour;

/// The tints, in the order the tile goes through them: none, the warm ones, round the colour wheel,
/// sepia last.
pub const TINTS: &[&str] = &[
    "none", "warm", "amber", "orange", "red", "crimson", "rose", "magenta", "purple", "blue", "cyan", "teal", "green",
    "lime", "yellow", "sepia",
];

pub fn tint_rgb(name: &str) -> [u8; 3] {
    match name {
        "warm" => [255, 168, 88],
        "amber" => [255, 140, 0],
        "orange" => [255, 96, 0],
        "red" => [255, 32, 0],
        "crimson" => [200, 0, 40],
        "rose" => [255, 80, 130],
        "magenta" => [230, 0, 200],
        "purple" => [140, 40, 255],
        "blue" => [40, 96, 255],
        "cyan" => [0, 200, 255],
        "teal" => [0, 170, 150],
        "green" => [40, 200, 80],
        "lime" => [160, 220, 0],
        "yellow" => [255, 215, 0],
        "sepia" => [112, 66, 20],
        _ => [0, 0, 0],
    }
}

/// A preset: dimming and tint strength in percent, the tint's name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub dim: i64,
    pub tint: &'static str,
    pub strength: i64,
}

/// The presets, in the order the big tile goes through them; "custom" is the user's own values.
pub const PRESETS: &[&str] =
    &["night", "cinema", "reading", "red", "evening", "dark", "soft", "vintage", "cool", "custom"];

pub fn preset(name: &str) -> Option<Look> {
    Some(match name {
        "night" => Look { dim: 40, tint: "amber", strength: 30 },
        "cinema" => Look { dim: 25, tint: "none", strength: 0 },
        "reading" => Look { dim: 15, tint: "warm", strength: 20 },
        "red" => Look { dim: 55, tint: "red", strength: 45 },
        "evening" => Look { dim: 25, tint: "orange", strength: 30 },
        "dark" => Look { dim: 60, tint: "none", strength: 0 },
        "soft" => Look { dim: 10, tint: "none", strength: 0 },
        "vintage" => Look { dim: 20, tint: "sepia", strength: 40 },
        "cool" => Look { dim: 15, tint: "blue", strength: 15 },
        _ => return None,
    })
}

/// The layer's colour, premultiplied by its alpha: what the window holds where nothing else is drawn
/// (the compositor blends premultiplied surfaces). Fully transparent when there is nothing to show.
pub fn premultiplied(look: &Look) -> Colour {
    let (d, s) = ((look.dim as f32 / 100.0).clamp(0.0, 1.0), strength(look));
    let a = 1.0 - (1.0 - d) * (1.0 - s);
    let c = tint_rgb(look.tint);
    let k = |v: u8| (v as f32 * s).round() as u8;
    [k(c[0]), k(c[1]), k(c[2]), (a * 255.0).round() as u8]
}

/// The same layer as a straight-alpha colour, to blend over a picture with SDL's blend mode (the
/// simulator's backdrop).
pub fn straight(look: &Look) -> Colour {
    let p = premultiplied(look);
    if p[3] == 0 {
        return [0, 0, 0, 0];
    }
    let a = p[3] as f32 / 255.0;
    let k = |v: u8| (v as f32 / a).round().clamp(0.0, 255.0) as u8;
    [k(p[0]), k(p[1]), k(p[2]), p[3]]
}

/// A tint of "none" has no strength, whatever the slider says.
fn strength(look: &Look) -> f32 {
    if look.tint == "none" {
        0.0
    } else {
        (look.strength as f32 / 100.0).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the screen shows over a pixel `under`, compositing the premultiplied layer.
    fn over(under: [u8; 3], layer: Colour) -> [u8; 3] {
        let a = layer[3] as f32 / 255.0;
        let k = |i: usize| (layer[i] as f32 + under[i] as f32 * (1.0 - a)).round() as u8;
        [k(0), k(1), k(2)]
    }

    #[test]
    fn dimming_only() {
        let l = premultiplied(&Look { dim: 40, tint: "none", strength: 50 });
        assert_eq!(l, [0, 0, 0, 102], "40 % black; a tint of none has no strength");
        assert_eq!(over([200, 100, 50], l), [120, 60, 30]);
        assert_eq!(premultiplied(&Look { dim: 0, tint: "none", strength: 0 }), [0, 0, 0, 0], "nothing to show");
    }

    #[test]
    fn dimming_and_tint() {
        let look = Look { dim: 50, tint: "amber", strength: 20 };
        let l = premultiplied(&look);
        assert_eq!(l, [51, 28, 0, 153], "alpha 1-(0.5·0.8) = 0.6, colour 0.2·amber");
        // White under it: half as bright, times 0.8, plus a fifth of amber.
        assert_eq!(over([255, 255, 255], l), [153, 130, 102]);
        let s = straight(&look);
        assert_eq!(s[3], 153);
        // SDL's blend of the straight colour over the picture gives the same screen.
        let a = s[3] as f32 / 255.0;
        let blend = |i: usize| (s[i] as f32 * a + 255.0 * (1.0 - a)).round() as u8;
        assert!((blend(0) as i32 - 153).abs() <= 1 && (blend(1) as i32 - 130).abs() <= 1 && blend(2) == 102);
    }

    #[test]
    fn presets_are_known_tints() {
        assert_eq!(TINTS.len(), 16, "None and 15 colours");
        assert_eq!(PRESETS.len(), 10, "9 presets and Custom");
        assert_eq!(PRESETS.iter().filter(|p| preset(p).is_none()).collect::<Vec<_>>(), [&"custom"]);
        for t in &TINTS[1..] {
            assert_ne!(tint_rgb(t), [0, 0, 0], "{t} has a colour");
        }
        for p in PRESETS.iter().filter_map(|p| preset(p)) {
            assert!(TINTS.contains(&p.tint), "{p:?}");
            assert!(p.dim % 5 == 0 && p.strength % 5 == 0 && p.dim <= 90 && p.strength <= 80, "{p:?}");
        }
        assert_eq!(preset("custom"), None);
        assert_eq!(tint_rgb("nope"), [0, 0, 0]);
    }
}
