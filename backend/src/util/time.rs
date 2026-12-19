use crate::error::AppError;
use chrono::{DateTime, Utc};
use pbjson_types::Timestamp;

pub fn timestamp_to_chrono(ts: &Timestamp) -> Result<DateTime<Utc>, AppError> {
    DateTime::from_timestamp(ts.seconds, ts.nanos as u32)
        .ok_or_else(|| AppError::BadRequest("date is not a valid timestamp".into()))
}

pub fn chrono_to_timestamp(date: DateTime<Utc>) -> Timestamp {
    Timestamp {
        seconds: date.timestamp(),
        nanos: date.timestamp_subsec_nanos() as i32,
    }
}
