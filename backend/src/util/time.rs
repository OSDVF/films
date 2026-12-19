use crate::error::AppError;
use chrono::{DateTime, Utc};

pub fn timestamp_to_chrono(ts: &prost_types::Timestamp) -> Result<DateTime<Utc>, AppError> {
    DateTime::from_timestamp(ts.seconds, ts.nanos as u32)
        .ok_or_else(|| AppError::BadRequest("date is not a valid timestamp".into()))
}

pub fn chrono_to_timestamp(date: DateTime<Utc>) -> prost_types::Timestamp {
    prost_types::Timestamp {
        seconds: date.timestamp(),
        nanos: date.timestamp_subsec_nanos() as i32,
    }
}
