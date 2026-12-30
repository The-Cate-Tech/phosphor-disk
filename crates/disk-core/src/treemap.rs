// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Rectangles whose areas match the sizes, as square as possible (the "squarified"
//! layout of Bruls, Huizing and van Wijk, written from the description).

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn has(&self, x: f64, y: f64) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn inset(&self, side: f64, top: f64) -> Rect {
        Rect { x: self.x + side, y: self.y + top, w: (self.w - 2.0 * side).max(0.0), h: (self.h - top - side).max(0.0) }
    }
}

/// One rectangle per size, in the same order. Sizes must come largest first.
pub fn layout(sizes: &[u64], area: Rect) -> Vec<Rect> {
    let total: f64 = sizes.iter().map(|s| *s as f64).sum();
    let mut out = vec![];
    if total <= 0.0 || area.w <= 0.0 || area.h <= 0.0 {
        return vec![Rect { x: area.x, y: area.y, w: 0.0, h: 0.0 }; sizes.len()];
    }
    let scale = area.w * area.h / total;
    let a: Vec<f64> = sizes.iter().map(|s| *s as f64 * scale).collect();
    let (mut left, mut i) = (area, 0);
    while i < a.len() {
        let side = left.w.min(left.h).max(1e-9);
        // The worst shape in a row of these areas along `side`.
        let worst =
            |row: &[f64], sum: f64| row.iter().map(|r| ((side * side * r) / (sum * sum)).max(sum * sum / (side * side * r))).fold(0.0, f64::max);
        let (mut n, mut sum) = (1, a[i]);
        while i + n < a.len() && a[i + n] > 0.0 && worst(&a[i..=i + n], sum + a[i + n]) <= worst(&a[i..i + n], sum) {
            sum += a[i + n];
            n += 1;
        }
        let deep = sum / side;
        let mut at = 0.0;
        for r in &a[i..i + n] {
            let long = if sum > 0.0 { side * r / sum } else { 0.0 };
            out.push(if left.w >= left.h {
                Rect { x: left.x, y: left.y + at, w: deep, h: long }
            } else {
                Rect { x: left.x + at, y: left.y, w: long, h: deep }
            });
            at += long;
        }
        if left.w >= left.h {
            left.x += deep;
            left.w = (left.w - deep).max(0.0);
        } else {
            left.y += deep;
            left.h = (left.h - deep).max(0.0);
        }
        i += n;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn areas_match_and_nothing_sticks_out() {
        let area = Rect { x: 10.0, y: 20.0, w: 600.0, h: 400.0 };
        let sizes = [6_000_000_000_000u64, 6, 4, 3, 2, 2, 1];
        for s in [&sizes[1..], &sizes[..], &[5, 0, 0], &[1; 300]] {
            let r = layout(s, area);
            assert_eq!(r.len(), s.len());
            let total: f64 = s.iter().map(|s| *s as f64).sum();
            for (r, s) in r.iter().zip(s) {
                assert!((r.w * r.h - *s as f64 / total * 240_000.0).abs() < 1.0, "{r:?} {s}");
                assert!(r.x >= 9.99 && r.y >= 19.99 && r.x + r.w <= 610.01 && r.y + r.h <= 420.01, "{r:?}");
            }
        }
        assert_eq!(layout(&[], area), []);
        assert_eq!(layout(&[0, 0], area).len(), 2);
    }
}
