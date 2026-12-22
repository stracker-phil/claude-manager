//! Dates and times as the owner reads them, written by macOS (Burrow's `dates`) in the Mac's time zone.
//! The macOS region (System Settings → General → Language & Region) decides the order, the punctuation and the
//! clock; month names stay English like the rest of the app. Tests see one fixed form, month first on a 24-hour
//! clock, so their text does not depend on the machine's region.

use burrow_core::dates::DateLocale;
use chrono::{DateTime, Local};

/// `Nov 17, 2026, 14:05`: a moment that may lie in another year.
pub fn date_time(at: DateTime<Local>) -> String {
    format!("{}, {}", date(at), clock(at))
}

/// `Nov 17, 2026`: a day that may lie in another year.
pub fn date(at: DateTime<Local>) -> String {
    format(at, "yMMMd")
}

/// `Nov 17`: a day of the current year.
pub fn day(at: DateTime<Local>) -> String {
    format(at, "MMMd")
}

/// `14:05`, or `2:05 PM` where the region uses a 12-hour clock.
pub fn clock(at: DateTime<Local>) -> String {
    format(at, "jmm")
}

/// `at` in the form the ICU `template` takes in the owner's region.
fn format(at: DateTime<Local>, template: &str) -> String {
    let locale = if cfg!(any(test, feature = "test-util")) {
        DateLocale::named("en_US@hours=h23")
    } else {
        DateLocale::english_in_system_region()
    };
    locale.format(at.naive_local(), template)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn morning() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 11, 7, 9, 5, 0).unwrap()
    }

    fn afternoon() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 3, 21, 14, 30, 0).unwrap()
    }

    #[test]
    fn a_date_time_is_month_first_with_the_year_and_a_24_hour_clock() {
        assert_eq!(date_time(morning()), "Nov 7, 2026, 09:05");
        assert_eq!(date_time(afternoon()), "Mar 21, 2026, 14:30");
    }

    #[test]
    fn a_date_names_the_month_and_the_year_without_a_padded_day() {
        assert_eq!(date(morning()), "Nov 7, 2026");
        assert_eq!(date(afternoon()), "Mar 21, 2026");
    }

    #[test]
    fn a_day_names_the_month_without_a_year() {
        assert_eq!(day(morning()), "Nov 7");
        assert_eq!(day(afternoon()), "Mar 21");
    }

    #[test]
    fn a_clock_is_24_hour_with_a_padded_hour() {
        assert_eq!(clock(morning()), "09:05");
        assert_eq!(clock(afternoon()), "14:30");
    }
}
