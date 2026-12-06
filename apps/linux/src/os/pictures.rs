// SPDX-License-Identifier: AGPL-3.0-only
//! Pictures through gdk-pixbuf, the desktop's image codecs: a picture chosen, dropped or pasted
//! is decoded (turned the right way up, already shrunk to the sending size as it loads), flattened
//! onto white and encoded as a JPEG small enough to send (`model::messages::pictures::shrink`
//! picks the sizes and qualities). And pictures from the phone are decoded for the screen.
//! Nothing here is written to disk, and nothing about a picture is logged (rule 6).

use gtk::gdk_pixbuf::{Colorspace, InterpType, Pixbuf, PixbufLoader};
use gtk::prelude::*;
use gtk::{gdk, glib};
use seam_core::features::messages::pictures::SEND_SIDE;

use crate::model::messages::pictures::{Prepared, scaled, shrink};

/// Makes a picture ready to send, from a file's or the clipboard's bytes. None when it isn't a
/// picture the desktop can read. Slow for a big one: run it off the main thread.
pub fn prepare(data: &[u8]) -> Option<Prepared> {
    let loader = PixbufLoader::new();
    // Decoded straight at the sending size: a big photo never sits in memory whole
    loader.connect_size_prepared(|l, w, h| {
        let (sw, sh) = scaled(w.max(1) as u32, h.max(1) as u32, SEND_SIDE);
        if (sw as i32, sh as i32) != (w, h) {
            l.set_size(sw as i32, sh as i32);
        }
    });
    let written = loader.write(data);
    // Closed either way, or the loader complains when it's dropped
    let closed = loader.close();
    written.ok()?;
    closed.ok()?;
    let pixbuf = loader.pixbuf()?;
    // A phone photo's EXIF says which way is up
    let pixbuf = pixbuf.apply_embedded_orientation().unwrap_or(pixbuf);
    let (w, h) = (pixbuf.width() as u32, pixbuf.height() as u32);
    shrink(w, h, |sw, sh, quality| {
        let (sw, sh) = (sw as i32, sh as i32);
        // JPEG has no transparency: what's see-through goes onto white, as it would on paper
        let flat = Pixbuf::new(Colorspace::Rgb, false, 8, sw, sh)?;
        flat.fill(0xFFFF_FFFF);
        pixbuf.composite(
            &flat,
            0,
            0,
            sw,
            sh,
            0.0,
            0.0,
            sw as f64 / w as f64,
            sh as f64 / h as f64,
            InterpType::Hyper,
            255,
        );
        flat.save_to_bufferv("jpeg", &[("quality", &quality.to_string())])
            .ok()
    })
}

/// A picture for the screen: a JPEG, PNG or TIFF through GTK's own loaders, anything else
/// (a GIF from the phone) through gdk-pixbuf's.
pub fn texture(data: &[u8]) -> Option<gdk::Texture> {
    if data.is_empty() {
        return None;
    }
    let bytes = glib::Bytes::from(data);
    if let Ok(t) = gdk::Texture::from_bytes(&bytes) {
        return Some(t);
    }
    let loader = PixbufLoader::new();
    let written = loader.write_bytes(&bytes);
    let closed = loader.close();
    written.ok()?;
    closed.ok()?;
    #[allow(deprecated)] // GTK has no other way from a pixbuf, and glycin isn't everywhere yet
    loader.pixbuf().map(|p| gdk::Texture::for_pixbuf(&p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use seam_core::features::messages::pictures::MAX_SEND_BYTES;

    /// A made-up picture: a gradient, with or without see-through parts, encoded as `kind`.
    fn picture(w: i32, h: i32, alpha: bool, kind: &str) -> Vec<u8> {
        let n = if alpha { 4 } else { 3 };
        let mut px = Vec::with_capacity((w * h * n) as usize);
        for y in 0..h {
            for x in 0..w {
                // Noise as well as a gradient, so a JPEG of it isn't tiny
                let noise = ((x * 7919 + y * 104_729) % 61) as u8;
                px.extend([
                    (x * 255 / w) as u8 ^ noise,
                    (y * 255 / h) as u8,
                    128 ^ noise,
                ]);
                if alpha {
                    px.push(if x < w / 2 { 0 } else { 255 });
                }
            }
        }
        let p = Pixbuf::from_bytes(
            &glib::Bytes::from_owned(px),
            Colorspace::Rgb,
            alpha,
            8,
            w,
            h,
            w * n,
        );
        p.save_to_bufferv(kind, &[]).unwrap()
    }

    #[test]
    fn a_big_picture_goes_as_a_jpeg_within_the_sending_limits() {
        let p = prepare(&picture(3000, 2000, false, "png")).unwrap();
        assert_eq!(&p.data[..3], &[0xFF, 0xD8, 0xFF], "a JPEG");
        assert!(p.width.max(p.height) <= SEND_SIDE);
        assert!(
            (p.width as f64 / p.height as f64 - 1.5).abs() < 0.01,
            "its shape kept"
        );
        assert!(p.data.len() <= MAX_SEND_BYTES);
        assert!(!p.too_big);
        // What the core is handed is what it checks
        assert!(seam_core::features::messages::pictures::is_picture(
            "image/jpeg",
            &p.data
        ));
    }

    #[test]
    fn a_small_picture_isnt_enlarged() {
        let p = prepare(&picture(320, 200, false, "jpeg")).unwrap();
        assert_eq!((p.width, p.height), (320, 200));
    }

    #[test]
    fn see_through_parts_go_onto_white() {
        let p = prepare(&picture(64, 64, true, "png")).unwrap();
        let back = Pixbuf::from_read(std::io::Cursor::new(p.data)).unwrap();
        assert!(!back.has_alpha());
        let px = back.read_pixel_bytes();
        // The left half was see-through: white now, near enough after JPEG
        assert!(px[..3].iter().all(|&c| c > 230), "{:?}", &px[..3]);
    }

    #[test]
    fn what_isnt_a_picture_isnt_prepared() {
        assert!(prepare(b"not a picture at all").is_none());
        assert!(prepare(&[]).is_none());
        assert!(texture(b"nope").is_none());
        assert!(texture(&[]).is_none());
    }

    #[test]
    fn a_jpeg_from_the_phone_draws() {
        let t = texture(&picture(40, 30, false, "jpeg")).unwrap();
        assert_eq!((t.width(), t.height()), (40, 30));
    }
}
