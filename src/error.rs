use jiff::civil::Time;
use thiserror::Error;

#[derive(Debug, Error, PartialEq)]
pub enum BotError {
    #[error("Invalid timezone: {0}")]
    InvalidTimezone(String),
    #[error("Invalid time: {0}")]
    InvalidTime(String),
    #[error("{time} does not exist in {tz} on that date (daylight saving transition)")]
    NonexistentTime { time: Time, tz: String },
}
