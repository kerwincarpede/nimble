use std::time::{SystemTime, UNIX_EPOCH};

const DAY_SECONDS: i64 = 86_400;

pub(super) fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
        })
}

pub(super) fn day(seconds: i64) -> i64 {
    seconds.div_euclid(DAY_SECONDS)
}

pub(super) fn week(day: i64) -> i64 {
    const MONDAY_BEFORE_1970: i64 = 3;
    (day + MONDAY_BEFORE_1970).div_euclid(7)
}

pub(super) fn month(day: i64) -> (i64, i64) {
    const DAYS_TO_1970_FROM_MARCH_OF_YEAR_0: i64 = 719_468;
    const ERA_DAYS: i64 = 146_097;
    let shifted = day + DAYS_TO_1970_FROM_MARCH_OF_YEAR_0;
    let era = shifted.div_euclid(ERA_DAYS);
    let day_of_era = shifted.rem_euclid(ERA_DAYS);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let months_from_march = (5 * day_of_year + 2) / 153;
    let month = (months_from_march + 2) % 12 + 1;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month)
}

#[cfg(test)]
mod tests {
    use super::*;

    const THURSDAY_1_JANUARY_1970: i64 = 0;
    const TUESDAY_22_DECEMBER_2026: i64 = 20_809;

    #[test]
    fn weeks_start_on_monday() {
        assert_eq!(week(THURSDAY_1_JANUARY_1970), 0);
        assert_eq!(week(THURSDAY_1_JANUARY_1970 + 3), 0);
        assert_eq!(week(THURSDAY_1_JANUARY_1970 + 4), 1);
        let this_week = week(TUESDAY_22_DECEMBER_2026);
        assert_eq!(week(TUESDAY_22_DECEMBER_2026 - 1), this_week);
        assert_eq!(week(TUESDAY_22_DECEMBER_2026 - 2), this_week - 1);
        assert_eq!(week(TUESDAY_22_DECEMBER_2026 + 5), this_week);
        assert_eq!(week(TUESDAY_22_DECEMBER_2026 + 6), this_week + 1);
    }

    #[test]
    fn months_follow_the_calendar() {
        assert_eq!(month(THURSDAY_1_JANUARY_1970), (1970, 1));
        assert_eq!(month(TUESDAY_22_DECEMBER_2026), (2026, 12));
        assert_eq!(month(TUESDAY_22_DECEMBER_2026 + 9), (2026, 12));
        assert_eq!(month(TUESDAY_22_DECEMBER_2026 + 10), (2027, 1));
        let leap_day_2024 = 19_782;
        assert_eq!(month(leap_day_2024), (2024, 2));
        assert_eq!(month(leap_day_2024 + 1), (2024, 3));
    }

    #[test]
    fn days_change_at_midnight_utc() {
        assert_eq!(day(DAY_SECONDS - 1), 0);
        assert_eq!(day(DAY_SECONDS), 1);
    }
}
