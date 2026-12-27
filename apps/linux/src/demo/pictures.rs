// SPDX-License-Identifier: AGPL-3.0-only
//! Debug only: made-up pictures for the demo's conversations, drawn here from gradients and
//! shapes (a sunset over hills, a lake under peaks, a lemon cake as circles, a tiled pattern).
//! Never a photo, never a person. Whole ones are drawn once and kept; previews are small JPEGs
//! as the phone would send them.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use gtk::gdk_pixbuf::{Colorspace, InterpType, Pixbuf};
use gtk::glib;
use seam_computer::features::messages::FullPicture;
use seam_core::proto::v1::MessagePicture;

#[derive(Clone, Copy)]
pub enum Scene {
    Sunset,
    Lake,
    Cake,
    Tiles,
}

impl Scene {
    fn size(self) -> (u32, u32) {
        match self {
            Scene::Sunset => (1600, 1067),
            Scene::Lake => (1200, 1600),
            Scene::Cake => (1400, 1400),
            Scene::Tiles => (1600, 900),
        }
    }

    /// The colour at (x, y), each from 0 to 1.
    fn colour(self, x: f64, y: f64) -> [f64; 3] {
        let mix = |a: [f64; 3], b: [f64; 3], t: f64| {
            let t = t.clamp(0.0, 1.0);
            [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
        };
        match self {
            Scene::Sunset => {
                let hill = 0.72 + 0.06 * (x * 7.0).sin() + 0.03 * (x * 17.0 + 1.0).sin();
                let far = 0.64 + 0.05 * (x * 4.0 + 2.0).sin();
                let sun = ((x - 0.62).powi(2) + (y - 0.52).powi(2) * 2.25).sqrt();
                if y > hill {
                    mix([0.16, 0.10, 0.22], [0.08, 0.05, 0.12], (y - hill) * 3.0)
                } else if y > far {
                    [0.36, 0.20, 0.36]
                } else if sun < 0.09 {
                    [1.0, 0.86, 0.55]
                } else {
                    let sky = mix([0.27, 0.22, 0.52], [0.98, 0.55, 0.32], y / 0.64);
                    mix(sky, [1.0, 0.72, 0.42], (0.25 - sun) * 3.0)
                }
            }
            Scene::Lake => {
                let peak = (0.42 - 0.22 * (1.0 - ((x - 0.4).abs() * 2.6).min(1.0)))
                    .min(0.42 - 0.14 * (1.0 - ((x - 0.78).abs() * 3.4).min(1.0)));
                if y > 0.62 {
                    // The water: the sky and peaks, darker, rippled
                    let ripple = 0.03 * ((y * 140.0).sin() * 0.5 + 0.5);
                    let up = Scene::Lake.colour(x, 1.24 - y);
                    mix(up, [0.05, 0.22, 0.32], 0.45 + ripple)
                } else if y > 0.55 {
                    mix([0.12, 0.34, 0.24], [0.08, 0.24, 0.18], (y - 0.55) * 14.0)
                } else if y > peak {
                    let snow = y < peak + 0.05;
                    if snow {
                        [0.93, 0.95, 0.98]
                    } else {
                        mix([0.36, 0.42, 0.52], [0.20, 0.30, 0.32], (y - peak) * 5.0)
                    }
                } else {
                    mix([0.42, 0.66, 0.92], [0.80, 0.90, 0.98], y / 0.42)
                }
            }
            Scene::Cake => {
                let d = ((x - 0.5).powi(2) + (y - 0.54).powi(2)).sqrt();
                let plate = ((x - 0.5).powi(2) + ((y - 0.6) * 1.0).powi(2)).sqrt();
                let slice = (y - 0.54).atan2(x - 0.5);
                if d < 0.30 && !(slice > -0.4 && slice < 0.35) {
                    if d > 0.27 {
                        [0.86, 0.66, 0.30]
                    } else if ((x * 40.0).sin() * (y * 40.0).sin()) > 0.92 {
                        [0.98, 0.98, 0.88]
                    } else {
                        mix([1.0, 0.90, 0.38], [0.98, 0.82, 0.30], d / 0.3)
                    }
                } else if plate < 0.40 {
                    mix([0.98, 0.98, 0.98], [0.86, 0.87, 0.90], plate / 0.4)
                } else {
                    mix([0.62, 0.80, 0.74], [0.42, 0.64, 0.60], y)
                }
            }
            Scene::Tiles => {
                let (cx, cy) = ((x * 8.0).fract(), (y * 4.5).fract());
                let which = ((x * 8.0) as i32 + (y * 4.5) as i32) % 3;
                let tile = match which {
                    0 => [0.04, 0.50, 0.44],
                    1 => [0.95, 0.66, 0.24],
                    _ => [0.20, 0.36, 0.60],
                };
                let round = ((cx - 0.5).powi(2) + (cy - 0.5).powi(2)).sqrt();
                if cx < 0.06 || cy < 0.06 {
                    [0.96, 0.94, 0.90]
                } else if round < 0.28 {
                    mix(tile, [1.0, 1.0, 1.0], 0.55)
                } else {
                    tile
                }
            }
        }
    }

    fn draw(self, w: u32, h: u32) -> Pixbuf {
        let mut px = Vec::with_capacity((w * h * 3) as usize);
        for y in 0..h {
            for x in 0..w {
                let c = self.colour(x as f64 / w as f64, y as f64 / h as f64);
                px.extend(c.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8));
            }
        }
        Pixbuf::from_bytes(
            &glib::Bytes::from_owned(px),
            Colorspace::Rgb,
            false,
            8,
            w as i32,
            h as i32,
            (w * 3) as i32,
        )
    }
}

thread_local! {
    /// Whole pictures, by id: drawn on first use, and those "sent" in the demo.
    static WHOLE: RefCell<HashMap<String, FullPicture>> = RefCell::default();
}

fn jpeg(p: &Pixbuf, quality: u8) -> Vec<u8> {
    p.save_to_bufferv("jpeg", &[("quality", &quality.to_string())])
        .unwrap_or_default()
}

/// A picture in a text, as the phone describes it: its size and a small preview (none when
/// `preview` is false, as when the phone couldn't make one).
pub fn described(id: &str, scene: Scene, preview: bool) -> MessagePicture {
    // The demo's conversations are built often: each is drawn once
    if let Some(p) = DESCRIBED.with(|d| d.borrow().get(id).cloned()) {
        return p;
    }
    let (w, h) = scene.size();
    let k = 320.0 / w.max(h) as f64;
    let small = if preview {
        // Drawn at twice the size and scaled down, as a phone's preview is, so edges are soft
        let big = scene.draw((w as f64 * k * 2.0) as u32, (h as f64 * k * 2.0) as u32);
        big.scale_simple(
            (w as f64 * k) as i32,
            (h as f64 * k) as i32,
            InterpType::Bilinear,
        )
        .map(|p| jpeg(&p, 70))
        .unwrap_or_default()
    } else {
        Vec::new()
    };
    remember_scene(id, scene);
    let p = MessagePicture {
        id: id.into(),
        mime: "image/jpeg".into(),
        width: w,
        height: h,
        size: 0,
        preview: small,
    };
    DESCRIBED.with(|d| d.borrow_mut().insert(id.into(), p.clone()));
    p
}

thread_local! {
    static SCENES: RefCell<HashMap<String, Scene>> = RefCell::default();
    static DESCRIBED: RefCell<HashMap<String, MessagePicture>> = RefCell::default();
}

fn remember_scene(id: &str, scene: Scene) {
    SCENES.with(|s| s.borrow_mut().insert(id.into(), scene));
}

/// A picture the demo can draw whole.
pub fn known(id: &str) -> bool {
    WHOLE.with(|m| m.borrow().contains_key(id)) || SCENES.with(|s| s.borrow().contains_key(id))
}

/// The whole picture, drawn the first time it's asked for.
pub fn whole(id: &str) -> Option<FullPicture> {
    if let Some(p) = WHOLE.with(|m| m.borrow().get(id).cloned()) {
        return Some(p);
    }
    let scene = SCENES.with(|s| s.borrow().get(id).copied())?;
    let (w, h) = scene.size();
    // Drawn at half size (pixel by pixel is slow in a debug build) and scaled up in C
    let half = scene.draw(w / 2, h / 2);
    let drawn = half
        .scale_simple(w as i32, h as i32, InterpType::Bilinear)
        .unwrap_or(half);
    let p = FullPicture {
        mime: "image/jpeg".into(),
        data: Arc::from(jpeg(&drawn, 88)),
    };
    WHOLE.with(|m| m.borrow_mut().insert(id.into(), p.clone()));
    Some(p)
}

/// A picture "sent" here, kept as the core keeps it, by its text's client id.
pub fn keep(id: &str, data: Vec<u8>) {
    WHOLE.with(|m| {
        m.borrow_mut().insert(
            id.into(),
            FullPicture {
                mime: "image/jpeg".into(),
                data: Arc::from(data),
            },
        )
    });
}

/// A made-up picture's bytes, as if chosen from a file (the composer's demo chip).
pub fn file(scene: Scene) -> Vec<u8> {
    let (w, h) = scene.size();
    jpeg(&scene.draw(w / 2, h / 2), 90)
}

/// The Files page's `i`th made-up photo or, taller than wide, a phone's screen, as a JPEG.
pub fn photo(i: usize, (w, h): (u32, u32), quality: u8) -> Vec<u8> {
    // Pixel by pixel is slow in a debug build: a large one is drawn small and scaled up in C
    let k = (w.max(h) / 800).max(1);
    let small = if h > w {
        screen(i, w / k, h / k)
    } else {
        let scenes = [Scene::Sunset, Scene::Lake, Scene::Cake, Scene::Tiles];
        tinted(scenes[(i + i / 4) % 4], i, w / k, h / k)
    };
    let full = small.scale_simple(w as i32, h as i32, InterpType::Bilinear);
    jpeg(&full.unwrap_or(small), quality)
}

fn pixels(w: u32, h: u32, colour: impl Fn(f64, f64) -> [f64; 3]) -> Pixbuf {
    let mut px = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            let c = colour(x as f64 / w as f64, y as f64 / h as f64);
            px.extend(c.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8));
        }
    }
    let bytes = glib::Bytes::from_owned(px);
    let (w, h) = (w as i32, h as i32);
    Pixbuf::from_bytes(&bytes, Colorspace::Rgb, false, 8, w, h, w * 3)
}

/// A scene turned round and lit differently, so no two photos look the same.
fn tinted(scene: Scene, i: usize, w: u32, h: u32) -> Pixbuf {
    let light = [[1.0, 1.0, 1.0], [0.86, 0.94, 1.08], [1.08, 0.96, 0.84]][i / 4 % 3];
    pixels(w, h, |x, y| {
        let c = scene.colour(if i % 8 > 3 { 1.0 - x } else { x }, y);
        [c[0] * light[0], c[1] * light[1], c[2] * light[2]]
    })
}

/// A made-up app: a coloured bar, then rows or bubbles.
fn screen(i: usize, w: u32, h: u32) -> Pixbuf {
    let accents = [
        [0.04, 0.50, 0.44],
        [0.40, 0.31, 0.64],
        [0.78, 0.33, 0.24],
        [0.18, 0.44, 0.87],
    ];
    let (accent, dark) = (accents[i % 4], i % 3 == 2);
    let (ground, line) = if dark {
        ([0.10, 0.12, 0.13], [0.24, 0.27, 0.29])
    } else {
        ([0.97, 0.97, 0.98], [0.85, 0.87, 0.89])
    };
    pixels(w, h, move |x, y| {
        let (row, within) = (
            ((y - 0.14) * 9.0).floor() as i64,
            ((y - 0.14) * 9.0).fract(),
        );
        let inset = |a: f64, b: f64| x > a && x < b && (0.18..0.78).contains(&within);
        if y < 0.12 {
            accent
        } else if y < 0.14 || y > 0.94 {
            ground
        } else if i.is_multiple_of(2) {
            match row % 3 {
                0 if inset(0.08, 0.66) => line,
                1 if inset(0.38, 0.92) => accent,
                2 if inset(0.08, 0.52) => line,
                _ => ground,
            }
        } else if inset(0.08, 0.26) {
            accent
        } else if x > 0.34 && x < 0.86 && (0.26..0.38).contains(&within)
            || x > 0.34 && x < 0.64 && (0.52..0.62).contains(&within)
        {
            line
        } else {
            ground
        }
    })
}
