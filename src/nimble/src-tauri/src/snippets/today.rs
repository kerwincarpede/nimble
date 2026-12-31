pub fn today() -> String {
    local().map_or_else(
        || super::text::TODAY.to_owned(),
        |(year, month, day)| format!("{year:04}-{month:02}-{day:02}"),
    )
}

#[cfg(unix)]
fn local() -> Option<(i32, i32, i32)> {
    unsafe extern "C" {
        fn tzset();
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    let now = libc::time_t::try_from(now.as_secs()).ok()?;
    let mut local: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { tzset() };
    if unsafe { libc::localtime_r(&raw const now, &raw mut local) }.is_null() {
        return None;
    }
    Some((local.tm_year + 1900, local.tm_mon + 1, local.tm_mday))
}

#[cfg(windows)]
fn local() -> Option<(i32, i32, i32)> {
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    Some((now.wYear.into(), now.wMonth.into(), now.wDay.into()))
}

#[cfg(not(any(unix, windows)))]
fn local() -> Option<(i32, i32, i32)> {
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn today_is_the_date_on_the_computer_s_own_clock() {
        let today = super::today;
        #[cfg(unix)]
        {
            let date = || {
                let output = std::process::Command::new("date")
                    .arg("+%Y-%m-%d")
                    .output()
                    .unwrap();
                String::from_utf8(output.stdout).unwrap().trim().to_owned()
            };
            let (before, found, after) = (date(), today(), date());
            assert!([before, after].contains(&found), "{found}");
        }
        let found = today();
        let parts: Vec<usize> = found.split('-').map(str::len).collect();
        assert_eq!(parts, [4, 2, 2], "{found}");
    }
}
