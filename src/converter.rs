use std::str::FromStr;

use itertools::Itertools;
use jiff::Timestamp;
use jiff::civil::Time;
use jiff::tz::TimeZone;

use crate::error::BotError;
use crate::time::{format_time_with_timezone, parse_time, parse_tz, time_with_timezone};

pub struct Converter {
    pub base_time: Option<Time>,
    pub timezones: Vec<TimeZone>,
}

impl Converter {
    pub fn new(base_time: Option<Time>, timezones: Vec<TimeZone>) -> Self {
        Self {
            base_time,
            timezones,
        }
    }

    pub fn try_from_only_timezones(src_text: &str) -> Result<Self, BotError> {
        let timezones = timezone_parser(src_text.split_whitespace())?;
        Ok(Self::new(None, timezones))
    }

    pub fn convert_time_between_timezones(&self, now: Timestamp) -> Result<Vec<String>, BotError> {
        self.timezones
            .iter()
            .map(|tz| self.convert_from_timezone(tz, now))
            .collect()
    }

    pub fn now_in_timezones(&self, now: Timestamp) -> impl Iterator<Item = String> + '_ {
        self.timezones
            .iter()
            .map(move |tz| format_time_with_timezone(&now.to_zoned_datetime(tz.clone())))
    }

    fn convert_from_timezone(&self, src_tz: &TimeZone, now: Timestamp) -> Result<String, BotError> {
        let src_time = match &self.base_time {
            Some(time) => time_with_timezone(time, src_tz, now)?,
            None => now.to_zoned_datetime(src_tz.clone()),
        };
        // Compare names: `TimeZone` equality also holds between aliases with the
        // same rules (e.g. CET and Europe/Brussels).
        let dst_times = self
            .timezones
            .iter()
            .filter(|dst_tz| dst_tz.iana_name() != src_tz.iana_name())
            .map(|dst_tz| src_time.with_time_zone(dst_tz.clone()));
        Ok(std::iter::once(src_time.clone())
            .chain(dst_times)
            .map(|time| format_time_with_timezone(&time))
            .join(" - "))
    }
}

impl FromStr for Converter {
    type Err = BotError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let split_values: Vec<&str> = input.split_whitespace().collect();

        let (base_time, timezone_start_index) = if split_values.is_empty() {
            (None, 0)
        } else if split_values[0] == "now" {
            (None, 1)
        } else {
            match parse_time(split_values[0]) {
                Ok(time) => (Some(time), 1),
                Err(_) => (None, 0),
            }
        };

        let timezones = timezone_parser(split_values.into_iter().skip(timezone_start_index))?;
        Ok(Self::new(base_time, timezones))
    }
}

fn timezone_parser<'a>(input: impl Iterator<Item = &'a str>) -> Result<Vec<TimeZone>, BotError> {
    input.unique().map(parse_tz).collect()
}

#[cfg(test)]
mod tests {
    use jiff::civil::time;

    use super::*;

    fn timezones(names: &[&str]) -> Vec<TimeZone> {
        names.iter().map(|name| parse_tz(name).unwrap()).collect()
    }

    fn winter_now() -> Timestamp {
        "2026-01-15T12:00:00Z".parse().unwrap()
    }

    fn summer_now() -> Timestamp {
        "2026-07-15T12:00:00Z".parse().unwrap()
    }

    #[test]
    fn test_from_str() {
        let converter = Converter::from_str("12:00 CET BRT EET").unwrap();
        assert_eq!(converter.base_time, Some(time(12, 0, 0, 0)));
        assert_eq!(converter.timezones, timezones(&["CET", "BRT", "EET"]));
    }

    #[test]
    fn test_convert_time_winter() {
        let converter = Converter::new(Some(time(12, 0, 0, 0)), timezones(&["CET", "BRT", "EET"]));
        let result = converter
            .convert_time_between_timezones(winter_now())
            .unwrap();

        assert_eq!(
            result,
            vec![
                "12:00 CET - 08:00 BRT - 13:00 EET",
                "12:00 BRT - 16:00 CET - 17:00 EET",
                "12:00 EET - 11:00 CET - 07:00 BRT",
            ]
        );
    }

    #[test]
    fn test_convert_time_summer() {
        let converter = Converter::new(Some(time(12, 0, 0, 0)), timezones(&["CET", "BRT", "EET"]));
        let result = converter
            .convert_time_between_timezones(summer_now())
            .unwrap();

        assert_eq!(
            result,
            vec![
                "12:00 CET - 07:00 BRT - 13:00 EET",
                "12:00 BRT - 17:00 CET - 18:00 EET",
                "12:00 EET - 11:00 CET - 06:00 BRT",
            ]
        );
    }

    #[test]
    fn test_convert_time_keeps_equivalent_timezones() {
        let converter = Converter::from_str("12:00 CET Europe/Brussels").unwrap();
        let result = converter
            .convert_time_between_timezones(winter_now())
            .unwrap();
        assert_eq!(result[0], "12:00 CET - 12:00 Europe/Brussels");
    }

    #[test]
    fn test_now_in_timezones() {
        let converter = Converter::new(None, timezones(&["UTC", "BRT"]));
        let result: Vec<String> = converter.now_in_timezones(winter_now()).collect();
        assert_eq!(result, vec!["12:00 UTC", "09:00 BRT"]);
    }
}
