use std::ffi::{CStr, c_char};

use super::super::reading_types::Clock;

const WEEK_FIRST_DATE: libc::nl_item = 0x20066;
const FIRST_WEEKDAY: libc::nl_item = 0x20068;
const A_MONDAY: u32 = 19_971_201;

unsafe extern "C" {
    fn tzset();
}

pub(in crate::bar::device) fn read(minute: i64) -> Option<Clock> {
    unsafe { tzset() };
    let mut local: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&minute, &mut local) }.is_null() {
        return None;
    }
    let locale = Locale::named_or_c(c"")?;
    Some(Clock {
        time: locale.time(&local),
        minute_ms: minute * 1000,
        offset_seconds: local.tm_gmtoff as i32,
        first_weekday: locale.first_weekday(),
    })
}

struct Locale(libc::locale_t);

impl Locale {
    fn named_or_c(name: &CStr) -> Option<Self> {
        Self::named(name).or_else(|| Self::named(c"C"))
    }

    fn named(name: &CStr) -> Option<Self> {
        let locale = unsafe {
            libc::newlocale(
                libc::LC_TIME_MASK | libc::LC_CTYPE_MASK,
                name.as_ptr(),
                std::ptr::null_mut(),
            )
        };
        (!locale.is_null()).then(|| Self(locale))
    }

    fn item(&self, item: libc::nl_item) -> *mut c_char {
        unsafe { libc::nl_langinfo_l(item, self.0) }
    }

    fn format(&self, format: &CStr, time: &libc::tm) -> String {
        let mut text = [0_u8; 64];
        let length = unsafe {
            libc::strftime_l(
                text.as_mut_ptr().cast(),
                text.len(),
                format.as_ptr(),
                time,
                self.0,
            )
        };
        String::from_utf8_lossy(&text[..length]).into_owned()
    }

    fn time(&self, time: &libc::tm) -> String {
        let format = unsafe { CStr::from_ptr(self.item(libc::T_FMT)) };
        if uses_twelve_hours(&format.to_string_lossy()) && !self.format(c"%p", time).is_empty() {
            self.format(c"%-I:%M %p", time)
        } else {
            self.format(c"%H:%M", time)
        }
    }

    fn first_weekday(&self) -> u8 {
        let first_date = self.item(WEEK_FIRST_DATE) as usize as u32;
        let day = unsafe { *self.item(FIRST_WEEKDAY) } as u8;
        weekday(first_date, day)
    }
}

impl Drop for Locale {
    fn drop(&mut self) {
        unsafe { libc::freelocale(self.0) };
    }
}

fn uses_twelve_hours(format: &str) -> bool {
    ["%r", "%I", "%-I", "%l", "%OI"]
        .iter()
        .any(|hours| format.contains(hours))
}

fn weekday(first_date: u32, day: u8) -> u8 {
    (u8::from(first_date == A_MONDAY) + day.clamp(1, 7) - 1) % 7
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_c_locale_uses_24_hours_and_starts_on_sunday() {
        let locale = Locale::named(c"C").unwrap();
        let mut time: libc::tm = unsafe { std::mem::zeroed() };
        time.tm_hour = 21;
        time.tm_min = 5;
        assert_eq!(locale.time(&time), "21:05");
        assert_eq!(locale.format(c"%-I:%M %p", &time), "9:05 PM");
        assert_eq!(locale.first_weekday(), 0);
    }

    #[test]
    fn a_locale_that_is_not_installed_falls_back_to_the_c_locale() {
        assert!(Locale::named(c"xx_XX").is_none());
        let locale = Locale::named_or_c(c"xx_XX").unwrap();
        let mut time: libc::tm = unsafe { std::mem::zeroed() };
        time.tm_hour = 21;
        assert_eq!(locale.time(&time), "21:00");
        assert_eq!(locale.first_weekday(), 0);
    }

    #[test]
    fn tells_12_hour_locales_from_24_hour_ones() {
        for format in ["%r", "%I:%M:%S %p", "%l:%M:%S %P", "%OI:%OM:%OS %p"] {
            assert!(uses_twelve_hours(format), "{format}");
        }
        for format in ["%T", "%H:%M:%S", "%k:%M:%S"] {
            assert!(!uses_twelve_hours(format), "{format}");
        }
    }

    #[test]
    fn finds_the_first_weekday_from_either_glibc_week_start() {
        assert_eq!(weekday(19_971_130, 1), 0);
        assert_eq!(weekday(19_971_130, 2), 1);
        assert_eq!(weekday(19_971_130, 7), 6);
        assert_eq!(weekday(19_971_201, 1), 1);
        assert_eq!(weekday(19_971_201, 7), 0);
    }

    #[test]
    fn reads_the_minute_it_is_given() {
        let clock = read(1_800_000_000).unwrap();
        assert_eq!(clock.minute_ms, 1_800_000_000_000);
        assert!(!clock.time.is_empty());
        assert!(clock.first_weekday < 7);
    }
}
