use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    ffi::c_void,
    mem::size_of,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM},
        Graphics::{
            Dwm::DwmGetColorizationColor,
            Gdi::{
                AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
                CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject,
                HBITMAP, HDC, HGDIOBJ, SelectObject,
            },
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, KillTimer, RegisterClassExW,
            SPI_GETCLIENTAREAANIMATION, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE,
            SWP_NOZORDER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetTimer, SetWindowPos, ShowWindow,
            SystemParametersInfoW, ULW_ALPHA, UpdateLayeredWindow, WM_DWMCOLORIZATIONCOLORCHANGED,
            WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
            WS_EX_TRANSPARENT, WS_POPUP,
        },
    },
    core::{BOOL, PCWSTR, w},
};

use super::{HighlightState, Motion, Rect, paint, windows_composition};

pub(super) const CLASS_NAME: PCWSTR = w!("NimbleHighlightOverlay");
pub(super) const GLIDE_DURATION: Duration = Duration::from_millis(140);
const GLIDE_FRAME_MS: u32 = 16;

struct Glide {
    from: Rect,
    to: Rect,
    started: Instant,
    entry: OverlayEntry,
    dark: bool,
}

struct Surface {
    hwnd: HWND,
    dc: HDC,
    bitmap: Option<(HBITMAP, *mut u8, usize, usize)>,
    trail: paint::Trail,
    painted: Option<paint::Content>,
    old: HGDIOBJ,
    shown: bool,
    shown_rect: Option<Rect>,
    glide: Option<Glide>,
}

impl Surface {
    fn create() -> Option<Self> {
        register_class()?;
        let module = unsafe { GetModuleHandleW(None).ok()? };
        let ex_style =
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let hwnd = unsafe {
            CreateWindowExW(
                ex_style,
                CLASS_NAME,
                w!("Nimble focus"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(HINSTANCE(module.0)),
                None,
            )
            .ok()?
        };
        let dc = unsafe { CreateCompatibleDC(None) };
        if dc.is_invalid() {
            let _ = unsafe { DestroyWindow(hwnd) };
            return None;
        }
        Some(Self {
            hwnd,
            dc,
            bitmap: None,
            trail: paint::Trail::default(),
            painted: None,
            old: HGDIOBJ::default(),
            shown: false,
            shown_rect: None,
            glide: None,
        })
    }

    fn ensure_buffer(
        &mut self,
        width: usize,
        height: usize,
    ) -> Option<(&mut [u8], &mut paint::Trail)> {
        let reuse = self
            .bitmap
            .is_some_and(|(_, _, bw, bh)| bw == width && bh == height);
        if !reuse {
            self.release_bitmap();
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width as i32,
                    biHeight: -(height as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bitmap = unsafe {
                CreateDIBSection(
                    Some(self.dc),
                    &raw const info,
                    DIB_RGB_COLORS,
                    &raw mut bits,
                    None,
                    0,
                )
                .ok()?
            };
            if bits.is_null() {
                let _ = unsafe { DeleteObject(HGDIOBJ(bitmap.0)) };
                return None;
            }
            let old = unsafe { SelectObject(self.dc, HGDIOBJ(bitmap.0)) };
            self.old = old;
            self.bitmap = Some((bitmap, bits.cast::<u8>(), width, height));
            self.trail = paint::Trail::zeroed(width, height);
        }
        let (_, ptr, bw, bh) = self.bitmap?;
        let buffer = unsafe { std::slice::from_raw_parts_mut(ptr, bw * bh * 4) };
        Some((buffer, &mut self.trail))
    }

    fn release_bitmap(&mut self) {
        self.trail = paint::Trail::default();
        self.painted = None;
        if let Some((bitmap, _, _, _)) = self.bitmap.take() {
            if !self.old.is_invalid() {
                unsafe {
                    SelectObject(self.dc, self.old);
                }
                self.old = HGDIOBJ::default();
            }
            let _ = unsafe { DeleteObject(HGDIOBJ(bitmap.0)) };
        }
    }

    fn hide(&mut self) {
        self.glide = None;
        self.shown_rect = None;
        if self.shown {
            let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
            self.shown = false;
        }
        self.release_bitmap();
    }

    fn present(&mut self, x: i32, y: i32, width: usize, height: usize) -> bool {
        let dst = POINT { x, y };
        let size = SIZE {
            cx: width as i32,
            cy: height as i32,
        };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let ok = unsafe {
            UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&raw const dst),
                Some(&raw const size),
                Some(self.dc),
                Some(&raw const src),
                COLORREF(0),
                Some(&raw const blend),
                ULW_ALPHA,
            )
            .is_ok()
        };
        if ok && !self.shown {
            let _ = unsafe { ShowWindow(self.hwnd, SW_SHOWNOACTIVATE) };
            self.shown = true;
        }
        ok
    }

    fn move_to(&mut self, x: i32, y: i32) {
        let moved = unsafe {
            SetWindowPos(
                self.hwnd,
                None,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
            )
        };
        if moved.is_err() {
            self.painted = None;
        }
    }

    fn draw_rect(
        &mut self,
        rect: Rect,
        entry: &OverlayEntry,
        dark: bool,
        accent: Option<paint::Rgb>,
    ) {
        let state = &entry.state;
        let Some(patch) = paint::patch(rect, entry.area, entry.css, &state.settings) else {
            self.hide();
            return;
        };
        let mut local = state.clone();
        local.rect = Some(patch.local);
        let content =
            paint::Content::of(patch.width, patch.height, &local, patch.scale, dark, accent);
        if self.shown && self.painted == Some(content) {
            self.move_to(patch.x, patch.y);
        } else {
            let Some((buffer, trail)) = self.ensure_buffer(patch.width, patch.height) else {
                return;
            };
            content.paint(buffer, trail);
            self.painted = self
                .present(patch.x, patch.y, patch.width, patch.height)
                .then_some(content);
        }
        self.shown_rect = Some(rect);
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        self.release_bitmap();
        if !self.dc.is_invalid() {
            let _ = unsafe { DeleteDC(self.dc) };
        }
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_DWMCOLORIZATIONCOLORCHANGED {
        COLOURS_CHANGED.store(true, Ordering::SeqCst);
        super::windows::post_draw();
    }
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

pub(super) fn register_class() -> Option<()> {
    static REGISTERED: OnceLock<bool> = OnceLock::new();
    let ok = *REGISTERED.get_or_init(|| {
        let Ok(module) = (unsafe { GetModuleHandleW(None) }) else {
            return false;
        };
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wnd_proc),
            hInstance: HINSTANCE(module.0),
            lpszClassName: CLASS_NAME,
            ..Default::default()
        };
        unsafe { RegisterClassExW(&raw const wc) != 0 }
    });
    ok.then_some(())
}

fn animations_enabled() -> bool {
    let mut animated = BOOL::from(true);
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut animated).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
    };
    !ok || animated.as_bool()
}

fn system_accent() -> Option<paint::Rgb> {
    let mut argb = 0u32;
    let mut opaque = BOOL(0);
    unsafe { DwmGetColorizationColor(&raw mut argb, &raw mut opaque).ok()? };
    Some(paint::Rgb::new(
        ((argb >> 16) & 0xff) as u8,
        ((argb >> 8) & 0xff) as u8,
        (argb & 0xff) as u8,
    ))
}

#[derive(Clone)]
pub(super) struct OverlayEntry {
    pub label: String,
    pub area: Rect,
    pub css: f64,
    pub state: HighlightState,
}

struct RenderBatch {
    seq: u64,
    entries: Vec<OverlayEntry>,
    dark: bool,
}

static PENDING: Mutex<Option<RenderBatch>> = Mutex::new(None);
static COLOURS_CHANGED: AtomicBool = AtomicBool::new(false);

thread_local! {
    static SURFACES: RefCell<BTreeMap<String, Surface>> = const { RefCell::new(BTreeMap::new()) };
    static LAST_SEQ: Cell<u64> = const { Cell::new(0) };
    static GLIDE_TIMER: Cell<usize> = const { Cell::new(0) };
}

fn sync_timer(need: bool) {
    GLIDE_TIMER.with(|timer| {
        let current = timer.get();
        if need && current == 0 {
            let id = unsafe { SetTimer(None, 0, GLIDE_FRAME_MS, None) };
            timer.set(id);
        } else if !need && current != 0 {
            let _ = unsafe { KillTimer(None, current) };
            timer.set(0);
        }
    });
}

pub(super) fn submit(seq: u64, entries: Vec<OverlayEntry>, dark: bool) {
    if super::windows::on_watcher_thread() {
        render(seq, &entries, dark);
    } else {
        let mut pending = PENDING
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if pending.as_ref().is_none_or(|before| seq >= before.seq) {
            *pending = Some(RenderBatch { seq, entries, dark });
        }
        drop(pending);
        super::windows::post_draw();
    }
}

pub(super) fn drain() {
    let pending = PENDING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take();
    if let Some(batch) = pending {
        render(batch.seq, &batch.entries, batch.dark);
    }
    if COLOURS_CHANGED.swap(false, Ordering::SeqCst)
        && super::forget_system_colour(&mut super::lock())
    {
        super::publish_overlays();
    }
}

pub(super) fn clear() {
    *PENDING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
    sync_timer(false);
    SURFACES.with_borrow_mut(|surfaces| surfaces.clear());
    windows_composition::clear();
}

pub(super) fn tick_glide() {
    let any_gliding = SURFACES.with_borrow_mut(|surfaces| {
        let accent = surfaces
            .values()
            .any(|surface| {
                surface
                    .glide
                    .as_ref()
                    .is_some_and(|glide| glide.entry.state.settings.color == "system")
            })
            .then(system_accent)
            .flatten();
        let mut active = false;
        for surface in surfaces.values_mut() {
            let Some(glide) = surface.glide.take() else {
                continue;
            };
            let t = glide.started.elapsed().as_secs_f64() / GLIDE_DURATION.as_secs_f64();
            let rect = if t >= 1.0 {
                glide.to
            } else {
                paint::lerp_rect(glide.from, glide.to, t)
            };
            let color = (glide.entry.state.settings.color == "system")
                .then_some(accent)
                .flatten();
            surface.draw_rect(rect, &glide.entry, glide.dark, color);
            if t < 1.0 {
                surface.glide = Some(glide);
                active = true;
            }
        }
        active
    });
    sync_timer(any_gliding);
}

pub(super) fn render(seq: u64, entries: &[OverlayEntry], dark: bool) {
    if seq > 0 {
        let prev = LAST_SEQ.get();
        if seq < prev {
            return;
        }
        LAST_SEQ.set(seq);
    }
    let accent = entries
        .iter()
        .any(|entry| entry.state.settings.color == "system")
        .then(system_accent)
        .flatten();
    let animated = animations_enabled();
    if windows_composition::render(entries, dark, accent, animated) {
        return;
    }
    let any_gliding = SURFACES.with_borrow_mut(|surfaces| {
        let keep: Vec<&str> = entries.iter().map(|entry| entry.label.as_str()).collect();
        surfaces.retain(|label, _| keep.contains(&label.as_str()));
        let mut gliding = false;
        for entry in entries {
            let label = &entry.label;
            let state = &entry.state;
            if !state.visible || !state.settings.enabled {
                if let Some(surface) = surfaces.get_mut(label) {
                    surface.hide();
                }
                continue;
            }
            let surface = match surfaces.entry(label.clone()) {
                std::collections::btree_map::Entry::Occupied(slot) => slot.into_mut(),
                std::collections::btree_map::Entry::Vacant(slot) => {
                    let Some(created) = Surface::create() else {
                        continue;
                    };
                    slot.insert(created)
                }
            };
            let Some(target) = state.rect.filter(|_| state.mark) else {
                surface.hide();
                continue;
            };
            let should_glide = animated
                && !state.moving
                && state.settings.motion == Motion::Glide
                && surface.shown_rect.is_some_and(|before| before != target);
            if should_glide && let Some(from) = surface.shown_rect {
                surface.glide = Some(Glide {
                    from,
                    to: target,
                    started: Instant::now(),
                    entry: entry.clone(),
                    dark,
                });
                surface.draw_rect(from, entry, dark, accent);
                gliding = true;
            } else {
                surface.glide = None;
                surface.draw_rect(target, entry, dark, accent);
            }
        }
        gliding
    });
    sync_timer(any_gliding);
}
