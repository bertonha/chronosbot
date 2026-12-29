use jiff::civil::Time;
use jiff::tz::{AmbiguousOffset, TimeZone};
use jiff::{Timestamp, ZonedDateTime};

use crate::error::BotError;

pub fn parse_tz(text: &str) -> Result<TimeZone, BotError> {
    let lowercase = text.to_lowercase();
    let name = match lowercase.as_str() {
        "edt" | "est" => "EST5EDT",
        "cdt" | "cst" => "CST6CDT",
        "mdt" | "mst" => "MST7MDT",
        "pdt" | "pst" => "PST8PDT",
        "ist" | "irlanda" | "ireland" => "Europe/Dublin",
        "europe" | "eu" => "CET",
        "madrid" | "barcelona" | "spain" | "es" => "Europe/Madrid",
        "brazil" | "brasil" | "brt" | "br" => "America/Sao_Paulo",
        "netherlands" | "amsterdam" | "nl" => "Europe/Amsterdam",
        "romania" | "romenia" | "ro" => "Europe/Bucharest",
        _ => text,
    };
    TimeZone::get(name)
        .ok()
        // "Etc/Unknown" resolves to a nameless time zone.
        .filter(|tz| tz.iana_name().is_some())
        .ok_or_else(|| BotError::InvalidTimezone(text.to_string()))
}

pub fn format_time(time: &ZonedDateTime) -> String {
    time.strftime("%H:%M").to_string()
}

pub fn format_time_with_timezone(time: &ZonedDateTime) -> String {
    format!("{} {}", format_time(time), format_timezone(time))
}

pub fn format_timezone(time: &ZonedDateTime) -> String {
    match timezone_name(time.time_zone()) {
        "America/Sao_Paulo" => "BRT".to_string(),
        // The abbreviation follows daylight saving, e.g. EST or EDT.
        "EST5EDT" | "CST6CDT" | "MST7MDT" | "PST8PDT" => time.strftime("%Z").to_string(),
        "Europe/Dublin" => "IST".to_string(),
        name => name.to_string(),
    }
}

fn timezone_name(tz: &TimeZone) -> &str {
    tz.iana_name().unwrap_or("Unknown")
}

fn clean_time(time: &str) -> String {
    let cleaned_time = time.replace(['H', 'h'], ":");
    if cleaned_time.ends_with(':') {
        cleaned_time + "00"
    } else {
        cleaned_time
    }
}

pub fn parse_time(text: &str) -> Result<Time, BotError> {
    let clean_text = clean_time(text);
    Time::strptime("%H:%M:%S%.f", &clean_text)
        .or_else(|_| Time::strptime("%H:%M", &clean_text))
        .ok()
        .or_else(|| {
            let hour = clean_text.parse::<u8>().ok()?;
            Time::new(hour.try_into().ok()?, 0, 0, 0).ok()
        })
        .ok_or_else(|| BotError::InvalidTime(text.to_string()))
}

pub fn time_with_timezone(
    time: &Time,
    tz: &TimeZone,
    now: Timestamp,
) -> Result<ZonedDateTime, BotError> {
    let datetime = now.to_zoned_datetime(tz.clone()).date().to_datetime(*time);
    let nonexistent = || BotError::NonexistentTime {
        time: *time,
        tz: timezone_name(tz).to_string(),
    };
    let ambiguous = tz.to_ambiguous_zoned_datetime(datetime);
    if let AmbiguousOffset::Gap { .. } = ambiguous.offset() {
        return Err(nonexistent());
    }
    // `compatible` picks the earliest instant when the time is repeated.
    ambiguous.compatible().map_err(|_| nonexistent())
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::time;

    fn tz(name: &str) -> TimeZone {
        TimeZone::get(name).unwrap()
    }

    fn winter_now() -> Timestamp {
        "2026-01-15T12:00:00Z".parse().unwrap()
    }

    fn summer_now() -> Timestamp {
        "2026-07-15T12:00:00Z".parse().unwrap()
    }

    #[test]
    fn test_parse_time_complete() {
        let result = parse_time("12:13:45");
        assert_eq!(result.ok(), Some(time(12, 13, 45, 0)));
    }

    #[test]
    fn test_parse_time_hour_minute() {
        let result = parse_time("12:45");
        assert_eq!(result.ok(), Some(time(12, 45, 0, 0)));
    }

    #[test]
    fn test_parse_time_hour() {
        let result = parse_time("12");
        assert_eq!(result.ok(), Some(time(12, 0, 0, 0)));
    }

    #[test]
    fn test_parse_time_hour_with_h() {
        let result = parse_time("12H");
        assert_eq!(result.ok(), Some(time(12, 0, 0, 0)));
    }

    #[test]
    fn test_parse_time_hour_with_h_and_minutes() {
        let result = parse_time("12h30");
        assert_eq!(result.ok(), Some(time(12, 30, 0, 0)));
    }

    #[test]
    fn test_parse_time_invalid() {
        let result = parse_time("HALO");
        assert_eq!(result, Err(BotError::InvalidTime("HALO".into())));
    }

    #[test]
    fn test_parse_tz() {
        let name = |text| parse_tz(text).unwrap().iana_name().map(str::to_string);
        assert_eq!(name("UTC").as_deref(), Some("UTC"));
        assert_eq!(name("BRT").as_deref(), Some("America/Sao_Paulo"));
        assert_eq!(name("CET").as_deref(), Some("CET"));
        assert_eq!(name("PST").as_deref(), Some("PST8PDT"));
        assert_eq!(name("europe/paris").as_deref(), Some("Europe/Paris"));
    }

    #[test]
    fn test_parse_tz_invalid() {
        for text in ["HALO", "Etc/Unknown"] {
            assert_eq!(
                parse_tz(text),
                Err(BotError::InvalidTimezone(text.to_string()))
            );
        }
    }

    #[test]
    fn test_format_timezone() {
        let now = winter_now();
        assert_eq!(format_timezone(&now.to_zoned_datetime(tz("UTC"))), "UTC");
        assert_eq!(
            format_timezone(&now.to_zoned_datetime(tz("America/Sao_Paulo"))),
            "BRT"
        );
        assert_eq!(format_timezone(&now.to_zoned_datetime(tz("CET"))), "CET");
    }

    #[test]
    fn test_format_timezone_dst_aware() {
        assert_eq!(
            format_timezone(&winter_now().to_zoned_datetime(tz("PST8PDT"))),
            "PST"
        );
        assert_eq!(
            format_timezone(&summer_now().to_zoned_datetime(tz("PST8PDT"))),
            "PDT"
        );
        assert_eq!(
            format_timezone(&winter_now().to_zoned_datetime(tz("EST5EDT"))),
            "EST"
        );
        assert_eq!(
            format_timezone(&summer_now().to_zoned_datetime(tz("EST5EDT"))),
            "EDT"
        );
    }

    #[test]
    fn test_time_with_timezone_nonexistent() {
        // CET skips 02:00-03:00 on 2026-03-29 (spring forward).
        let now = "2026-03-29T12:00:00Z".parse::<Timestamp>().unwrap();
        let time = time(2, 30, 0, 0);
        assert_eq!(
            time_with_timezone(&time, &tz("CET"), now),
            Err(BotError::NonexistentTime {
                time,
                tz: "CET".to_string()
            })
        );
    }

    #[test]
    fn test_time_with_timezone_ambiguous_picks_earliest() {
        // CET repeats 02:00-03:00 on 2026-10-25 (fall back).
        let now = "2026-10-25T12:00:00Z".parse::<Timestamp>().unwrap();
        let time = time(2, 30, 0, 0);
        let result = time_with_timezone(&time, &tz("CET"), now).unwrap();
        assert_eq!(
            result.timestamp(),
            "2026-10-25T00:30:00Z".parse::<Timestamp>().unwrap()
        );
    }
}
