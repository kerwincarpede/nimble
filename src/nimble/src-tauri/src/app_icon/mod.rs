#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::runtime::action::AppId;

#[cfg(target_os = "macos")]
pub(crate) use macos::png as macos_png;

const PNG: &str = "image/png";
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const SVG: &str = "image/svg+xml";
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const MAX_ICON_BYTES: u64 = 512 * 1024;

pub(crate) fn of(app: &AppId) -> Option<String> {
    match app {
        #[cfg(target_os = "macos")]
        AppId::BundleId { id } => macos::icon(id),
        #[cfg(target_os = "linux")]
        AppId::DesktopId { id } => linux::icon(id),
        #[cfg(target_os = "windows")]
        AppId::Exe { path } => windows::icon(path, path),
        #[cfg(target_os = "windows")]
        AppId::Aumid { id } => windows::icon(id, &format!("shell:AppsFolder\\{id}")),
        _ => None,
    }
}

pub(crate) fn cached(app: &AppId) -> Option<String> {
    let key = match app {
        AppId::BundleId { id } | AppId::DesktopId { id } | AppId::Aumid { id } => id.trim(),
        AppId::Exe { path } => path.trim(),
    };
    if key.is_empty() {
        return None;
    }
    ICONS
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .get(key)
        .cloned()
        .flatten()
}

static ICONS: Mutex<BTreeMap<String, Option<String>>> = Mutex::new(BTreeMap::new());

pub(crate) fn cached_icon(
    key: &str,
    read: impl FnOnce() -> Option<(&'static str, Vec<u8>)>,
) -> Option<String> {
    if let Some(known) = ICONS.lock().unwrap().get(key) {
        return known.clone();
    }
    let icon = read().map(|(mime, bytes)| data_url(mime, &bytes));
    ICONS.lock().unwrap().insert(key.to_owned(), icon.clone());
    icon
}

fn found_icon(key: &str, read: impl FnOnce() -> Option<(&'static str, Vec<u8>)>) -> Option<String> {
    if let Some(Some(known)) = ICONS.lock().unwrap().get(key) {
        return Some(known.clone());
    }
    let (mime, bytes) = read()?;
    let icon = data_url(mime, &bytes);
    ICONS
        .lock()
        .unwrap()
        .insert(key.to_owned(), Some(icon.clone()));
    Some(icon)
}

fn data_url(mime: &str, bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut url = format!("data:{mime};base64,");
    for chunk in bytes.chunks(3) {
        let bits = chunk.iter().enumerate().fold(0u32, |bits, (index, byte)| {
            bits | (u32::from(*byte) << (16 - 8 * index))
        });
        for place in 0..4 {
            if place <= chunk.len() {
                url.push(DIGITS[((bits >> (18 - 6 * place)) & 0x3f) as usize] as char);
            } else {
                url.push('=');
            }
        }
    }
    url
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn icon_file(icon: &str, data_folders: &[PathBuf]) -> Option<(&'static str, Vec<u8>)> {
    let direct = Path::new(icon);
    if direct.is_absolute() {
        return read_icon(direct);
    }
    if icon.is_empty() || icon.contains('/') {
        return None;
    }
    let name = icon
        .strip_suffix(".png")
        .or_else(|| icon.strip_suffix(".svg"))
        .unwrap_or(icon);
    let themed = [
        ("64x64", "png"),
        ("128x128", "png"),
        ("scalable", "svg"),
        ("256x256", "png"),
        ("512x512", "png"),
        ("48x48", "png"),
        ("32x32", "png"),
    ];
    data_folders
        .iter()
        .flat_map(|folder| {
            themed
                .iter()
                .map(move |(size, kind)| {
                    folder.join(format!("icons/hicolor/{size}/apps/{name}.{kind}"))
                })
                .chain(
                    ["png", "svg"]
                        .into_iter()
                        .map(move |kind| folder.join(format!("pixmaps/{name}.{kind}"))),
                )
        })
        .find_map(|path| read_icon(&path))
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn read_icon(path: &Path) -> Option<(&'static str, Vec<u8>)> {
    let mime = match path.extension()?.to_str()? {
        "png" => PNG,
        "svg" => SVG,
        _ => return None,
    };
    let details = fs::metadata(path).ok()?;
    if !details.is_file() || details.len() > MAX_ICON_BYTES {
        return None;
    }
    Some((mime, fs::read(path).ok()?))
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn ico(size: u32, premultiplied_bgra: &[u8]) -> Vec<u8> {
    let mask_row = size.div_ceil(32) * 4;
    let image_bytes = 40 + size * size * 4 + mask_row * size;
    let mut file = Vec::with_capacity(22 + image_bytes as usize);
    file.extend([0, 0, 1, 0, 1, 0, size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
    file.extend(image_bytes.to_le_bytes());
    file.extend(22u32.to_le_bytes());
    file.extend(40u32.to_le_bytes());
    file.extend(size.to_le_bytes());
    file.extend((size * 2).to_le_bytes());
    file.extend([1, 0, 32, 0]);
    file.extend([0; 24]);
    for pixel in premultiplied_bgra.as_chunks::<4>().0 {
        let alpha = u32::from(pixel[3]);
        let straight = |value: u8| {
            (u32::from(value) * 255)
                .checked_div(alpha)
                .map_or(0, |value| value.min(255) as u8)
        };
        file.extend([
            straight(pixel[0]),
            straight(pixel[1]),
            straight(pixel[2]),
            pixel[3],
        ]);
    }
    file.resize(22 + image_bytes as usize, 0);
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_base64_with_and_without_padding() {
        assert_eq!(data_url(PNG, b""), "data:image/png;base64,");
        assert_eq!(data_url(PNG, b"f"), "data:image/png;base64,Zg==");
        assert_eq!(data_url(PNG, b"fo"), "data:image/png;base64,Zm8=");
        assert_eq!(data_url(PNG, b"foo"), "data:image/png;base64,Zm9v");
        assert_eq!(data_url(PNG, b"foobar"), "data:image/png;base64,Zm9vYmFy");
        assert_eq!(data_url(PNG, &[0xfb, 0xff]), "data:image/png;base64,+/8=");
    }

    #[test]
    fn reads_an_icon_once_even_when_there_is_none() {
        let mut reads = 0;
        let mut read = |png: Option<&[u8]>| {
            cached_icon("com.example.cached-once", || {
                reads += 1;
                png.map(|bytes| (PNG, bytes.to_vec()))
            })
        };
        assert_eq!(
            read(Some(b"foo")).as_deref(),
            Some("data:image/png;base64,Zm9v")
        );
        assert_eq!(read(None).as_deref(), Some("data:image/png;base64,Zm9v"));
        let mut none_reads = 0;
        for _ in 0..2 {
            assert_eq!(
                cached_icon("com.example.no-icon", || {
                    none_reads += 1;
                    None
                }),
                None
            );
        }
        assert_eq!((reads, none_reads), (1, 1));
    }

    #[test]
    fn a_failed_read_does_not_stop_a_later_lookup_by_id() {
        let key = "com.example.failed-first";
        assert_eq!(cached_icon(key, || None), None);
        assert_eq!(found_icon(key, || None), None);
        let icon = found_icon(key, || Some((PNG, b"foo".to_vec())));
        assert_eq!(icon.as_deref(), Some("data:image/png;base64,Zm9v"));
        assert_eq!(cached_icon(key, || None), icon);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn finds_a_bundle_by_scanning_when_launch_services_does_not_know_it() {
        let path = crate::workspace::bundle_path("com.apple.calculator");
        assert_eq!(path.as_deref(), Some("/System/Applications/Calculator.app"));
        assert_eq!(
            crate::workspace::bundle_path("app.nimble.no-such-app"),
            None
        );
    }

    #[test]
    fn finds_a_desktop_entry_icon_by_name_or_path_and_skips_other_files() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        fs::create_dir_all(root.join("icons/hicolor/scalable/apps")).unwrap();
        fs::create_dir_all(root.join("pixmaps")).unwrap();
        fs::write(
            root.join("icons/hicolor/scalable/apps/editor.svg"),
            "<svg/>",
        )
        .unwrap();
        fs::write(root.join("pixmaps/editor.png"), "png").unwrap();
        fs::write(root.join("pixmaps/old.png"), "old").unwrap();
        fs::write(root.join("secret.txt"), "no").unwrap();
        let folders = [root.to_path_buf()];
        assert_eq!(
            icon_file("editor", &folders),
            Some((SVG, b"<svg/>".to_vec()))
        );
        assert_eq!(icon_file("old.png", &folders), Some((PNG, b"old".to_vec())));
        let direct = root.join("pixmaps/editor.png");
        assert_eq!(
            icon_file(direct.to_str().unwrap(), &[]),
            Some((PNG, b"png".to_vec()))
        );
        let text = root.join("secret.txt");
        assert_eq!(icon_file(text.to_str().unwrap(), &folders), None);
        assert_eq!(icon_file("../pixmaps/old", &folders), None);
    }

    #[test]
    fn writes_an_ico_with_straight_alpha() {
        let mut pixels = vec![0; 32 * 32 * 4];
        pixels[..4].copy_from_slice(&[64, 32, 0, 128]);
        let file = ico(32, &pixels);
        assert_eq!(file.len(), 22 + 40 + 32 * 32 * 4 + 32 * 4);
        assert_eq!(&file[62..66], &[127, 63, 0, 128]);
        assert_eq!(&file[66..70], &[0, 0, 0, 0]);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn reads_an_installed_app_icon_by_bundle_id() {
        let bundle = |id: &str| AppId::BundleId { id: id.into() };
        assert!(
            of(&bundle("com.apple.finder")).is_some_and(|icon| icon.starts_with("data:image/png"))
        );
        assert_eq!(of(&bundle("app.nimble.no-such-app")), None);
    }
}
