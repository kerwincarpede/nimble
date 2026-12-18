use super::{HighlightSettings, HighlightState, Mark, Placement, Rect, Roundness};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub(crate) const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    pub(crate) fn floats(self) -> (f64, f64, f64) {
        (
            f64::from(self.r) / 255.0,
            f64::from(self.g) / 255.0,
            f64::from(self.b) / 255.0,
        )
    }
}

pub(crate) fn parse_hex(hex: &str) -> Option<Rgb> {
    let raw = hex.trim().strip_prefix('#')?;
    if raw.len() != 6 {
        return None;
    }
    let value = u32::from_str_radix(raw, 16).ok()?;
    Some(Rgb::new(
        ((value >> 16) & 0xff) as u8,
        ((value >> 8) & 0xff) as u8,
        (value & 0xff) as u8,
    ))
}

fn accent(dark: bool) -> Rgb {
    if dark {
        Rgb::new(0x82, 0x97, 0xff)
    } else {
        Rgb::new(0x4b, 0x62, 0xe3)
    }
}

fn signal_amber(dark: bool) -> Rgb {
    if dark {
        Rgb::new(0xf6, 0xb0, 0x32)
    } else {
        Rgb::new(0xf2, 0xa3, 0x0f)
    }
}

fn desk_token(token: &str, dark: bool) -> Option<Rgb> {
    match (token.trim(), dark) {
        ("var(--c1)", false) => Some(Rgb::new(0x3d, 0x68, 0x82)),
        ("var(--c2)", false) => Some(Rgb::new(0x2c, 0x7a, 0x68)),
        ("var(--c3)", false) => Some(Rgb::new(0x5f, 0x73, 0x37)),
        ("var(--c4)", false) => Some(Rgb::new(0xa9, 0x76, 0x1a)),
        ("var(--c5)", false) => Some(Rgb::new(0xa2, 0x45, 0x37)),
        ("var(--c6)", false) => Some(Rgb::new(0x68, 0x58, 0x87)),
        ("var(--c1)", true) => Some(Rgb::new(0x4a, 0x78, 0x94)),
        ("var(--c2)", true) => Some(Rgb::new(0x35, 0x8a, 0x76)),
        ("var(--c3)", true) => Some(Rgb::new(0x6e, 0x84, 0x42)),
        ("var(--c4)", true) => Some(Rgb::new(0xb8, 0x84, 0x24)),
        ("var(--c5)", true) => Some(Rgb::new(0xb4, 0x53, 0x43)),
        ("var(--c6)", true) => Some(Rgb::new(0x7a, 0x69, 0xa0)),
        _ => None,
    }
}

pub(crate) fn resolve_color(
    settings: &HighlightSettings,
    desk_color: Option<&str>,
    signal: Option<&str>,
    dark: bool,
    system_accent: Option<Rgb>,
) -> Rgb {
    if settings.signals && signal == Some("leader") {
        return signal_amber(dark);
    }
    match settings.color.as_str() {
        "accent" => accent(dark),
        "system" => system_accent.unwrap_or_else(|| accent(dark)),
        super::DESK_COLOUR => desk_color
            .and_then(|color| desk_token(color, dark).or_else(|| parse_hex(color)))
            .unwrap_or_else(|| accent(dark)),
        other => parse_hex(other).unwrap_or_else(|| accent(dark)),
    }
}

pub(crate) fn offset(settings: &HighlightSettings) -> f64 {
    let width = f64::from(settings.width);
    match settings.placement {
        Placement::Outside => width,
        Placement::Center => width / 2.0,
        Placement::Inside => 0.0,
    }
}

pub(crate) fn auto_radius() -> f64 {
    if cfg!(target_os = "macos") {
        10.0
    } else if cfg!(target_os = "windows") {
        8.0
    } else {
        6.0
    }
}

pub(crate) fn radius(settings: &HighlightSettings) -> f64 {
    match settings.roundness {
        Roundness::Auto(_) => auto_radius(),
        Roundness::Pixels(px) => f64::from(px),
    }
}

pub(crate) fn framed(rect: Rect, out: f64, within: Option<(f64, f64)>) -> Rect {
    let right = rect.x + rect.width;
    let bottom = rect.y + rect.height;
    let start = |edge: f64| {
        if within.is_some() && edge >= 0.0 {
            (edge - out).max(0.0)
        } else {
            edge - out
        }
    };
    let end = |edge: f64, limit: Option<f64>| match limit {
        Some(limit) if edge <= limit => (edge + out).min(limit),
        _ => edge + out,
    };
    let x = start(rect.x);
    let y = start(rect.y);
    let width = (end(right, within.map(|(w, _)| w)) - x).max(0.0);
    let height = (end(bottom, within.map(|(_, h)| h)) - y).max(0.0);
    Rect {
        x,
        y,
        width,
        height,
    }
}

#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows", test))]
pub(crate) fn lerp_rect(from: Rect, to: Rect, t: f64) -> Rect {
    let t = t.clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - t).powi(3);
    Rect {
        x: from.x + (to.x - from.x) * eased,
        y: from.y + (to.y - from.y) * eased,
        width: from.width + (to.width - from.width) * eased,
        height: from.height + (to.height - from.height) * eased,
    }
}

#[cfg(any(target_os = "windows", test))]
pub(crate) fn glow_margin(settings: &HighlightSettings) -> f64 {
    let w = f64::from(settings.width);
    match settings.mark {
        Mark::Aura => (w * 4.0).ceil(),
        Mark::Frame if settings.blend > 0 => (w * (f64::from(settings.blend) / 100.0) * 4.0).ceil(),
        _ => 0.0,
    }
}

fn rounded_rect_sdf(px: f64, py: f64, cx: f64, cy: f64, half_w: f64, half_h: f64, r: f64) -> f64 {
    let r = r.min(half_w).min(half_h).max(0.0);
    let qx = (px - cx).abs() - (half_w - r);
    let qy = (py - cy).abs() - (half_h - r);
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

fn dash_visible(px: f64, py: f64, rect: Rect, stroke: f64) -> bool {
    let step = (stroke * 5.0).max(8.0);
    let on = (stroke * 3.0).max(5.0);
    let dist_left = (px - rect.x).abs();
    let dist_right = (px - (rect.x + rect.width)).abs();
    let dist_top = (py - rect.y).abs();
    let dist_bottom = (py - (rect.y + rect.height)).abs();
    let pos = if dist_top.min(dist_bottom) <= dist_left.min(dist_right) {
        (px - rect.x).max(0.0)
    } else {
        (py - rect.y).max(0.0)
    };
    (pos % step) < on
}

fn blend_premul(dst: &mut [u8], r: u8, g: u8, b: u8, alpha: f64) {
    let a = alpha.clamp(0.0, 1.0);
    if a <= 0.0 {
        return;
    }
    let inv = 1.0 - a;
    let db = f64::from(dst[0]);
    let dg = f64::from(dst[1]);
    let dr = f64::from(dst[2]);
    let da = f64::from(dst[3]);
    dst[0] = (f64::from(b) * a + db * inv).round().clamp(0.0, 255.0) as u8;
    dst[1] = (f64::from(g) * a + dg * inv).round().clamp(0.0, 255.0) as u8;
    dst[2] = (f64::from(r) * a + dr * inv).round().clamp(0.0, 255.0) as u8;
    dst[3] = (255.0 * a + da * inv).round().clamp(0.0, 255.0) as u8;
}

pub fn rasterize_overlay(
    buffer: &mut [u8],
    width: usize,
    height: usize,
    state: &HighlightState,
    scale: f64,
    dark: bool,
    system_accent: Option<Rgb>,
) {
    buffer.fill(0);
    if !state.visible || !state.settings.enabled || width == 0 || height == 0 {
        return;
    }
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let Some(rect) = state.rect.filter(|_| state.mark) else {
        return;
    };
    let out = offset(&state.settings);
    let frame = framed(
        rect,
        out,
        Some((width as f64 / scale, height as f64 / scale)),
    );
    let fx = frame.x * scale;
    let fy = frame.y * scale;
    let fw = frame.width * scale;
    let fh = frame.height * scale;
    if fw <= 0.0 || fh <= 0.0 {
        return;
    }
    let stroke = f64::from(state.settings.width) * scale;
    let r = if state.solid {
        0.0
    } else {
        (radius(&state.settings) + out) * scale
    };
    let opacity = if state.solid {
        1.0
    } else {
        f64::from(state.settings.opacity) / 100.0
    };
    let rgb = resolve_color(
        &state.settings,
        state.desk_color.as_deref(),
        state.signal,
        dark,
        system_accent,
    );
    let paused = state.settings.signals && state.signal == Some("paused");
    let aura = state.settings.mark == Mark::Aura && !state.solid;
    let glow = if state.solid {
        0.0
    } else if aura {
        stroke * 3.0
    } else {
        stroke * (f64::from(state.settings.blend) / 100.0) * 4.0
    };
    let inner_glow = if aura { stroke * 2.0 } else { 0.0 };
    let border_w = if aura { scale.max(1.0) } else { stroke };
    let cx = fx + fw / 2.0;
    let cy = fy + fh / 2.0;
    let hw = fw / 2.0;
    let hh = fh / 2.0;
    let outer_pad = glow + 1.5;
    let inner_pad = border_w.max(inner_glow) + 1.5;
    let min_x = (fx - outer_pad).floor().max(0.0) as usize;
    let max_x = ((fx + fw + outer_pad).ceil() as usize).min(width);
    let min_y = (fy - outer_pad).floor().max(0.0) as usize;
    let max_y = ((fy + fh + outer_pad).ceil() as usize).min(height);
    let hole_min_x = ((fx + inner_pad + r).ceil() as usize).min(max_x);
    let hole_max_x = ((fx + fw - inner_pad - r).floor().max(0.0) as usize).max(min_x);
    let hole_min_y = ((fy + inner_pad + r).ceil() as usize).min(max_y);
    let hole_max_y = ((fy + fh - inner_pad - r).floor().max(0.0) as usize).max(min_y);
    let has_hole = hole_min_x < hole_max_x && hole_min_y < hole_max_y;
    let frame_px = Rect {
        x: fx,
        y: fy,
        width: fw,
        height: fh,
    };

    let mut shade = |x: usize, y: usize| {
        let px = x as f64 + 0.5;
        let py = y as f64 + 0.5;
        let d = rounded_rect_sdf(px, py, cx, cy, hw, hh, r);
        let mut a = 0.0_f64;
        if d <= 0.5 && d >= -(border_w + 0.5) {
            let outer_cov = (0.5 - d).clamp(0.0, 1.0);
            let inner_cov = (d + border_w + 0.5).clamp(0.0, 1.0);
            let cov = outer_cov.min(inner_cov);
            if cov > 0.0 && (!paused || dash_visible(px, py, frame_px, stroke)) {
                a = a.max(cov);
            }
        }
        if glow > 0.0 && d > 0.0 && d < glow {
            let falloff = 1.0 - d / glow;
            let strength = if aura { 0.65 } else { 0.45 };
            a = a.max(falloff * falloff * strength);
        }
        if inner_glow > 0.0 && d < -border_w && d > -(border_w + inner_glow) {
            let falloff = 1.0 - (-d - border_w) / inner_glow;
            a = a.max(falloff * falloff * 0.45);
        }
        let final_a = a * opacity;
        if final_a > 0.0 {
            let idx = (y * width + x) * 4;
            blend_premul(&mut buffer[idx..idx + 4], rgb.r, rgb.g, rgb.b, final_a);
        }
    };

    for y in min_y..max_y {
        if has_hole && y >= hole_min_y && y < hole_max_y {
            for x in min_x..hole_min_x {
                shade(x, y);
            }
            for x in hole_max_x..max_x {
                shade(x, y);
            }
        } else {
            for x in min_x..max_x {
                shade(x, y);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(settings: HighlightSettings, rect: Option<Rect>) -> HighlightState {
        HighlightState {
            visible: true,
            rect,
            settings,
            desk_color: None,
            signal: None,
            solid: false,
            moving: false,
            mark: true,
            fill: None,
            label: String::new(),
            serial: 1,
        }
    }

    #[test]
    fn resolves_colours_for_accent_desk_hex_and_leader_signal() {
        let base = HighlightSettings {
            enabled: true,
            ..HighlightSettings::default()
        };
        assert_eq!(
            resolve_color(&base, None, None, false, None),
            Rgb::new(0x4b, 0x62, 0xe3)
        );
        assert_eq!(
            resolve_color(&base, None, None, true, None),
            Rgb::new(0x82, 0x97, 0xff)
        );
        assert_eq!(
            resolve_color(&base, None, Some("leader"), false, None),
            Rgb::new(0xf2, 0xa3, 0x0f)
        );
        let system = HighlightSettings {
            color: "system".into(),
            ..base.clone()
        };
        assert_eq!(
            resolve_color(&system, None, None, false, Some(Rgb::new(0x10, 0x80, 0xf0))),
            Rgb::new(0x10, 0x80, 0xf0)
        );
        assert_eq!(
            resolve_color(&system, None, None, false, None),
            Rgb::new(0x4b, 0x62, 0xe3)
        );
        let desk = HighlightSettings {
            color: "desk".into(),
            ..base.clone()
        };
        assert_eq!(
            resolve_color(&desk, Some("var(--c2)"), None, false, None),
            Rgb::new(0x2c, 0x7a, 0x68)
        );
        assert_eq!(
            resolve_color(&desk, Some("#112233"), None, false, None),
            Rgb::new(0x11, 0x22, 0x33)
        );
        assert_eq!(
            resolve_color(&desk, None, None, true, None),
            Rgb::new(0x82, 0x97, 0xff)
        );
        let hex = HighlightSettings {
            color: "#ff0000".into(),
            ..base
        };
        assert_eq!(
            resolve_color(&hex, None, None, false, None),
            Rgb::new(0xff, 0x00, 0x00)
        );
    }

    #[test]
    fn framed_keeps_edge_touching_windows_inside_the_display() {
        let full = Rect {
            x: 0.0,
            y: 0.0,
            width: 800.0,
            height: 600.0,
        };
        assert_eq!(framed(full, 4.0, Some((800.0, 600.0))), full);
        let inside = Rect {
            x: 100.0,
            y: 50.0,
            width: 400.0,
            height: 300.0,
        };
        assert_eq!(
            framed(inside, 4.0, Some((800.0, 600.0))),
            Rect {
                x: 96.0,
                y: 46.0,
                width: 408.0,
                height: 308.0,
            }
        );
    }

    #[test]
    fn rasterizer_draws_the_border_and_leaves_the_window_interior_clear() {
        let settings = HighlightSettings {
            enabled: true,
            color: "#ff0000".into(),
            width: 6,
            roundness: Roundness::Pixels(0),
            placement: Placement::Outside,
            ..HighlightSettings::default()
        };
        let rect = Rect {
            x: 20.0,
            y: 20.0,
            width: 100.0,
            height: 80.0,
        };
        let (w, h) = (160, 140);
        let mut buf = vec![0u8; w * h * 4];
        rasterize_overlay(
            &mut buf,
            w,
            h,
            &state(settings, Some(rect)),
            1.0,
            false,
            None,
        );
        let pixel = |x: usize, y: usize| -> [u8; 4] {
            let i = (y * w + x) * 4;
            [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
        };
        let border = pixel(17, 60);
        assert_eq!(border, [0, 0, 255, 255]);
        let centre = pixel(70, 60);
        assert_eq!(centre, [0, 0, 0, 0]);
        let outside = pixel(2, 2);
        assert_eq!(outside, [0, 0, 0, 0]);
    }

    #[test]
    fn glow_margin_grows_for_aura_and_blended_frames() {
        let base = HighlightSettings {
            enabled: true,
            width: 4,
            ..HighlightSettings::default()
        };
        assert_eq!(glow_margin(&base), 0.0);
        assert_eq!(
            glow_margin(&HighlightSettings {
                blend: 50,
                ..base.clone()
            }),
            8.0
        );
        assert_eq!(
            glow_margin(&HighlightSettings {
                mark: Mark::Aura,
                ..base
            }),
            16.0
        );
    }

    #[test]
    fn lerp_rect_moves_smoothly_from_start_to_target() {
        let a = Rect {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        };
        let b = Rect {
            x: 200.0,
            y: 100.0,
            width: 300.0,
            height: 200.0,
        };
        assert_eq!(lerp_rect(a, b, 0.0), a);
        assert_eq!(lerp_rect(a, b, 1.0), b);
        let mid = lerp_rect(a, b, 0.5);
        assert!(mid.x > 100.0 && mid.x < 200.0);
    }
}
