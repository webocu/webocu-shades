//! The web panel's transition curves (the same as the web dock's).

/// CSS cubic-bezier(x1, y1, x2, y2) at progress `t` (0..1).
pub fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t == 0.0 || t == 1.0 {
        return t;
    }
    let curve = |a: f32, b: f32, s: f32| {
        let u = 1.0 - s;
        3.0 * u * u * s * a + 3.0 * u * s * s * b + s * s * s
    };
    // Solve x(s) = t for s by bisection, then return y(s).
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..30 {
        let mid = (lo + hi) / 2.0;
        if curve(x1, x2, mid) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    curve(y1, y2, (lo + hi) / 2.0)
}

/// cubic-bezier(0.22, 0.61, 0.36, 1): the panel's entrance.
pub fn out_quart(t: f32) -> f32 {
    bezier(0.22, 0.61, 0.36, 1.0, t)
}

/// CSS ease-out: the scroll of the rows and the balloons.
pub fn ease_out(t: f32) -> f32 {
    bezier(0.0, 0.0, 0.58, 1.0, t)
}

/// A value that glides to its target over `ms` milliseconds along `curve`.
#[derive(Clone, Copy, Debug)]
pub struct Glide {
    from: f32,
    to: f32,
    start: f32,
    ms: f32,
}

impl Glide {
    pub fn new(v: f32) -> Glide {
        Glide { from: v, to: v, start: 0.0, ms: 0.0 }
    }

    pub fn at(&self, now: f32, curve: fn(f32) -> f32) -> f32 {
        if self.ms <= 0.0 || now >= self.start + self.ms {
            return self.to;
        }
        self.from + (self.to - self.from) * curve((now - self.start) / self.ms)
    }

    pub fn target(&self) -> f32 {
        self.to
    }

    /// Heads for `to` from wherever the value is now.
    pub fn go(&mut self, to: f32, now: f32, ms: f32, curve: fn(f32) -> f32) {
        if (to - self.to).abs() < 1e-4 {
            return;
        }
        self.from = self.at(now, curve);
        self.to = to;
        self.start = now;
        self.ms = ms;
    }

    /// At `v` at once, with no motion.
    pub fn set(&mut self, v: f32) {
        *self = Glide::new(v);
    }

    pub fn moving(&self, now: f32) -> bool {
        self.ms > 0.0 && now < self.start + self.ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curve_ends_and_shape() {
        assert_eq!(out_quart(0.0), 0.0);
        assert_eq!(out_quart(1.0), 1.0);
        assert!(out_quart(0.5) > 0.8, "a fast start: {}", out_quart(0.5));
        assert!((bezier(0.0, 0.0, 1.0, 1.0, 0.3) - 0.3).abs() < 1e-3);
    }

    #[test]
    fn glide() {
        let mut g = Glide::new(1.0);
        g.go(2.0, 100.0, 160.0, out_quart);
        assert_eq!(g.at(100.0, out_quart), 1.0);
        assert!(g.moving(200.0));
        assert_eq!(g.at(260.0, out_quart), 2.0);
        assert!(!g.moving(260.0));
    }
}
