const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
}

impl Moment {
    pub fn date(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    pub fn long_date(self) -> String {
        let month = MONTHS
            .get(usize::from(self.month).wrapping_sub(1))
            .copied()
            .unwrap_or_default();
        format!("{} {month} {}", self.day, self.year)
    }

    pub fn time(self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }
}

#[cfg(unix)]
pub fn now() -> Option<Moment> {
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
    Some(Moment {
        year: local.tm_year + 1900,
        month: u8::try_from(local.tm_mon + 1).ok()?,
        day: u8::try_from(local.tm_mday).ok()?,
        hour: u8::try_from(local.tm_hour).ok()?,
        minute: u8::try_from(local.tm_min).ok()?,
    })
}

#[cfg(windows)]
pub fn now() -> Option<Moment> {
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    Some(Moment {
        year: now.wYear.into(),
        month: u8::try_from(now.wMonth).ok()?,
        day: u8::try_from(now.wDay).ok()?,
        hour: u8::try_from(now.wHour).ok()?,
        minute: u8::try_from(now.wMinute).ok()?,
    })
}

#[cfg(not(any(unix, windows)))]
pub fn now() -> Option<Moment> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_is_written_in_each_form() {
        let moment = Moment {
            year: 2026,
            month: 12,
            day: 31,
            hour: 14,
            minute: 5,
        };
        assert_eq!(moment.date(), "2026-12-31");
        assert_eq!(moment.long_date(), "31 December 2026");
        assert_eq!(moment.time(), "14:05");
        let early = Moment {
            month: 1,
            day: 2,
            hour: 0,
            ..moment
        };
        assert_eq!(early.long_date(), "2 January 2026");
        assert_eq!(early.time(), "00:05");
    }

    #[cfg(unix)]
    #[test]
    fn now_is_what_the_computer_s_own_clock_says() {
        let clock = || {
            let output = std::process::Command::new("date")
                .arg("+%Y-%m-%d %H:%M")
                .output()
                .unwrap();
            String::from_utf8(output.stdout).unwrap().trim().to_owned()
        };
        let before = clock();
        let found = now().unwrap();
        let after = clock();
        let found = format!("{} {}", found.date(), found.time());
        assert!([before, after].contains(&found), "{found}");
    }
}
