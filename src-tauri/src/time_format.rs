//! Dates and times as the owner reads them, written by the platform (`NSDateFormatter`) in the Mac's time zone.
//! The macOS region (System Settings → General → Language & Region) decides the order, the punctuation and the
//! clock; month names stay English like the rest of the app. Tests and other platforms see one fixed form,
//! month first on a 24-hour clock, so their text does not depend on the machine's region.

use chrono::{DateTime, Local};

/// `Nov 17, 2026, 14:05`: a moment that may lie in another year.
pub fn date_time(at: DateTime<Local>) -> String {
    format!("{}, {}", date(at), clock(at))
}

/// `Nov 17, 2026`: a day that may lie in another year.
pub fn date(at: DateTime<Local>) -> String {
    format(at, "yMMMd", "%b %-d, %Y")
}

/// `Nov 17`: a day of the current year.
pub fn day(at: DateTime<Local>) -> String {
    format(at, "MMMd", "%b %-d")
}

/// `14:05`, or `2:05 PM` where the region uses a 12-hour clock.
pub fn clock(at: DateTime<Local>) -> String {
    format(at, "jmm", "%H:%M")
}

/// The locale that writes English in the region of `identifier`: `de_AT@hours=h23` → `en_AT@hours=h23`, so the
/// region's order and clock (and the owner's 24-hour choice) stay while the names are English.
pub fn english_in(identifier: &str) -> String {
    match identifier.split_once('_') {
        Some((_, region)) => format!("en_{region}"),
        None => "en".into(),
    }
}

/// The region's form for the ICU `template`.
#[cfg(all(target_os = "macos", not(any(test, feature = "test-util"))))]
fn format(at: DateTime<Local>, template: &str, _fixed: &str) -> String {
    use objc2_foundation::{NSDate, NSDateFormatter, NSLocale, NSString};
    objc2::rc::autoreleasepool(|_| {
        let region = NSLocale::currentLocale().localeIdentifier().to_string();
        let locale =
            NSLocale::localeWithLocaleIdentifier(&NSString::from_str(&english_in(&region)));
        let formatter = NSDateFormatter::new();
        formatter.setLocale(Some(&locale));
        formatter.setLocalizedDateFormatFromTemplate(&NSString::from_str(template));
        let seconds = at.timestamp_millis() as f64 / 1000.0;
        formatter
            .stringFromDate(&NSDate::dateWithTimeIntervalSince1970(seconds))
            .to_string()
    })
}

/// The fixed chrono pattern `fixed`.
#[cfg(not(all(target_os = "macos", not(any(test, feature = "test-util")))))]
fn format(at: DateTime<Local>, _template: &str, fixed: &str) -> String {
    at.format(fixed).to_string()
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

    #[test]
    fn english_in_keeps_the_region_and_its_options() {
        for (identifier, expected) in [
            ("de_AT", "en_AT"),
            ("de_AT@hours=h23", "en_AT@hours=h23"),
            (
                "fr_CH@calendar=gregorian;hours=h12",
                "en_CH@calendar=gregorian;hours=h12",
            ),
            ("en_US", "en_US"),
        ] {
            assert_eq!(english_in(identifier), expected, "{identifier}");
        }
    }

    #[test]
    fn english_in_drops_a_script_in_the_language() {
        assert_eq!(english_in("zh-Hans_CN"), "en_CN");
    }

    #[test]
    fn english_in_falls_back_to_plain_english_without_a_region() {
        for identifier in ["de", "en", "zh-Hans", ""] {
            assert_eq!(english_in(identifier), "en", "{identifier:?}");
        }
    }
}
