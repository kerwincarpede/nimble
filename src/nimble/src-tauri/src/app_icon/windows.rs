use std::{ffi::c_void, mem::size_of, thread};

use windows::{
    Win32::{
        Foundation::SIZE,
        Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
            HBITMAP, ReleaseDC,
        },
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize, IBindCtx},
        UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY},
    },
    core::HSTRING,
};

use super::{cached_icon, ico};

const PIXELS: u32 = 64;

pub(super) fn icon(key: &str, location: &str) -> Option<String> {
    if key.trim().is_empty() || key.contains('\0') {
        return None;
    }
    cached_icon(key, || {
        let location = HSTRING::from(location);
        thread::spawn(move || {
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
                .ok()
                .ok()?;
            let pixels = pixels(&location);
            unsafe { CoUninitialize() };
            Some(("image/x-icon", ico(PIXELS, &pixels?)))
        })
        .join()
        .ok()?
    })
}

fn pixels(location: &HSTRING) -> Option<Vec<u8>> {
    let side = PIXELS as i32;
    let bitmap = unsafe {
        let item: IShellItemImageFactory =
            SHCreateItemFromParsingName(location, None::<&IBindCtx>).ok()?;
        item.GetImage(SIZE { cx: side, cy: side }, SIIGBF_ICONONLY)
            .ok()?
    };
    let pixels = bitmap_pixels(bitmap);
    let _ = unsafe { DeleteObject(bitmap.into()) };
    pixels
}

fn bitmap_pixels(bitmap: HBITMAP) -> Option<Vec<u8>> {
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: PIXELS as i32,
            biHeight: PIXELS as i32,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0u8; (PIXELS * PIXELS * 4) as usize];
    let rows = unsafe {
        let screen = GetDC(None);
        let rows = GetDIBits(
            screen,
            bitmap,
            0,
            PIXELS,
            Some(pixels.as_mut_ptr().cast::<c_void>()),
            &raw mut info,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, screen);
        rows
    };
    (rows == PIXELS as i32).then_some(pixels)
}
