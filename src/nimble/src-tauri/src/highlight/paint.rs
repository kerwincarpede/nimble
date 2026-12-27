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

#[cfg(target_os = "windows")]
pub(crate) fn auto_radius() -> f64 {
    static RADIUS: std::sync::LazyLock<f64> =
        std::sync::LazyLock::new(|| super::windows::corner_radius(super::windows::build()));
    *RADIUS
}

#[cfg(target_os = "macos")]
pub(crate) fn auto_radius() -> f64 {
    10.0
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(crate) fn auto_radius() -> f64 {
    6.0
}

pub(crate) fn radius(settings: &HighlightSettings) -> f64 {
    match settings.roundness {
        Roundness::Auto(_) => auto_radius(),
        Roundness::Pixels(px) => f64::from(px),
    }
}

#[cfg(any(target_os = "macos", test))]
pub(crate) fn mark_radius(state: &HighlightState) -> f64 {
    match (state.settings.roundness, state.corner_radius) {
        (Roundness::Auto(_), Some(radius)) => radius,
        _ => radius(&state.settings),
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

#[cfg(any(target_os = "windows", target_os = "linux", test))]
pub(crate) fn glow_margin(settings: &HighlightSettings) -> f64 {
    let w = f64::from(settings.width);
    match settings.mark {
        Mark::Aura => (w * 4.0).ceil(),
        Mark::Frame if settings.blend > 0 => (w * (f64::from(settings.blend) / 100.0) * 4.0).ceil(),
        _ => 0.0,
    }
}

#[cfg(any(target_os = "windows", test))]
fn whole_pixels(length: f64) -> usize {
    let grain = 1024.0;
    ((length * grain).round() / grain).ceil().max(1.0) as usize
}

#[cfg(any(target_os = "windows", test))]
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Patch {
    pub x: i32,
    pub y: i32,
    pub width: usize,
    pub height: usize,
    pub scale: f64,
    pub local: Rect,
}

#[cfg(any(target_os = "windows", test))]
pub(crate) fn patch(
    rect: Rect,
    area: Rect,
    css: f64,
    settings: &HighlightSettings,
) -> Option<Patch> {
    let scale = if css.is_finite() && css > 0.0 {
        1.0 / css
    } else {
        1.0
    };
    let pad = offset(settings) + glow_margin(settings) + 2.0;
    let box_x = (rect.x - pad).max(0.0);
    let box_y = (rect.y - pad).max(0.0);
    let box_r = (rect.x + rect.width + pad).min(area.width * css);
    let box_b = (rect.y + rect.height + pad).min(area.height * css);
    if box_r <= box_x || box_b <= box_y {
        return None;
    }
    Some(Patch {
        x: (area.x + box_x * scale).floor() as i32,
        y: (area.y + box_y * scale).floor() as i32,
        width: whole_pixels((box_r - box_x) * scale),
        height: whole_pixels((box_b - box_y) * scale),
        scale,
        local: Rect {
            x: rect.x - box_x,
            y: rect.y - box_y,
            width: rect.width,
            height: rect.height,
        },
    })
}

#[cfg(any(target_os = "linux", test))]
pub(crate) fn same_look(before: &HighlightState, after: &HighlightState) -> bool {
    fn look(
        state: &HighlightState,
    ) -> (
        &HighlightSettings,
        Option<&str>,
        Option<&'static str>,
        bool,
        bool,
    ) {
        let HighlightState {
            visible: _,
            rect: _,
            settings,
            desk_color,
            signal,
            solid,
            moving: _,
            mark,
            fill: _,
            label: _,
            serial: _,
            corner_radius: _,
        } = state;
        (settings, desk_color.as_deref(), *signal, *solid, *mark)
    }
    look(before) == look(after)
}

#[cfg(any(target_os = "linux", test))]
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Drawn {
    pub rect: Option<Rect>,
    pub dark: bool,
    pub scale: i32,
    pub width: i32,
    pub height: i32,
}

#[cfg(any(target_os = "linux", test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[cfg(any(target_os = "linux", test))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Damage {
    Everything,
    Areas(Vec<Area>),
}

#[cfg(any(target_os = "linux", test))]
fn mark_areas(rect: Rect, settings: &HighlightSettings) -> Option<Vec<Area>> {
    let out = offset(settings);
    let reach = out + f64::from(settings.width) + glow_margin(settings) + 4.0;
    let depth = reach + out + radius(settings);
    let left = (rect.x - reach).floor();
    let top = (rect.y - reach).floor();
    let right = (rect.x + rect.width + reach).ceil();
    let bottom = (rect.y + rect.height + reach).ceil();
    if ![left, top, right, bottom]
        .iter()
        .all(|edge| edge.abs() < 1e9)
    {
        return None;
    }
    if right <= left || bottom <= top {
        return Some(Vec::new());
    }
    let hole_left = (rect.x + depth).ceil().min(right);
    let hole_top = (rect.y + depth).ceil().min(bottom);
    let hole_right = (rect.x + rect.width - depth).floor().max(left);
    let hole_bottom = (rect.y + rect.height - depth).floor().max(top);
    let area = |left: f64, top: f64, right: f64, bottom: f64| Area {
        x: left as i32,
        y: top as i32,
        width: (right - left) as i32,
        height: (bottom - top) as i32,
    };
    if hole_left >= hole_right || hole_top >= hole_bottom {
        return Some(vec![area(left, top, right, bottom)]);
    }
    Some(vec![
        area(left, top, right, hole_top),
        area(left, hole_bottom, right, bottom),
        area(left, hole_top, hole_left, hole_bottom),
        area(hole_right, hole_top, right, hole_bottom),
    ])
}

#[cfg(any(target_os = "linux", test))]
pub(crate) fn damage(before: Option<Drawn>, after: Drawn, settings: &HighlightSettings) -> Damage {
    let Some(before) = before else {
        return Damage::Everything;
    };
    if (Drawn {
        rect: None,
        ..before
    }) != (Drawn {
        rect: None,
        ..after
    }) {
        return Damage::Everything;
    }
    if before.rect == after.rect {
        return Damage::Areas(Vec::new());
    }
    let mut areas = Vec::new();
    for rect in [before.rect, after.rect].into_iter().flatten() {
        let Some(mark) = mark_areas(rect, settings) else {
            return Damage::Everything;
        };
        areas.extend(mark);
    }
    Damage::Areas(areas)
}

fn edge_sdf(qx: f64, qy: f64, r: f64) -> f64 {
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

fn corner_radius(half_w: f64, half_h: f64, r: f64) -> f64 {
    r.min(half_w).min(half_h).max(0.0)
}

fn rounded_rect_sdf(px: f64, py: f64, cx: f64, cy: f64, half_w: f64, half_h: f64, r: f64) -> f64 {
    let r = corner_radius(half_w, half_h, r);
    edge_sdf(
        (px - cx).abs() - (half_w - r),
        (py - cy).abs() - (half_h - r),
        r,
    )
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

fn premultiplied(rgb: Rgb, alpha: f64) -> [u8; 4] {
    if alpha.is_nan() || alpha <= 0.0 {
        return [0; 4];
    }
    let a = alpha.min(1.0);
    let channel = |value: f64| (value * a).round().clamp(0.0, 255.0) as u8;
    [
        channel(f64::from(rgb.b)),
        channel(f64::from(rgb.g)),
        channel(f64::from(rgb.r)),
        channel(255.0),
    ]
}

fn fill_pixels(pixels: &mut [u8], ink: [u8; 4]) {
    pixels.as_chunks_mut::<4>().0.fill(ink);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Hole {
    left: usize,
    right: usize,
    top: usize,
    bottom: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Band {
    min_x: usize,
    max_x: usize,
    min_y: usize,
    max_y: usize,
    hole: Option<Hole>,
}

impl Band {
    fn around(frame: Rect, outer_pad: f64, inner_pad: f64, width: usize, height: usize) -> Self {
        let (fx, fy, fw, fh) = (frame.x, frame.y, frame.width, frame.height);
        let max_x = ((fx + fw + outer_pad).ceil() as usize).min(width);
        let max_y = ((fy + fh + outer_pad).ceil() as usize).min(height);
        let min_x = (fx - outer_pad).floor().max(0.0) as usize;
        let min_y = (fy - outer_pad).floor().max(0.0) as usize;
        let left = ((fx + inner_pad).ceil() as usize).min(max_x);
        let right = ((fx + fw - inner_pad).floor().max(0.0) as usize).max(min_x);
        let top = ((fy + inner_pad).ceil() as usize).min(max_y);
        let bottom = ((fy + fh - inner_pad).floor().max(0.0) as usize).max(min_y);
        let hole = (left < right && top < bottom).then(|| Hole {
            left,
            right: right.min(max_x),
            top,
            bottom,
        });
        Self {
            min_x: min_x.min(max_x),
            max_x,
            min_y: min_y.min(max_y),
            max_y,
            hole,
        }
    }

    fn spans(&self, y: usize) -> [(usize, usize); 2] {
        match self.hole {
            Some(hole) if y >= hole.top && y < hole.bottom => {
                [(self.min_x, hole.left), (hole.right, self.max_x)]
            }
            _ => [(self.min_x, self.max_x), (self.max_x, self.max_x)],
        }
    }

    fn erase(&self, buffer: &mut [u8], width: usize) {
        for y in self.min_y..self.max_y {
            let row = &mut buffer[y * width * 4..][..width * 4];
            for (start, end) in self.spans(y) {
                row[start * 4..end * 4].fill(0);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Trail {
    size: Option<(usize, usize)>,
    band: Option<Band>,
}

impl Trail {
    #[cfg(any(target_os = "windows", test))]
    pub(crate) fn zeroed(width: usize, height: usize) -> Self {
        Self {
            size: Some((width, height)),
            band: None,
        }
    }

    fn erase(&mut self, buffer: &mut [u8], width: usize, height: usize) {
        if self.size == Some((width, height)) {
            if let Some(band) = self.band.take() {
                band.erase(buffer, width);
            }
        } else {
            buffer.fill(0);
            *self = Self {
                size: Some((width, height)),
                band: None,
            };
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Ring {
    frame: Rect,
    r: f64,
    stroke: f64,
    border_w: f64,
    glow: f64,
    inner_glow: f64,
    aura: bool,
    opacity: f64,
    paused: bool,
    rgb: Rgb,
}

impl Ring {
    pub(crate) fn resolve(
        width: usize,
        height: usize,
        state: &HighlightState,
        scale: f64,
        dark: bool,
        system_accent: Option<Rgb>,
    ) -> Option<Self> {
        if !state.visible || !state.settings.enabled || width == 0 || height == 0 {
            return None;
        }
        let scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        let rect = state.rect.filter(|_| state.mark)?;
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
            return None;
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
        Some(Self {
            frame: Rect {
                x: fx,
                y: fy,
                width: fw,
                height: fh,
            },
            r,
            stroke,
            border_w,
            glow,
            inner_glow,
            aura,
            opacity,
            paused,
            rgb,
        })
    }

    #[cfg(any(target_os = "windows", test))]
    pub(crate) fn frame(&self) -> Rect {
        self.frame
    }

    #[cfg(any(target_os = "windows", test))]
    pub(crate) fn around(self, frame: Rect) -> Self {
        Self { frame, ..self }
    }

    pub(crate) fn reach(&self) -> (f64, f64) {
        (
            self.glow + 1.5,
            self.border_w.max(self.inner_glow) + 1.5 + self.r,
        )
    }

    fn band(&self, width: usize, height: usize) -> Band {
        let (outside, inside) = self.reach();
        Band::around(self.frame, outside, inside, width, height)
    }

    fn centre(&self) -> (f64, f64, f64, f64) {
        let half_w = self.frame.width / 2.0;
        let half_h = self.frame.height / 2.0;
        (self.frame.x + half_w, self.frame.y + half_h, half_w, half_h)
    }

    fn alpha(&self, d: f64, inked: impl FnOnce() -> bool) -> f64 {
        let border_w = self.border_w;
        let mut a = 0.0_f64;
        if d <= 0.5 && d >= -(border_w + 0.5) {
            let outer_cov = (0.5 - d).clamp(0.0, 1.0);
            let inner_cov = (d + border_w + 0.5).clamp(0.0, 1.0);
            let cov = outer_cov.min(inner_cov);
            if cov > 0.0 && inked() {
                a = a.max(cov);
            }
        }
        if self.glow > 0.0 && d > 0.0 && d < self.glow {
            let falloff = 1.0 - d / self.glow;
            let strength = if self.aura { 0.65 } else { 0.45 };
            a = a.max(falloff * falloff * strength);
        }
        if self.inner_glow > 0.0 && d < -border_w && d > -(border_w + self.inner_glow) {
            let falloff = 1.0 - (-d - border_w) / self.inner_glow;
            a = a.max(falloff * falloff * 0.45);
        }
        a * self.opacity
    }

    fn solid_ink(&self, d: f64) -> [u8; 4] {
        premultiplied(self.rgb, self.alpha(d, || true))
    }

    fn ink_at(&self, x: usize, y: usize) -> [u8; 4] {
        let (cx, cy, half_w, half_h) = self.centre();
        let px = x as f64 + 0.5;
        let py = y as f64 + 0.5;
        let d = rounded_rect_sdf(px, py, cx, cy, half_w, half_h, self.r);
        let alpha = self.alpha(d, || {
            !self.paused || dash_visible(px, py, self.frame, self.stroke)
        });
        premultiplied(self.rgb, alpha)
    }

    pub(crate) fn spans_are_exact(&self) -> bool {
        let (cx, cy, half_w, half_h) = self.centre();
        !self.paused
            && [cx, cy, half_w, half_h, self.r]
                .iter()
                .all(|value| value.is_finite())
    }

    fn shade_each_pixel(&self, buffer: &mut [u8], width: usize, band: &Band) {
        for y in band.min_y..band.max_y {
            let row = &mut buffer[y * width * 4..][..width * 4];
            for (start, end) in band.spans(y) {
                for x in start..end {
                    row[x * 4..][..4].copy_from_slice(&self.ink_at(x, y));
                }
            }
        }
    }

    fn fill_spans(&self, buffer: &mut [u8], width: usize, band: &Band) {
        let (cx, cy, half_w, half_h) = self.centre();
        let r = corner_radius(half_w, half_h, self.r);
        let inner_w = half_w - r;
        let inner_h = half_h - r;
        let min_x = band.min_x;
        let max_x = band.max_x;
        let qx_at = |x: usize| (x as f64 + 0.5 - cx).abs() - inner_w;
        let col_d = |x: usize| qx_at(x) - r;

        let mut middle = (cx - 0.5).ceil().clamp(min_x as f64, max_x as f64) as usize;
        while middle > min_x && (middle - 1) as f64 + 0.5 >= cx {
            middle -= 1;
        }
        while middle < max_x && middle as f64 + 0.5 < cx {
            middle += 1;
        }

        let mut corner_left = (cx - inner_w - 0.5)
            .floor()
            .clamp(min_x as f64, middle as f64) as usize;
        while corner_left > min_x && qx_at(corner_left - 1) <= 0.0 {
            corner_left -= 1;
        }
        while corner_left < middle && qx_at(corner_left) > 0.0 {
            corner_left += 1;
        }

        let mut corner_right = (cx + inner_w - 0.5)
            .floor()
            .clamp(middle as f64, max_x as f64) as usize;
        while corner_right > middle && qx_at(corner_right - 1) > 0.0 {
            corner_right -= 1;
        }
        while corner_right < max_x && qx_at(corner_right) <= 0.0 {
            corner_right += 1;
        }

        let left_strip_end = band.hole.map_or(middle, |hole| hole.left.min(middle));
        let right_strip_start = band.hole.map_or(middle, |hole| hole.right.max(middle));

        const STACK_PIXELS: usize = 512;
        let mut left_stack = [0u8; STACK_PIXELS * 4];
        let mut right_stack = [0u8; STACK_PIXELS * 4];
        let mut left_heap = Vec::new();
        let mut right_heap = Vec::new();

        let left_len = left_strip_end.saturating_sub(min_x);
        let left_ink: &mut [u8] = if left_len <= STACK_PIXELS {
            &mut left_stack[..left_len * 4]
        } else {
            left_heap.resize(left_len * 4, 0);
            &mut left_heap
        };
        for (index, x) in (min_x..left_strip_end).enumerate() {
            left_ink[index * 4..][..4].copy_from_slice(&self.solid_ink(col_d(x)));
        }

        let right_len = max_x.saturating_sub(right_strip_start);
        let right_ink: &mut [u8] = if right_len <= STACK_PIXELS {
            &mut right_stack[..right_len * 4]
        } else {
            right_heap.resize(right_len * 4, 0);
            &mut right_heap
        };
        for (index, x) in (right_strip_start..max_x).enumerate() {
            right_ink[index * 4..][..4].copy_from_slice(&self.solid_ink(col_d(x)));
        }

        for y in band.min_y..band.max_y {
            let qy = (y as f64 + 0.5 - cy).abs() - inner_h;
            let row_d = qy - r;
            let row = &mut buffer[y * width * 4..][..width * 4];
            for (start, end) in band.spans(y) {
                if start >= end {
                    continue;
                }
                let (left, right) = if qy > 0.0 {
                    let left = corner_left.clamp(start, end);
                    let right = corner_right.clamp(start, end);
                    let oy2 = qy * qy;
                    for x in (start..left).chain(right..end) {
                        let ox = qx_at(x).max(0.0);
                        let d = (ox * ox + oy2).sqrt() - r;
                        row[x * 4..][..4].copy_from_slice(&self.solid_ink(d));
                    }
                    (left, right)
                } else {
                    let split = middle.clamp(start, end);
                    let mut left = (cx - inner_w - r - row_d - 0.5)
                        .floor()
                        .clamp(start as f64, split as f64)
                        as usize;
                    while left > start && col_d(left - 1) <= row_d {
                        left -= 1;
                    }
                    while left < split && col_d(left) > row_d {
                        left += 1;
                    }
                    let mut right = (cx + inner_w + r + row_d - 0.5)
                        .floor()
                        .clamp(split as f64, end as f64)
                        as usize;
                    while right > split && col_d(right - 1) > row_d {
                        right -= 1;
                    }
                    while right < end && col_d(right) <= row_d {
                        right += 1;
                    }
                    if start < left {
                        let cached_end = left.min(left_strip_end);
                        if start < cached_end {
                            row[start * 4..cached_end * 4].copy_from_slice(
                                &left_ink[(start - min_x) * 4..(cached_end - min_x) * 4],
                            );
                        }
                        for x in cached_end.max(start)..left {
                            row[x * 4..][..4].copy_from_slice(&self.solid_ink(col_d(x)));
                        }
                    }
                    if right < end {
                        let cached_start = right.max(right_strip_start);
                        for x in right..cached_start.min(end) {
                            row[x * 4..][..4].copy_from_slice(&self.solid_ink(col_d(x)));
                        }
                        if cached_start < end {
                            row[cached_start * 4..end * 4].copy_from_slice(
                                &right_ink[(cached_start - right_strip_start) * 4
                                    ..(end - right_strip_start) * 4],
                            );
                        }
                    }
                    (left, right)
                };
                if left < right {
                    fill_pixels(&mut row[left * 4..right * 4], self.solid_ink(row_d));
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Content {
    width: usize,
    height: usize,
    ring: Option<Ring>,
}

impl Content {
    pub(crate) fn of(
        width: usize,
        height: usize,
        state: &HighlightState,
        scale: f64,
        dark: bool,
        system_accent: Option<Rgb>,
    ) -> Self {
        Self {
            width,
            height,
            ring: Ring::resolve(width, height, state, scale, dark, system_accent),
        }
    }

    #[cfg(any(target_os = "windows", test))]
    pub(crate) fn around(width: usize, height: usize, ring: Ring) -> Self {
        Self {
            width,
            height,
            ring: Some(ring),
        }
    }

    #[cfg(any(target_os = "windows", test))]
    pub(crate) fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    pub(crate) fn paint(&self, buffer: &mut [u8], trail: &mut Trail) {
        trail.erase(buffer, self.width, self.height);
        let Some(ring) = &self.ring else {
            return;
        };
        let band = ring.band(self.width, self.height);
        trail.band = Some(band);
        if ring.spans_are_exact() {
            ring.fill_spans(buffer, self.width, &band);
        } else {
            ring.shade_each_pixel(buffer, self.width, &band);
        }
    }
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
    Content::of(width, height, state, scale, dark, system_accent)
        .paint(buffer, &mut Trail::default());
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
            corner_radius: None,
        }
    }

    fn reference_sdf(px: f64, py: f64, cx: f64, cy: f64, half_w: f64, half_h: f64, r: f64) -> f64 {
        let r = r.min(half_w).min(half_h).max(0.0);
        let qx = (px - cx).abs() - (half_w - r);
        let qy = (py - cy).abs() - (half_h - r);
        let ox = qx.max(0.0);
        let oy = qy.max(0.0);
        (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
    }

    fn reference_blend(dst: &mut [u8], r: u8, g: u8, b: u8, alpha: f64) {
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

    fn reference_overlay(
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
            let d = reference_sdf(px, py, cx, cy, hw, hh, r);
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
                reference_blend(&mut buffer[idx..idx + 4], rgb.r, rgb.g, rgb.b, final_a);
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

        let mut zeroed_buf = vec![0u8; w * h * 4];
        let mut trail = Trail::zeroed(w, h);
        let content = Content::of(
            w,
            h,
            &state(
                HighlightSettings {
                    enabled: true,
                    color: "#ff0000".into(),
                    width: 6,
                    roundness: Roundness::Pixels(0),
                    placement: Placement::Outside,
                    ..HighlightSettings::default()
                },
                Some(rect),
            ),
            1.0,
            false,
            None,
        );
        content.paint(&mut zeroed_buf, &mut trail);
        assert_eq!(zeroed_buf, buf);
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

    fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    fn reference(
        width: usize,
        height: usize,
        state: &HighlightState,
        scale: f64,
        dark: bool,
    ) -> Vec<u8> {
        let mut buffer = vec![0x5a; width * height * 4];
        reference_overlay(&mut buffer, width, height, state, scale, dark, None);
        buffer
    }

    fn first_difference(got: &[u8], want: &[u8], width: usize) -> Option<String> {
        got.as_chunks::<4>()
            .0
            .iter()
            .zip(want.as_chunks::<4>().0)
            .enumerate()
            .find(|(_, (got, want))| got != want)
            .map(|(index, (got, want))| {
                format!(
                    "pixel {},{} is {got:?}, not {want:?}",
                    index % width,
                    index / width
                )
            })
    }

    fn styles() -> Vec<HighlightState> {
        let mut styles = Vec::new();
        for width in [1, 3, 8] {
            for roundness in [
                Roundness::Pixels(0),
                Roundness::Pixels(7),
                Roundness::Pixels(60),
                Roundness::default(),
            ] {
                for placement in [Placement::Outside, Placement::Center, Placement::Inside] {
                    for (mark, blend) in [
                        (Mark::Frame, 0),
                        (Mark::Frame, 50),
                        (Mark::Frame, 100),
                        (Mark::Aura, 0),
                    ] {
                        let settings = HighlightSettings {
                            enabled: true,
                            color: "#c81e5a".into(),
                            width,
                            roundness,
                            placement,
                            mark,
                            blend,
                            signals: true,
                            ..HighlightSettings::default()
                        };
                        let plain = state(settings.clone(), None);
                        styles.push(plain.clone());
                        match styles.len() % 4 {
                            0 => styles.push(HighlightState {
                                solid: true,
                                ..plain
                            }),
                            1 => styles.push(HighlightState {
                                signal: Some("paused"),
                                ..plain
                            }),
                            2 => styles.push(HighlightState {
                                signal: Some("leader"),
                                ..plain
                            }),
                            _ => styles.push(HighlightState {
                                settings: HighlightSettings {
                                    opacity: 55,
                                    ..settings
                                },
                                ..plain
                            }),
                        }
                    }
                }
            }
        }
        styles
    }

    #[test]
    fn spans_match_the_reference_shader_pixel_for_pixel() {
        let sizes = [(97, 71), (64, 48), (33, 95), (121, 9), (1, 1), (50, 50)];
        let rects = [
            rect(12.0, 10.0, 60.0, 40.0),
            rect(20.5, 13.25, 41.3, 37.9),
            rect(0.0, 0.0, 97.0, 71.0),
            rect(-8.0, -6.0, 50.0, 50.0),
            rect(30.0, 30.0, 3.0, 2.0),
            rect(40.0, 20.0, 0.0, 0.0),
            rect(70.0, 50.0, 80.0, 60.0),
            rect(9.0, 9.0, 31.0, 17.0),
        ];
        let scales = [1.0, 1.25, 1.5, 2.0];
        let mut case = 0;
        let mut trail = Trail::default();
        let mut buffer = Vec::new();
        for style in styles() {
            for mark in rects {
                let (width, height) = sizes[case % sizes.len()];
                let scale = scales[case % scales.len()];
                let dark = case % 2 == 0;
                case += 1;
                let state = HighlightState {
                    rect: Some(mark),
                    ..style.clone()
                };
                buffer.resize(width * height * 4, 0x33);
                Content::of(width, height, &state, scale, dark, None)
                    .paint(&mut buffer, &mut trail);
                let want = reference(width, height, &state, scale, dark);
                assert_eq!(
                    first_difference(&buffer, &want, width),
                    None,
                    "{width}x{height} at scale {scale}: {state:?}"
                );
            }
        }
    }

    #[test]
    fn every_style_matches_the_reference_shader_at_every_scale() {
        let (width, height) = (83, 67);
        let marks = [rect(14.0, 12.0, 47.0, 35.0), rect(3.5, 2.5, 76.25, 61.75)];
        for (index, style) in styles().into_iter().enumerate() {
            let state = HighlightState {
                rect: Some(marks[index % marks.len()]),
                ..style
            };
            for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
                let mut buffer = vec![0x77; width * height * 4];
                rasterize_overlay(&mut buffer, width, height, &state, scale, false, None);
                let want = reference(width, height, &state, scale, false);
                assert_eq!(
                    first_difference(&buffer, &want, width),
                    None,
                    "scale {scale}: {state:?}"
                );
            }
        }
    }

    #[test]
    fn a_second_draw_into_the_same_buffer_leaves_no_stale_pixels() {
        let (width, height) = (140, 110);
        let settings = HighlightSettings {
            enabled: true,
            width: 4,
            blend: 60,
            ..HighlightSettings::default()
        };
        let aura = HighlightSettings {
            mark: Mark::Aura,
            ..settings.clone()
        };
        let hidden = HighlightState {
            visible: false,
            ..state(settings.clone(), Some(rect(30.0, 30.0, 40.0, 40.0)))
        };
        let draws = [
            state(settings.clone(), Some(rect(20.0, 20.0, 90.0, 60.0))),
            state(settings.clone(), Some(rect(41.0, 33.0, 50.0, 30.0))),
            state(aura, Some(rect(41.0, 33.0, 50.0, 30.0))),
            state(settings.clone(), Some(rect(-30.0, 70.0, 200.0, 80.0))),
            state(settings.clone(), None),
            state(settings.clone(), Some(rect(5.0, 5.0, 12.0, 9.0))),
            hidden,
            state(settings, Some(rect(60.0, 10.0, 70.0, 95.0))),
        ];
        let mut trail = Trail::default();
        let mut buffer = vec![0xee; width * height * 4];
        for (index, draw) in draws.iter().enumerate() {
            let scale = if index % 2 == 0 { 1.0 } else { 1.5 };
            Content::of(width, height, draw, scale, true, None).paint(&mut buffer, &mut trail);
            assert_eq!(
                first_difference(&buffer, &reference(width, height, draw, scale, true), width),
                None,
                "draw {index}"
            );
        }
    }

    #[test]
    fn a_buffer_of_unknown_content_is_cleared_before_the_ring_is_drawn() {
        let settings = HighlightSettings {
            enabled: true,
            width: 3,
            ..HighlightSettings::default()
        };
        let draw = state(settings, Some(rect(10.0, 8.0, 40.0, 30.0)));
        let (width, height) = (64, 48);
        let want = reference(width, height, &draw, 1.0, false);
        let mut dirty = vec![0xff; width * height * 4];
        rasterize_overlay(&mut dirty, width, height, &draw, 1.0, false, None);
        assert_eq!(first_difference(&dirty, &want, width), None);

        let mut trail = Trail::default();
        let mut other = vec![0xff; 80 * 20 * 4];
        Content::of(80, 20, &draw, 1.0, false, None).paint(&mut other, &mut trail);
        assert_eq!(
            first_difference(&other, &reference(80, 20, &draw, 1.0, false), 80),
            None
        );
        let mut resized = vec![0xff; width * height * 4];
        Content::of(width, height, &draw, 1.0, false, None).paint(&mut resized, &mut trail);
        assert_eq!(first_difference(&resized, &want, width), None);
    }

    #[test]
    fn a_second_draw_clears_only_the_band_the_first_one_wrote() {
        let settings = HighlightSettings {
            enabled: true,
            width: 2,
            roundness: Roundness::Pixels(0),
            ..HighlightSettings::default()
        };
        let (width, height) = (200, 160);
        let mut trail = Trail::default();
        let mut buffer = vec![0; width * height * 4];
        let first = state(settings.clone(), Some(rect(20.0, 20.0, 160.0, 120.0)));
        Content::of(width, height, &first, 1.0, false, None).paint(&mut buffer, &mut trail);
        let inside = (80 * width + 100) * 4;
        buffer[inside] = 9;
        let second = state(settings, Some(rect(24.0, 24.0, 150.0, 110.0)));
        Content::of(width, height, &second, 1.0, false, None).paint(&mut buffer, &mut trail);
        assert_eq!(buffer[inside], 9);
        buffer[inside] = 0;
        assert_eq!(
            first_difference(
                &buffer,
                &reference(width, height, &second, 1.0, false),
                width
            ),
            None
        );
    }

    fn on_screen(
        window: Rect,
        area: Rect,
        css: f64,
        look: &HighlightState,
        dark: bool,
    ) -> (Patch, Content) {
        let mark = rect(
            (window.x - area.x) * css,
            (window.y - area.y) * css,
            window.width * css,
            window.height * css,
        );
        let patch = patch(mark, area, css, &look.settings).expect("the mark is on the display");
        let local = HighlightState {
            rect: Some(patch.local),
            ..look.clone()
        };
        let content = Content::of(patch.width, patch.height, &local, patch.scale, dark, None);
        (patch, content)
    }

    fn glowing() -> HighlightState {
        state(
            HighlightSettings {
                enabled: true,
                width: 4,
                blend: 50,
                ..HighlightSettings::default()
            },
            None,
        )
    }

    #[test]
    fn a_patch_covers_the_ring_and_its_glow_in_device_pixels() {
        let area = rect(1920.0, 0.0, 2560.0, 1440.0);
        let look = glowing();
        let (patch, _) = on_screen(rect(2020.0, 200.0, 800.0, 600.0), area, 0.5, &look, false);
        assert_eq!((patch.x, patch.y), (1992, 172));
        assert_eq!((patch.width, patch.height), (856, 656));
        assert_eq!(patch.scale, 2.0);
        assert_eq!(patch.local, rect(14.0, 14.0, 400.0, 300.0));
        let gone = rect(-500.0, 0.0, 100.0, 100.0);
        assert_eq!(super::patch(gone, area, 0.5, &look.settings), None);
    }

    #[test]
    fn a_move_with_the_same_size_and_style_does_not_rasterise() {
        let look = glowing();
        for (scale, area) in [
            (1.0, rect(0.0, 0.0, 1920.0, 1080.0)),
            (1.25, rect(-2400.0, 120.0, 2400.0, 1350.0)),
            (1.5, rect(1920.0, 0.0, 2880.0, 1620.0)),
            (1.75, rect(0.0, -1890.0, 3360.0, 1890.0)),
            (2.0, rect(0.0, 0.0, 3840.0, 2160.0)),
        ] {
            let css = 1.0 / scale;
            let start = rect(area.x + 300.0, area.y + 200.0, 901.0, 603.0);
            let (first_patch, first) = on_screen(start, area, css, &look, true);
            for step in 1..500 {
                let moved = rect(
                    start.x + f64::from(step),
                    start.y + f64::from(step * 2 % 7),
                    start.width,
                    start.height,
                );
                let (patch, content) = on_screen(moved, area, css, &look, true);
                assert_eq!(content, first, "step {step} at scale {scale}");
                assert_eq!(
                    (patch.width, patch.height),
                    (first_patch.width, first_patch.height)
                );
            }
        }
    }

    #[test]
    fn a_glide_between_windows_of_one_size_rasterises_once() {
        let look = glowing();
        let area = rect(0.0, 0.0, 2880.0, 1620.0);
        let css = 1.0 / 1.5;
        let from = rect(40.0, 60.0, 1380.0, 1500.0);
        let to = rect(1460.0, 60.0, 1380.0, 1500.0);
        let (_, first) = on_screen(from, area, css, &look, false);
        for frame in 1..=9 {
            let between = lerp_rect(from, to, f64::from(frame) / 9.0);
            let (_, content) = on_screen(between, area, css, &look, false);
            assert_eq!(content, first, "frame {frame}");
        }
    }

    #[test]
    fn a_change_of_size_scale_colour_or_style_rasterises_again() {
        let look = glowing();
        let area = rect(0.0, 0.0, 2560.0, 1440.0);
        let window = rect(300.0, 200.0, 900.0, 600.0);
        let (_, first) = on_screen(window, area, 1.0, &look, false);
        let (_, again) = on_screen(window, area, 1.0, &look, false);
        assert_eq!(again, first);

        let wider = rect(300.0, 200.0, 901.0, 600.0);
        assert_ne!(on_screen(wider, area, 1.0, &look, false).1, first);
        let taller = rect(300.0, 200.0, 900.0, 599.0);
        assert_ne!(on_screen(taller, area, 1.0, &look, false).1, first);
        assert_ne!(on_screen(window, area, 0.5, &look, false).1, first);
        assert_ne!(on_screen(window, area, 1.0, &look, true).1, first);
        let at_the_edge = rect(4.0, 200.0, 900.0, 600.0);
        assert_ne!(on_screen(at_the_edge, area, 1.0, &look, false).1, first);

        let restyled = [
            HighlightState {
                desk_color: Some("var(--c3)".into()),
                settings: HighlightSettings {
                    color: crate::highlight::DESK_COLOUR.into(),
                    ..look.settings.clone()
                },
                ..look.clone()
            },
            HighlightState {
                signal: Some("leader"),
                settings: HighlightSettings {
                    signals: true,
                    ..look.settings.clone()
                },
                ..look.clone()
            },
            HighlightState {
                signal: Some("paused"),
                settings: HighlightSettings {
                    signals: true,
                    ..look.settings.clone()
                },
                ..look.clone()
            },
            HighlightState {
                solid: true,
                ..look.clone()
            },
            HighlightState {
                mark: false,
                ..look.clone()
            },
            HighlightState {
                visible: false,
                ..look.clone()
            },
        ];
        for other in &restyled {
            let (_, content) = on_screen(window, area, 1.0, other, false);
            assert_ne!(content, first, "{other:?}");
        }
        let settings = [
            HighlightSettings {
                width: 5,
                ..look.settings.clone()
            },
            HighlightSettings {
                blend: 51,
                ..look.settings.clone()
            },
            HighlightSettings {
                opacity: 80,
                ..look.settings.clone()
            },
            HighlightSettings {
                mark: Mark::Aura,
                ..look.settings.clone()
            },
            HighlightSettings {
                roundness: Roundness::Pixels(3),
                ..look.settings.clone()
            },
            HighlightSettings {
                placement: Placement::Inside,
                ..look.settings.clone()
            },
            HighlightSettings {
                color: "#00ff00".into(),
                ..look.settings.clone()
            },
        ];
        for changed in settings {
            let other = state(changed, None);
            let (_, content) = on_screen(window, area, 1.0, &other, false);
            assert_ne!(content, first, "{other:?}");
        }
    }

    #[test]
    fn a_change_that_leaves_the_pixels_alone_does_not_rasterise() {
        let look = glowing();
        let area = rect(0.0, 0.0, 2560.0, 1440.0);
        let window = rect(300.0, 200.0, 900.0, 600.0);
        let (_, first) = on_screen(window, area, 1.0, &look, false);
        let other = HighlightState {
            moving: true,
            fill: Some(64.0),
            label: "highlight-2".into(),
            serial: 9,
            settings: HighlightSettings {
                motion: crate::highlight::Motion::Glide,
                hide_while_moving: true,
                ..look.settings.clone()
            },
            ..look
        };
        let (_, content) = on_screen(window, area, 1.0, &other, false);
        assert_eq!(content, first);
        let mut one = vec![0; 80 * 60 * 4];
        let mut two = vec![0; 80 * 60 * 4];
        let drawn = HighlightState {
            rect: Some(rect(10.0, 10.0, 50.0, 30.0)),
            ..other
        };
        let same = HighlightState {
            moving: false,
            serial: 1,
            label: String::new(),
            ..drawn.clone()
        };
        rasterize_overlay(&mut one, 80, 60, &drawn, 1.0, false, None);
        rasterize_overlay(&mut two, 80, 60, &same, 1.0, false, None);
        assert_eq!(one, two);
    }

    fn canvas(mark: Option<Rect>) -> Drawn {
        Drawn {
            rect: mark,
            dark: false,
            scale: 1,
            width: 640,
            height: 480,
        }
    }

    fn areas(damage: Damage) -> Vec<Area> {
        match damage {
            Damage::Areas(areas) => areas,
            Damage::Everything => panic!("expected areas, not a full redraw"),
        }
    }

    fn covered(areas: &[Area], x: i32, y: i32) -> bool {
        areas.iter().any(|area| {
            x >= area.x && x < area.x + area.width && y >= area.y && y < area.y + area.height
        })
    }

    fn uncovered_ink(areas: &[Area], mark: Rect, settings: &HighlightSettings) -> Option<String> {
        let out = offset(settings);
        let frame = framed(mark, out, Some((640.0, 480.0)));
        let stroke = f64::from(settings.width);
        let glow = if settings.mark == Mark::Aura {
            stroke * 3.0
        } else {
            stroke * (f64::from(settings.blend) / 100.0) * 4.0
        };
        let (outside, inside) = (glow / 2.0 + 2.0, stroke + glow / 2.0 + 2.0);
        for y in -40..520 {
            for x in -40..680 {
                let d = reference_sdf(
                    f64::from(x) + 0.5,
                    f64::from(y) + 0.5,
                    frame.x + frame.width / 2.0,
                    frame.y + frame.height / 2.0,
                    frame.width / 2.0,
                    frame.height / 2.0,
                    radius(settings) + out,
                );
                if d <= outside && d >= -inside && !covered(areas, x, y) {
                    return Some(format!("{x},{y} of {mark:?} with {settings:?}"));
                }
            }
        }
        None
    }

    fn looks() -> Vec<HighlightSettings> {
        let base = HighlightSettings {
            enabled: true,
            ..HighlightSettings::default()
        };
        let mut looks = Vec::new();
        for width in [1, 4, 12] {
            for placement in [Placement::Outside, Placement::Center, Placement::Inside] {
                for (mark, blend, roundness) in [
                    (Mark::Frame, 0, Roundness::default()),
                    (Mark::Frame, 100, Roundness::Pixels(24)),
                    (Mark::Aura, 0, Roundness::Pixels(0)),
                    (Mark::Aura, 40, Roundness::Pixels(24)),
                ] {
                    looks.push(HighlightSettings {
                        width,
                        placement,
                        mark,
                        blend,
                        roundness,
                        ..base.clone()
                    });
                }
            }
        }
        looks
    }

    #[test]
    fn a_moved_mark_damages_the_old_and_the_new_ring_with_their_glow() {
        let moves = [
            (
                rect(60.0, 50.0, 300.0, 220.0),
                rect(250.5, 180.25, 330.0, 240.0),
            ),
            (rect(0.0, 0.0, 640.0, 480.0), rect(320.0, 0.0, 320.0, 480.0)),
            (
                rect(-30.0, 400.0, 200.0, 150.0),
                rect(100.0, 100.0, 20.0, 12.0),
            ),
        ];
        for settings in looks() {
            for (from, to) in moves {
                let damaged = areas(damage(
                    Some(canvas(Some(from))),
                    canvas(Some(to)),
                    &settings,
                ));
                assert_eq!(uncovered_ink(&damaged, from, &settings), None);
                assert_eq!(uncovered_ink(&damaged, to, &settings), None);
                assert!(damaged.iter().all(|area| area.width > 0 && area.height > 0));
            }
        }
    }

    #[test]
    fn a_moved_mark_leaves_the_inside_of_a_large_window_alone() {
        let settings = HighlightSettings {
            enabled: true,
            width: 2,
            ..HighlightSettings::default()
        };
        let from = rect(20.0, 20.0, 600.0, 440.0);
        let to = rect(24.0, 22.0, 600.0, 440.0);
        let damaged = areas(damage(
            Some(canvas(Some(from))),
            canvas(Some(to)),
            &settings,
        ));
        assert_eq!(damaged.len(), 8);
        assert!(!covered(&damaged, 320, 240));
        let pixels: i64 = damaged
            .iter()
            .map(|area| i64::from(area.width) * i64::from(area.height))
            .sum();
        assert!(pixels < 640 * 480 / 2, "{pixels} pixels damaged");
    }

    #[test]
    fn a_mark_that_did_not_move_damages_nothing() {
        let settings = HighlightSettings::default();
        let mark = Some(rect(20.0, 20.0, 600.0, 440.0));
        assert_eq!(
            damage(Some(canvas(mark)), canvas(mark), &settings),
            Damage::Areas(Vec::new())
        );
        assert_eq!(
            damage(Some(canvas(None)), canvas(None), &settings),
            Damage::Areas(Vec::new())
        );
    }

    #[test]
    fn a_mark_that_appears_or_goes_damages_only_itself() {
        let settings = HighlightSettings {
            enabled: true,
            ..HighlightSettings::default()
        };
        let mark = rect(100.0, 100.0, 12.0, 9.0);
        let shown = areas(damage(Some(canvas(None)), canvas(Some(mark)), &settings));
        let gone = areas(damage(Some(canvas(Some(mark))), canvas(None), &settings));
        assert_eq!(shown.len(), 1);
        assert_eq!(shown, gone);
        assert_eq!(uncovered_ink(&shown, mark, &settings), None);
        assert!(!covered(&shown, 400, 300));
    }

    #[test]
    fn a_first_draw_or_a_changed_canvas_redraws_everything() {
        let settings = HighlightSettings::default();
        let from = canvas(Some(rect(20.0, 20.0, 300.0, 200.0)));
        let to = canvas(Some(rect(40.0, 20.0, 300.0, 200.0)));
        assert_eq!(damage(None, to, &settings), Damage::Everything);
        for changed in [
            Drawn { dark: true, ..to },
            Drawn { scale: 2, ..to },
            Drawn { width: 800, ..to },
            Drawn { height: 600, ..to },
            Drawn { dark: true, ..from },
        ] {
            assert_eq!(
                damage(Some(from), changed, &settings),
                Damage::Everything,
                "{changed:?}"
            );
        }
        for broken in [
            rect(f64::NAN, 20.0, 300.0, 200.0),
            rect(20.0, 20.0, f64::INFINITY, 200.0),
            rect(20.0, 4e9, 300.0, 200.0),
        ] {
            assert_eq!(
                damage(Some(from), canvas(Some(broken)), &settings),
                Damage::Everything
            );
            assert_eq!(
                damage(Some(canvas(Some(broken))), to, &settings),
                Damage::Everything
            );
        }
    }

    #[test]
    fn only_a_change_that_shows_makes_a_different_look() {
        let look = HighlightState {
            desk_color: Some("var(--c2)".into()),
            ..glowing()
        };
        let moved = HighlightState {
            rect: Some(rect(1.0, 2.0, 3.0, 4.0)),
            moving: true,
            fill: Some(64.0),
            label: "highlight-1".into(),
            serial: 7,
            ..look.clone()
        };
        let hidden = HighlightState {
            visible: false,
            ..look.clone()
        };
        assert!(same_look(&look, &moved));
        assert!(same_look(&look, &hidden));
        let changed = [
            HighlightState {
                desk_color: Some("var(--c3)".into()),
                ..look.clone()
            },
            HighlightState {
                signal: Some("leader"),
                ..look.clone()
            },
            HighlightState {
                solid: true,
                ..look.clone()
            },
            HighlightState {
                mark: false,
                ..look.clone()
            },
            HighlightState {
                settings: HighlightSettings {
                    width: 5,
                    ..look.settings.clone()
                },
                ..look.clone()
            },
            HighlightState {
                settings: HighlightSettings {
                    color: "#123456".into(),
                    ..look.settings.clone()
                },
                ..look.clone()
            },
        ];
        for other in &changed {
            assert!(!same_look(&look, other), "{other:?}");
        }
    }
}
