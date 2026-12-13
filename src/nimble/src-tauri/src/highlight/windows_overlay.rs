use std::{
    cell::RefCell,
    collections::BTreeMap,
    ffi::c_void,
    mem::size_of,
    sync::{Mutex, OnceLock},
};

use windows::{
    Win32::{
        Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM},
        Graphics::Gdi::{
            AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
            CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP,
            HDC, HGDIOBJ, SelectObject,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassExW, SW_HIDE,
            SW_SHOWNOACTIVATE, ShowWindow, ULW_ALPHA, UpdateLayeredWindow, WNDCLASSEXW,
            WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
            WS_POPUP,
        },
    },
    core::{PCWSTR, w},
};

use super::{HighlightState, Rect, paint};

const CLASS_NAME: PCWSTR = w!("NimbleHighlightOverlay");

struct Surface {
    hwnd: HWND,
    dc: HDC,
    bitmap: Option<(HBITMAP, *mut u8, usize, usize)>,
    old: HGDIOBJ,
    shown: bool,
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
            old: HGDIOBJ::default(),
            shown: false,
        })
    }

    fn ensure_buffer(&mut self, width: usize, height: usize) -> Option<&mut [u8]> {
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
        }
        let (_, ptr, bw, bh) = self.bitmap?;
        Some(unsafe { std::slice::from_raw_parts_mut(ptr, bw * bh * 4) })
    }

    fn release_bitmap(&mut self) {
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
        if self.shown {
            let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
            self.shown = false;
        }
    }

    fn present(&mut self, x: i32, y: i32, width: usize, height: usize) {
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
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

fn register_class() -> Option<()> {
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

pub(super) struct OverlayEntry {
    pub label: String,
    pub area: Rect,
    pub css: f64,
    pub state: HighlightState,
}

struct RenderBatch {
    entries: Vec<OverlayEntry>,
    dark: bool,
}

static PENDING: Mutex<Option<RenderBatch>> = Mutex::new(None);

thread_local! {
    static SURFACES: RefCell<BTreeMap<String, Surface>> = const { RefCell::new(BTreeMap::new()) };
}

pub(super) fn submit(entries: Vec<OverlayEntry>, dark: bool) {
    if super::windows::on_watcher_thread() {
        render(&entries, dark);
    } else {
        *PENDING
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(RenderBatch { entries, dark });
        super::windows::post_draw();
    }
}

pub(super) fn drain() {
    let pending = PENDING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take();
    if let Some(batch) = pending {
        render(&batch.entries, batch.dark);
    }
}

pub(super) fn clear() {
    *PENDING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
    SURFACES.with_borrow_mut(|surfaces| surfaces.clear());
}

pub(super) fn render(entries: &[OverlayEntry], dark: bool) {
    SURFACES.with_borrow_mut(|surfaces| {
        let keep: Vec<&str> = entries.iter().map(|entry| entry.label.as_str()).collect();
        surfaces.retain(|label, _| keep.contains(&label.as_str()));
        for entry in entries {
            let label = &entry.label;
            let display_area = entry.area;
            let css_scale = entry.css;
            let state = &entry.state;
            let scale = if css_scale.is_finite() && css_scale > 0.0 {
                1.0 / css_scale
            } else {
                1.0
            };
            if !state.visible || !state.settings.enabled {
                if let Some(surface) = surfaces.get_mut(label) {
                    surface.hide();
                }
                continue;
            }
            let surface = match surfaces.entry(label.clone()) {
                std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::btree_map::Entry::Vacant(entry) => {
                    let Some(created) = Surface::create() else {
                        continue;
                    };
                    entry.insert(created)
                }
            };
            let Some(rect) = state.rect.filter(|_| state.mark) else {
                surface.hide();
                continue;
            };
            let out = paint::offset(&state.settings);
            let glow = paint::glow_margin(&state.settings);
            let pad = out + glow + 2.0;
            let disp_w = display_area.width * css_scale;
            let disp_h = display_area.height * css_scale;
            let box_x = (rect.x - pad).max(0.0);
            let box_y = (rect.y - pad).max(0.0);
            let box_r = (rect.x + rect.width + pad).min(disp_w);
            let box_b = (rect.y + rect.height + pad).min(disp_h);
            if box_r <= box_x || box_b <= box_y {
                surface.hide();
                continue;
            }
            let phys_x = (display_area.x + box_x * scale).floor() as i32;
            let phys_y = (display_area.y + box_y * scale).floor() as i32;
            let width = ((box_r - box_x) * scale).ceil().max(1.0) as usize;
            let height = ((box_b - box_y) * scale).ceil().max(1.0) as usize;
            let mut local = state.clone();
            local.rect = Some(Rect {
                x: rect.x - box_x,
                y: rect.y - box_y,
                width: rect.width,
                height: rect.height,
            });
            let Some(buf) = surface.ensure_buffer(width, height) else {
                continue;
            };
            paint::rasterize_overlay(buf, width, height, &local, scale, dark);
            surface.present(phys_x, phys_y, width, height);
        }
    });
}
