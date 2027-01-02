use std::io::Cursor;

use image::{ImageFormat, Rgba, RgbaImage};

/// HSV representation used by FOLIO's continuous color range circle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HsvColor {
    /// Hue angle in `[0.0, 360.0)` degrees (0° = Red on the right / +X axis).
    pub hue_deg: f32,
    /// Saturation in `[0.0, 1.0]` (`0.0` at center, `1.0` at rim).
    pub saturation: f32,
    /// Value / brightness in `[0.0, 1.0]` (`1.0` bright, `0.0` black).
    pub value: f32,
}

impl HsvColor {
    pub fn new(hue_deg: f32, saturation: f32, value: f32) -> Self {
        let mut h = hue_deg % 360.0;
        if h < 0.0 {
            h += 360.0;
        }
        Self {
            hue_deg: if h >= 360.0 { 0.0 } else { h },
            saturation: saturation.clamp(0.0, 1.0),
            value: value.clamp(0.0, 1.0),
        }
    }
}

/// Convert HSV color to 8-bit `(r, g, b)`.
pub fn hsv_to_rgb(hsv: HsvColor) -> (u8, u8, u8) {
    let h = ((hsv.hue_deg % 360.0) + 360.0) % 360.0;
    let s = hsv.saturation.clamp(0.0, 1.0);
    let v = hsv.value.clamp(0.0, 1.0);

    let c = v * s;
    let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
    let m = v - c;

    let (r1, g1, b1) = match h {
        h if h < 60.0 => (c, x, 0.0),
        h if h < 120.0 => (x, c, 0.0),
        h if h < 180.0 => (0.0, c, x),
        h if h < 240.0 => (0.0, x, c),
        h if h < 300.0 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };

    (
        ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

/// Format an HSV color as lowercase `#rrggbb`.
pub fn hsv_to_hex(hsv: HsvColor) -> String {
    let (r, g, b) = hsv_to_rgb(hsv);
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Convert 8-bit `(r, g, b)` to `HsvColor`.
pub fn rgb_to_hsv(r: u8, g: u8, b: u8) -> HsvColor {
    let rf = f32::from(r) / 255.0;
    let gf = f32::from(g) / 255.0;
    let bf = f32::from(b) / 255.0;

    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let delta = max - min;

    let hue_deg = if delta <= 1e-6 {
        0.0
    } else if (max - rf).abs() <= 1e-6 {
        60.0 * (((gf - bf) / delta).rem_euclid(6.0))
    } else if (max - gf).abs() <= 1e-6 {
        60.0 * (((bf - rf) / delta) + 2.0)
    } else {
        60.0 * (((rf - gf) / delta) + 4.0)
    };

    let saturation = if max <= 1e-6 { 0.0 } else { delta / max };
    HsvColor::new(hue_deg, saturation, max)
}

/// Parse `#rgb` or `#rrggbb` (with or without leading `#`) into `HsvColor`.
pub fn hex_to_hsv(hex: &str) -> Option<HsvColor> {
    let clean = hex.trim().trim_start_matches('#');
    let (r, g, b) = match clean.len() {
        3 => {
            let bytes = clean.as_bytes();
            let nibble = |b: u8| match b {
                b'0'..=b'9' => Some(b - b'0'),
                b'a'..=b'f' => Some(b - b'a' + 10),
                b'A'..=b'F' => Some(b - b'A' + 10),
                _ => None,
            };
            let rn = nibble(bytes[0])?;
            let gn = nibble(bytes[1])?;
            let bn = nibble(bytes[2])?;
            ((rn << 4) | rn, (gn << 4) | gn, (bn << 4) | bn)
        }
        6 | 8 => {
            let r = u8::from_str_radix(&clean[0..2], 16).ok()?;
            let g = u8::from_str_radix(&clean[2..4], 16).ok()?;
            let b = u8::from_str_radix(&clean[4..6], 16).ok()?;
            (r, g, b)
        }
        _ => return None,
    };
    Some(rgb_to_hsv(r, g, b))
}

/// Convert pointer offset `(dx, dy)` relative to wheel center into `(hue_deg, saturation)`.
/// Saturation is clamped to `[0.0, 1.0]` at `radius`.
pub fn wheel_offset_to_hs(dx: f32, dy: f32, radius: f32) -> (f32, f32) {
    if radius <= f32::EPSILON {
        return (0.0, 0.0);
    }
    let dist = (dx * dx + dy * dy).sqrt();
    let sat = (dist / radius).clamp(0.0, 1.0);
    let mut hue = dy.atan2(dx).to_degrees();
    if hue < 0.0 {
        hue += 360.0;
    }
    (if hue >= 360.0 { 0.0 } else { hue }, sat)
}

/// Inverse of [`wheel_offset_to_hs`]: converts `(hue_deg, saturation)` back to `(dx, dy)`
/// relative to wheel center.
pub fn hs_to_wheel_offset(hue_deg: f32, saturation: f32, radius: f32) -> (f32, f32) {
    let rad = hue_deg.to_radians();
    let r = saturation.clamp(0.0, 1.0) * radius.max(0.0);
    (r * rad.cos(), r * rad.sin())
}

/// Generates a supersampled, subpixel anti-aliased RGBA PNG of the full-brightness (`V = 1.0`)
/// HSV color disc (`diameter_px × diameter_px`) with transparent pixels outside the circle.
pub fn wheel_disc_png_bytes(diameter_px: u32) -> Vec<u8> {
    let size = diameter_px.max(2);
    let mut img = RgbaImage::new(size, size);
    let radius = size as f32 * 0.5;
    let rim = (radius - 1.0).max(1.0);

    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 + 0.5 - radius;
            let dy = y as f32 + 0.5 - radius;
            let dist = (dx * dx + dy * dy).sqrt();
            // Smooth 1.5px edge feathering for crisp anti-aliased circular boundary.
            let coverage = ((rim - dist + 0.75) / 1.5).clamp(0.0, 1.0);
            if coverage <= 0.0 {
                img.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                continue;
            }
            let (hue_deg, sat) = wheel_offset_to_hs(dx, dy, rim);
            let (r, g, b) = hsv_to_rgb(HsvColor::new(hue_deg, sat, 1.0));
            let alpha = (coverage * 255.0).round() as u8;
            img.put_pixel(x, y, Rgba([r, g, b, alpha]));
        }
    }

    let mut out = Vec::new();
    let _ = img.write_to(&mut Cursor::new(&mut out), ImageFormat::Png);
    out
}

/// Generates a horizontal `width × 1` black-alpha gradient PNG (`#000000ff` left -> `#00000000`
/// right) to shade any hue/saturation background pill smoothly across Value `0.0..1.0`.
pub fn brightness_ramp_png_bytes(width: u32) -> Vec<u8> {
    let w = width.max(2);
    let mut img = RgbaImage::new(w, 1);
    let denom = (w - 1) as f32;
    for x in 0..w {
        let t = x as f32 / denom;
        let alpha = ((1.0 - t) * 255.0).round().clamp(0.0, 255.0) as u8;
        img.put_pixel(x, 0, Rgba([0, 0, 0, alpha]));
    }
    let mut out = Vec::new();
    let _ = img.write_to(&mut Cursor::new(&mut out), ImageFormat::Png);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_rgb_hex_roundtrips_primaries_and_grays() {
        assert_eq!(hsv_to_hex(HsvColor::new(0.0, 1.0, 1.0)), "#ff0000");
        assert_eq!(hsv_to_hex(HsvColor::new(120.0, 1.0, 1.0)), "#00ff00");
        assert_eq!(hsv_to_hex(HsvColor::new(240.0, 1.0, 1.0)), "#0000ff");
        assert_eq!(hsv_to_hex(HsvColor::new(180.0, 0.0, 1.0)), "#ffffff");
        assert_eq!(hsv_to_hex(HsvColor::new(42.0, 0.5, 0.0)), "#000000");

        let blue = hex_to_hsv("#3b82f6").expect("valid hex");
        assert_eq!(hsv_to_hex(blue), "#3b82f6");

        let short = hex_to_hsv("#f80").expect("valid short hex");
        assert_eq!(hsv_to_hex(short), "#ff8800");
    }

    #[test]
    fn wheel_coordinates_map_center_rim_and_invert_cleanly() {
        let (h0, s0) = wheel_offset_to_hs(0.0, 0.0, 80.0);
        assert!((s0 - 0.0).abs() < 1e-4);
        assert!((h0 - 0.0).abs() < 1e-4);

        let (h_right, s_right) = wheel_offset_to_hs(80.0, 0.0, 80.0);
        assert!((h_right - 0.0).abs() < 1e-3);
        assert!((s_right - 1.0).abs() < 1e-4);

        // Points past the rim clamp smoothly to saturation 1.0 without altering hue.
        let (h_far, s_far) = wheel_offset_to_hs(0.0, 200.0, 80.0);
        assert!((h_far - 90.0).abs() < 1e-3);
        assert!((s_far - 1.0).abs() < 1e-4);

        // Inverse mapping lands back on the original offset inside the disc.
        let (h, s) = wheel_offset_to_hs(-30.0, 40.0, 80.0);
        let (dx, dy) = hs_to_wheel_offset(h, s, 80.0);
        assert!((dx - (-30.0)).abs() < 1e-3);
        assert!((dy - 40.0).abs() < 1e-3);
    }

    #[test]
    fn wheel_disc_and_brightness_ramp_render_valid_antialiased_pngs() {
        let disc_png = wheel_disc_png_bytes(64);
        assert!(disc_png.starts_with(b"\x89PNG\r\n\x1a\n"));
        let decoded = image::load_from_memory(&disc_png).expect("valid png").to_rgba8();
        assert_eq!(decoded.dimensions(), (64, 64));
        // Corner pixel outside the circle must be transparent; center pixel must be opaque white.
        assert_eq!(decoded.get_pixel(0, 0)[3], 0);
        let center = decoded.get_pixel(32, 32);
        assert_eq!(center[3], 255);
        assert!(center[0] > 245 && center[1] > 245 && center[2] > 245);

        let ramp_png = brightness_ramp_png_bytes(64);
        assert!(ramp_png.starts_with(b"\x89PNG\r\n\x1a\n"));
        let ramp = image::load_from_memory(&ramp_png).expect("valid png").to_rgba8();
        assert_eq!(ramp.get_pixel(0, 0), &Rgba([0, 0, 0, 255]));
        assert_eq!(ramp.get_pixel(63, 0), &Rgba([0, 0, 0, 0]));
    }
}
