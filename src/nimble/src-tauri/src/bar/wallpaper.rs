//! Theme wallpapers. The frontend draws each wallpaper at a display's size;
//! this module keeps the images in Nimble's data folder, sets one as the
//! desktop picture on systems Nimble knows how to, and saves a copy where the
//! user chooses. Nothing here touches the network.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};

const FOLDER: &str = "wallpapers";
const FILE_HEADER: &str = "x-nimble-wallpaper";

/// The systems whose desktop picture Nimble can set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Desktop {
    MacOs,
    Windows,
    Gnome,
    Kde,
    Sway,
    Hyprland,
    Other,
}

impl Desktop {
    pub fn can_set(self) -> bool {
        self != Desktop::Other
    }

    /// Sway and Hyprland forget a wallpaper set at run time when the session
    /// restarts, and Nimble leaves their config files alone.
    pub fn until_restart(self) -> bool {
        matches!(self, Desktop::Sway | Desktop::Hyprland)
    }
}

/// Picks the desktop from the operating system, which session variables are
/// set and `XDG_CURRENT_DESKTOP`.
pub fn desktop_from(os: &str, set: impl Fn(&str) -> bool, desktop: Option<&str>) -> Desktop {
    match os {
        "macos" => return Desktop::MacOs,
        "windows" => return Desktop::Windows,
        "linux" => {}
        _ => return Desktop::Other,
    }
    let names = desktop.unwrap_or_default().to_ascii_lowercase();
    if set("HYPRLAND_INSTANCE_SIGNATURE") || names.contains("hyprland") {
        Desktop::Hyprland
    } else if set("SWAYSOCK") || names.contains("sway") {
        Desktop::Sway
    } else if names.contains("kde") {
        Desktop::Kde
    } else if names.contains("gnome") {
        Desktop::Gnome
    } else {
        Desktop::Other
    }
}

fn desktop() -> Desktop {
    let names = std::env::var("XDG_CURRENT_DESKTOP").ok();
    desktop_from(
        std::env::consts::OS,
        |name| std::env::var_os(name).is_some(),
        names.as_deref(),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct DisplaySize {
    /// Pixels, not points.
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperTargets {
    /// Use wallpaper works here; otherwise only Save image is offered.
    pub can_set: bool,
    /// The wallpaper Nimble sets lasts only until the session restarts, so
    /// Save image is offered beside Use wallpaper.
    pub until_restart: bool,
    /// Each connected display's size, largest first, without repeats.
    pub displays: Vec<DisplaySize>,
}

pub fn targets(desktop: Desktop, sizes: impl IntoIterator<Item = (u32, u32)>) -> WallpaperTargets {
    let mut displays: Vec<DisplaySize> = sizes
        .into_iter()
        .filter(|&(width, height)| width > 0 && height > 0)
        .map(|(width, height)| DisplaySize { width, height })
        .collect();
    displays.sort_by_key(|size| std::cmp::Reverse(u64::from(size.width) * u64::from(size.height)));
    displays.dedup();
    WallpaperTargets {
        can_set: desktop.can_set(),
        until_restart: desktop.until_restart(),
        displays,
    }
}

/// A wallpaper file name: the wallpaper's ID and its size, such as
/// `ember-dusk-3024x1964`. Anything else is refused, so the frontend can only
/// write inside the wallpapers folder.
pub fn valid_name(name: &str) -> bool {
    let Some((id, size)) = name.rsplit_once('-') else {
        return false;
    };
    !id.is_empty()
        && name.len() <= 80
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && size_of(size).is_some()
}

fn size_of(size: &str) -> Option<(u32, u32)> {
    let (width, height) = size.split_once('x')?;
    let width: u32 = width.parse().ok()?;
    let height: u32 = height.parse().ok()?;
    (width > 0 && height > 0 && width <= 16_384 && height <= 16_384).then_some((width, height))
}

/// The size a wallpaper image was drawn at, from its file name.
pub fn image_size(path: &Path) -> Option<(u32, u32)> {
    let stem = path.file_stem()?.to_str()?;
    size_of(stem.rsplit_once('-')?.1)
}

/// The image for a display of this size: the one drawn for it, or else the
/// largest, which the system scales to fill. Only macOS sets a picture per
/// display.
#[cfg(any(target_os = "macos", test))]
pub fn image_for(images: &[PathBuf], size: (u32, u32)) -> Option<&PathBuf> {
    images
        .iter()
        .find(|path| image_size(path) == Some(size))
        .or_else(|| largest(images))
}

pub fn largest(images: &[PathBuf]) -> Option<&PathBuf> {
    images.iter().max_by_key(|path| {
        image_size(path).map_or(0, |(width, height)| u64::from(width) * u64::from(height))
    })
}

fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for byte in path.to_string_lossy().bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => {
                uri.push(byte as char)
            }
            _ => uri.push_str(&format!("%{byte:02X}")),
        }
    }
    uri
}

/// The commands that set the desktop picture on a Linux desktop. One image
/// covers every display; each system scales it to fill.
pub fn linux_commands(desktop: Desktop, image: &Path) -> Vec<Vec<String>> {
    let path = image.to_string_lossy().into_owned();
    let words = |list: &[&str]| {
        list.iter()
            .map(|word| (*word).to_owned())
            .collect::<Vec<_>>()
    };
    match desktop {
        Desktop::Gnome => {
            let uri = file_uri(image);
            vec![
                words(&[
                    "gsettings",
                    "set",
                    "org.gnome.desktop.background",
                    "picture-uri",
                    &uri,
                ]),
                words(&[
                    "gsettings",
                    "set",
                    "org.gnome.desktop.background",
                    "picture-uri-dark",
                    &uri,
                ]),
                words(&[
                    "gsettings",
                    "set",
                    "org.gnome.desktop.background",
                    "picture-options",
                    "zoom",
                ]),
            ]
        }
        Desktop::Kde => vec![words(&["plasma-apply-wallpaperimage", &path])],
        Desktop::Sway => vec![words(&["swaymsg", "output", "*", "bg", &path, "fill"])],
        Desktop::Hyprland => vec![
            words(&["hyprctl", "hyprpaper", "preload", &path]),
            words(&["hyprctl", "hyprpaper", "wallpaper", &format!(",{path}")]),
        ],
        Desktop::MacOs | Desktop::Windows | Desktop::Other => Vec::new(),
    }
}

/// The commands that tidy up once the picture is set: hyprpaper keeps every
/// image it has loaded in memory, so the ones no display shows any more are
/// unloaded. They are best effort, as an older hyprpaper may not know them.
pub fn linux_tidy_commands(desktop: Desktop) -> Vec<Vec<String>> {
    match desktop {
        Desktop::Hyprland => vec![
            ["hyprctl", "hyprpaper", "unload", "unused"]
                .iter()
                .map(|word| (*word).to_owned())
                .collect(),
        ],
        _ => Vec::new(),
    }
}

/// Runs each command in turn and stops at the first that fails, with what it
/// printed.
pub fn run_all(commands: &[Vec<String>]) -> Result<(), String> {
    for command in commands {
        let Some((program, args)) = command.split_first() else {
            continue;
        };
        let output = std::process::Command::new(program)
            .args(args)
            .output()
            .map_err(|error| format!("Couldn’t run {program}: {error}"))?;
        // hyprctl reports a failure on stdout with a zero exit code.
        let said = String::from_utf8_lossy(&output.stdout);
        if !output.status.success()
            || (program == "hyprctl" && said.trim_start().starts_with("error"))
        {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let reason = [stderr.trim(), said.trim()]
                .into_iter()
                .find(|text| !text.is_empty());
            return Err(match reason {
                Some(reason) => format!("{program} failed: {reason}"),
                None => format!("{program} failed"),
            });
        }
    }
    Ok(())
}

fn folder<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|dir| dir.join(FOLDER))
        .map_err(|error| error.to_string())
}

/// A path the frontend sent back, accepted only when it names a wallpaper
/// image Nimble wrote.
pub fn ours(folder: &Path, path: &str) -> Option<PathBuf> {
    let path = PathBuf::from(path);
    let name = path.file_name()?.to_str()?;
    let stem = name.strip_suffix(".png")?;
    (path.parent()? == folder && valid_name(stem)).then(|| folder.join(name))
}

#[tauri::command]
pub fn theme_wallpaper_targets<R: Runtime>(app: AppHandle<R>) -> WallpaperTargets {
    let sizes = app
        .available_monitors()
        .unwrap_or_default()
        .into_iter()
        .map(|monitor| (monitor.size().width, monitor.size().height));
    targets(desktop(), sizes)
}

/// Keeps a PNG the frontend drew. The body is the image; the header names it.
/// An image can be tens of megabytes, so it is written off the main thread.
#[tauri::command]
pub async fn theme_wallpaper_write<R: Runtime>(
    app: AppHandle<R>,
    request: tauri::ipc::Request<'_>,
) -> Result<String, String> {
    let name = request
        .headers()
        .get(FILE_HEADER)
        .and_then(|value| value.to_str().ok())
        .filter(|name| valid_name(name))
        .ok_or("That isn’t a wallpaper name")?
        .to_owned();
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("The wallpaper image is missing".into());
    };
    if !bytes.starts_with(b"\x89PNG") {
        return Err("The wallpaper image isn’t a PNG".into());
    }
    let dir = folder(&app)?;
    let bytes = bytes.clone();
    tauri::async_runtime::spawn_blocking(move || keep(&dir, &name, &bytes))
        .await
        .map_err(|error| error.to_string())?
}

/// Writes a wallpaper image into the folder and returns its path.
pub fn keep(dir: &Path, name: &str, png: &[u8]) -> Result<String, String> {
    std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    let path = dir.join(format!("{name}.png"));
    std::fs::write(&path, png).map_err(|error| error.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}

/// Sets the images as the desktop picture on every display.
#[tauri::command]
pub async fn theme_wallpaper_use<R: Runtime>(
    app: AppHandle<R>,
    paths: Vec<String>,
) -> Result<(), String> {
    let dir = folder(&app)?;
    let images: Vec<PathBuf> = paths.iter().filter_map(|path| ours(&dir, path)).collect();
    if images.is_empty() {
        return Err("There’s no wallpaper image to set".into());
    }
    let desktop = desktop();
    match desktop {
        Desktop::MacOs => set_macos(&app, images).await,
        Desktop::Windows => set_windows(images),
        Desktop::Other => Err("Nimble can’t set the wallpaper on this desktop".into()),
        _ => {
            let image = largest(&images).cloned().unwrap_or_default();
            tauri::async_runtime::spawn_blocking(move || {
                run_all(&linux_commands(desktop, &image))?;
                // The picture is set; a failed tidy-up changes nothing the user sees.
                let _ = run_all(&linux_tidy_commands(desktop));
                Ok(())
            })
            .await
            .map_err(|error| error.to_string())?
        }
    }
}

#[cfg(target_os = "macos")]
async fn set_macos<R: Runtime>(app: &AppHandle<R>, images: Vec<PathBuf>) -> Result<(), String> {
    let (tx, rx) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(macos::set(&images));
    })
    .map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || rx.recv().map_err(|error| error.to_string())?)
        .await
        .map_err(|error| error.to_string())?
}

#[cfg(not(target_os = "macos"))]
async fn set_macos<R: Runtime>(_: &AppHandle<R>, _: Vec<PathBuf>) -> Result<(), String> {
    Err("Nimble can’t set the wallpaper on this desktop".into())
}

#[cfg(target_os = "macos")]
mod macos {
    use std::path::PathBuf;

    use objc2::MainThreadMarker;
    use objc2::rc::autoreleasepool;
    use objc2_app_kit::{NSScreen, NSWorkspace};
    use objc2_foundation::{NSDictionary, NSString, NSURL};

    /// Sets each screen's picture to the image drawn for its pixel size.
    pub(super) fn set(images: &[PathBuf]) -> Result<(), String> {
        let mtm = MainThreadMarker::new().ok_or("Not on the main thread")?;
        autoreleasepool(|_| {
            let workspace = NSWorkspace::sharedWorkspace();
            let options = NSDictionary::new();
            for screen in NSScreen::screens(mtm).iter() {
                let frame = screen.frame();
                let scale = screen.backingScaleFactor();
                let size = (
                    (frame.size.width * scale).round() as u32,
                    (frame.size.height * scale).round() as u32,
                );
                let Some(image) = super::image_for(images, size) else {
                    continue;
                };
                let url = NSURL::fileURLWithPath(&NSString::from_str(&image.to_string_lossy()));
                // SAFETY: an empty options dictionary is a valid argument.
                unsafe {
                    workspace.setDesktopImageURL_forScreen_options_error(&url, &screen, &options)
                }
                .map_err(|error| error.localizedDescription().to_string())?;
            }
            Ok(())
        })
    }
}

#[cfg(target_os = "windows")]
fn set_windows(images: Vec<PathBuf>) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_SETDESKWALLPAPER, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW,
    };
    let image = largest(&images).ok_or("There’s no wallpaper image to set")?;
    let mut wide: Vec<u16> = image.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: `wide` is a NUL-terminated path that outlives the call.
    unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(wide.as_mut_ptr().cast()),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    }
    .map_err(|error| error.message())
}

#[cfg(not(target_os = "windows"))]
fn set_windows(_: Vec<PathBuf>) -> Result<(), String> {
    Err("Nimble can’t set the wallpaper on this desktop".into())
}

/// The file name Save image suggests: the wallpaper's name and its size.
pub fn save_name(name: &str, path: &Path) -> String {
    let name: String = name
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();
    let name = if name.trim().is_empty() {
        "Wallpaper"
    } else {
        name.trim()
    };
    match image_size(path) {
        Some((width, height)) => format!("{name} {width}x{height}.png"),
        None => format!("{name}.png"),
    }
}

/// Asks where to save a copy of a wallpaper image; `None` when the user
/// cancels.
#[tauri::command]
pub async fn theme_wallpaper_save<R: Runtime>(
    app: AppHandle<R>,
    path: String,
    name: String,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let image = ours(&folder(&app)?, &path).ok_or("That isn’t a wallpaper image")?;
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Save wallpaper")
        .set_file_name(save_name(&name, &image))
        .add_filter("PNG image", &["png"]);
    if let Ok(pictures) = app.path().picture_dir() {
        dialog = dialog.set_directory(pictures);
    }
    let picked = tauri::async_runtime::spawn_blocking(move || dialog.blocking_save_file())
        .await
        .map_err(|error| error.to_string())?;
    let Some(picked) = picked else {
        return Ok(None);
    };
    let target = picked.into_path().map_err(|error| error.to_string())?;
    std::fs::copy(&image, &target).map_err(|error| error.to_string())?;
    Ok(Some(target.to_string_lossy().into_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: &str) -> bool {
        false
    }

    #[test]
    fn picks_each_desktop_nimble_can_set() {
        assert_eq!(desktop_from("macos", none, None), Desktop::MacOs);
        assert_eq!(desktop_from("windows", none, None), Desktop::Windows);
        assert_eq!(
            desktop_from("linux", none, Some("ubuntu:GNOME")),
            Desktop::Gnome
        );
        assert_eq!(desktop_from("linux", none, Some("KDE")), Desktop::Kde);
        assert_eq!(
            desktop_from("linux", |n| n == "SWAYSOCK", None),
            Desktop::Sway
        );
        assert_eq!(
            desktop_from(
                "linux",
                |n| n == "HYPRLAND_INSTANCE_SIGNATURE",
                Some("GNOME")
            ),
            Desktop::Hyprland
        );
        assert_eq!(desktop_from("linux", none, Some("XFCE")), Desktop::Other);
        assert_eq!(desktop_from("freebsd", none, Some("GNOME")), Desktop::Other);
        assert!(!Desktop::Other.can_set());
        assert!(Desktop::Sway.can_set());
        assert!(Desktop::Sway.until_restart() && Desktop::Hyprland.until_restart());
        assert!(!Desktop::Gnome.until_restart() && !Desktop::MacOs.until_restart());
    }

    #[test]
    fn lists_each_display_size_once_largest_first() {
        let found = targets(
            Desktop::Hyprland,
            [(1440, 900), (3024, 1964), (1440, 900), (0, 0)],
        );
        assert!(found.can_set && found.until_restart);
        assert_eq!(
            found.displays,
            [
                DisplaySize {
                    width: 3024,
                    height: 1964
                },
                DisplaySize {
                    width: 1440,
                    height: 900
                }
            ]
        );
        assert!(found.can_set);
    }

    #[test]
    fn accepts_only_wallpaper_names() {
        assert!(valid_name("ember-dusk-3024x1964"));
        assert!(valid_name("monolith-obsidian-1440x900"));
        for bad in [
            "../evil-10x10",
            "ember-dusk",
            "Ember-10x10",
            "ember-0x10",
            "-10x10",
            "ember-dusk-10x10.png",
            "a/b-10x10",
        ] {
            assert!(!valid_name(bad), "{bad}");
        }
    }

    #[test]
    fn takes_back_only_images_in_the_wallpapers_folder() {
        let dir = Path::new("/data/wallpapers");
        assert_eq!(
            ours(dir, "/data/wallpapers/ember-dusk-10x10.png"),
            Some(dir.join("ember-dusk-10x10.png"))
        );
        assert_eq!(ours(dir, "/data/other/ember-dusk-10x10.png"), None);
        assert_eq!(ours(dir, "/data/wallpapers/notes.txt"), None);
        assert_eq!(ours(dir, "/data/wallpapers/../ember-dusk-10x10.png"), None);
    }

    #[test]
    fn gives_each_display_the_image_drawn_for_it() {
        let images = vec![
            PathBuf::from("/w/ember-dusk-1440x900.png"),
            PathBuf::from("/w/ember-dusk-3024x1964.png"),
        ];
        assert_eq!(image_for(&images, (1440, 900)), Some(&images[0]));
        assert_eq!(
            image_for(&images, (2560, 1440)),
            Some(&images[1]),
            "falls back to the largest"
        );
        assert_eq!(largest(&images), Some(&images[1]));
        assert_eq!(image_for(&[], (1, 1)), None);
    }

    fn joined(desktop: Desktop) -> Vec<String> {
        linux_commands(
            desktop,
            Path::new("/home/a b/wallpapers/ember-dusk-10x10.png"),
        )
        .into_iter()
        .map(|command| command.join(" "))
        .collect()
    }

    #[test]
    fn sets_the_picture_on_gnome_for_both_appearances() {
        let uri = "file:///home/a%20b/wallpapers/ember-dusk-10x10.png";
        assert_eq!(
            joined(Desktop::Gnome),
            [
                format!("gsettings set org.gnome.desktop.background picture-uri {uri}"),
                format!("gsettings set org.gnome.desktop.background picture-uri-dark {uri}"),
                "gsettings set org.gnome.desktop.background picture-options zoom".to_owned(),
            ]
        );
    }

    #[test]
    fn sets_the_picture_on_kde_sway_and_hyprland() {
        let path = "/home/a b/wallpapers/ember-dusk-10x10.png";
        assert_eq!(
            joined(Desktop::Kde),
            [format!("plasma-apply-wallpaperimage {path}")]
        );
        assert_eq!(
            joined(Desktop::Sway),
            [format!("swaymsg output * bg {path} fill")]
        );
        assert_eq!(
            joined(Desktop::Hyprland),
            [
                format!("hyprctl hyprpaper preload {path}"),
                format!("hyprctl hyprpaper wallpaper ,{path}")
            ]
        );
        assert!(joined(Desktop::Other).is_empty());
        assert!(joined(Desktop::MacOs).is_empty());
    }

    #[test]
    fn unloads_the_images_hyprpaper_no_longer_shows() {
        let tidy = |desktop| {
            linux_tidy_commands(desktop)
                .into_iter()
                .map(|command| command.join(" "))
                .collect::<Vec<_>>()
        };
        assert_eq!(tidy(Desktop::Hyprland), ["hyprctl hyprpaper unload unused"]);
        assert!(tidy(Desktop::Sway).is_empty());
        assert!(tidy(Desktop::Gnome).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn reports_the_first_command_that_fails() {
        assert_eq!(run_all(&[vec!["true".into()]]), Ok(()));
        let failed = run_all(&[vec![
            "sh".into(),
            "-c".into(),
            "echo nope >&2; exit 1".into(),
        ]]);
        assert_eq!(failed, Err("sh failed: nope".into()));
        let missing = run_all(&[vec!["nimble-no-such-program".into()]]).unwrap_err();
        assert!(
            missing.starts_with("Couldn’t run nimble-no-such-program"),
            "{missing}"
        );
    }

    #[test]
    fn keeps_each_image_in_the_wallpapers_folder() {
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path().join("wallpapers");
        let path = keep(&dir, "ember-dusk-10x10", b"\x89PNG").unwrap();
        assert_eq!(PathBuf::from(&path), dir.join("ember-dusk-10x10.png"));
        assert_eq!(std::fs::read(&path).unwrap(), b"\x89PNG");
    }

    #[test]
    fn suggests_the_name_and_size_when_saving() {
        let path = Path::new("/w/ember-dusk-3024x1964.png");
        assert_eq!(save_name("Dusk dunes", path), "Dusk dunes 3024x1964.png");
        assert_eq!(save_name("a/b", Path::new("/w/x.png")), "ab.png");
        assert_eq!(save_name("  ", Path::new("/w/x.png")), "Wallpaper.png");
    }
}
