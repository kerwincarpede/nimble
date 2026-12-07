use windows::{
    Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        Globalization::{
            GetLocaleInfoEx, GetTimeFormatEx, LOCALE_IFIRSTDAYOFWEEK, LOCALE_SSHORTTIME,
            TIME_FORMAT_FLAGS,
        },
        System::Time::{
            FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime,
        },
    },
    core::{HSTRING, PCWSTR},
};

use super::super::reading_types::Clock;

const TICKS_PER_SECOND: i64 = 10_000_000;
const UNIX_EPOCH_SECONDS: i64 = 11_644_473_600;
const USER_LOCALE: PCWSTR = PCWSTR::null();

pub(in crate::bar::device) fn read(minute: i64) -> Option<Clock> {
    let local = local_time(minute)?;
    let format = HSTRING::from(locale_text(LOCALE_SSHORTTIME)?);
    Some(Clock {
        time: format_time(USER_LOCALE, &local, &format)?,
        minute_ms: minute * 1000,
        offset_seconds: i32::try_from(unix_seconds(&local)? - minute).ok()?,
        first_weekday: first_weekday(&locale_text(LOCALE_IFIRSTDAYOFWEEK)?),
    })
}

fn local_time(minute: i64) -> Option<SYSTEMTIME> {
    let ticks = ((minute + UNIX_EPOCH_SECONDS) * TICKS_PER_SECOND) as u64;
    let file_time = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut universal = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    unsafe {
        FileTimeToSystemTime(&file_time, &mut universal).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &universal, &mut local).ok()?;
    }
    Some(local)
}

fn unix_seconds(time: &SYSTEMTIME) -> Option<i64> {
    let mut file_time = FILETIME::default();
    unsafe { SystemTimeToFileTime(time, &mut file_time) }.ok()?;
    let ticks = (u64::from(file_time.dwHighDateTime) << 32) | u64::from(file_time.dwLowDateTime);
    Some(ticks as i64 / TICKS_PER_SECOND - UNIX_EPOCH_SECONDS)
}

fn format_time(locale: PCWSTR, time: &SYSTEMTIME, format: &HSTRING) -> Option<String> {
    let mut buffer = [0_u16; 128];
    let length = unsafe {
        GetTimeFormatEx(
            locale,
            TIME_FORMAT_FLAGS(0),
            Some(time),
            format,
            Some(&mut buffer),
        )
    };
    text(&buffer, length)
}

fn locale_text(kind: u32) -> Option<String> {
    let mut buffer = [0_u16; 128];
    let length = unsafe { GetLocaleInfoEx(USER_LOCALE, kind, Some(&mut buffer)) };
    text(&buffer, length)
}

fn text(buffer: &[u16], length: i32) -> Option<String> {
    let length = usize::try_from(length).ok()?.checked_sub(1)?;
    Some(String::from_utf16_lossy(&buffer[..length]))
}

fn first_weekday(windows_day: &str) -> u8 {
    windows_day.parse::<u8>().map_or(1, |day| (day % 7 + 1) % 7)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_weekdays_from_sunday() {
        assert_eq!(first_weekday("0"), 1);
        assert_eq!(first_weekday("5"), 6);
        assert_eq!(first_weekday("6"), 0);
        assert_eq!(first_weekday(""), 1);
    }

    #[test]
    fn formats_12_and_24_hour_times() {
        let time = SYSTEMTIME {
            wYear: 2026,
            wMonth: 12,
            wDay: 7,
            wHour: 21,
            wMinute: 5,
            ..Default::default()
        };
        let locale = HSTRING::from("en-US");
        let shown = |format: &str| {
            format_time(PCWSTR(locale.as_ptr()), &time, &HSTRING::from(format)).unwrap()
        };
        assert_eq!(shown("HH:mm"), "21:05");
        assert_eq!(shown("h:mm tt"), "9:05 PM");
    }

    #[test]
    fn reads_the_minute_it_is_given() {
        let clock = read(1_800_000_000).unwrap();
        assert_eq!(clock.minute_ms, 1_800_000_000_000);
        assert!(!clock.time.is_empty());
        assert!(clock.offset_seconds.abs() <= 14 * 3600);
        assert!(clock.first_weekday < 7);
    }
}
