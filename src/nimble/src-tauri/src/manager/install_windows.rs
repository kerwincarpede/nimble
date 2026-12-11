use std::env;

use windows::{
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, LPARAM, WIN32_ERROR, WPARAM},
        System::Registry::{
            HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_EXPAND_SZ,
            REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE, RegCloseKey, RegCreateKeyExW,
            RegQueryValueExW, RegSetValueExW,
        },
        UI::WindowsAndMessaging::{
            HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
        },
    },
    core::{PCWSTR, w},
};

use super::user_path;

const PATH: PCWSTR = w!("Path");

struct Environment(HKEY);

impl Drop for Environment {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

fn check(result: WIN32_ERROR) -> Result<(), String> {
    result
        .ok()
        .map_err(|error| format!("Could not update your PATH: {error}"))
}

impl Environment {
    fn open() -> Result<Self, String> {
        let mut key = HKEY::default();
        check(unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                w!("Environment"),
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_QUERY_VALUE | KEY_SET_VALUE,
                None,
                &mut key,
                None,
            )
        })?;
        Ok(Self(key))
    }

    fn path(&self) -> Result<(String, REG_VALUE_TYPE), String> {
        let mut size = 0;
        let found = unsafe { RegQueryValueExW(self.0, PATH, None, None, None, Some(&mut size)) };
        if found == ERROR_FILE_NOT_FOUND {
            return Ok((String::new(), REG_EXPAND_SZ));
        }
        check(found)?;
        let mut bytes = vec![0; size as usize];
        let mut kind = REG_VALUE_TYPE::default();
        check(unsafe {
            RegQueryValueExW(
                self.0,
                PATH,
                None,
                Some(&mut kind),
                Some(bytes.as_mut_ptr()),
                Some(&mut size),
            )
        })?;
        if kind != REG_SZ && kind != REG_EXPAND_SZ {
            return Err("Your PATH isn’t text, so Nimble left it alone.".into());
        }
        bytes.truncate(size as usize);
        let mut text: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        while text.last() == Some(&0) {
            text.pop();
        }
        let text = String::from_utf16(&text)
            .map_err(|_| "Your PATH can’t be read, so Nimble left it alone.")?;
        Ok((text, kind))
    }

    fn set_path(&self, path: &str, kind: REG_VALUE_TYPE) -> Result<(), String> {
        let bytes: Vec<u8> = path
            .encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect();
        check(unsafe { RegSetValueExW(self.0, PATH, None, kind, Some(&bytes)) })
    }
}

fn announce() {
    let _ = unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(w!("Environment").0 as isize),
            SMTO_ABORTIFHUNG,
            1_000,
            None,
        )
    };
}

pub(super) fn change(install: bool) -> Result<(), String> {
    let exe = env::current_exe().map_err(|error| error.to_string())?;
    let folder = exe
        .parent()
        .and_then(|folder| folder.to_str())
        .filter(|folder| !folder.contains([';', '%']))
        .ok_or("Nimble’s folder can’t be added to PATH.")?;
    let environment = Environment::open()?;
    let (path, kind) = environment.path()?;
    let changed = if install {
        user_path::add(&path, folder)
    } else {
        user_path::remove(&path, folder)
    };
    let added = install && changed.is_some();
    if let Some(path) = changed {
        environment.set_path(&path, kind)?;
        announce();
    }
    if install {
        println!("{}", user_path::installed(folder, added));
    }
    Ok(())
}
