use crate::error::AppError;
use chrono::{DateTime, Datelike, Utc};
use pbjson_types::Timestamp;

pub fn timestamp_to_chrono(ts: &Timestamp) -> Result<DateTime<Utc>, AppError> {
    let date = DateTime::from_timestamp(ts.seconds, ts.nanos as u32)
        .ok_or_else(|| AppError::BadRequest("date is not a valid timestamp".into()))?;

    // The proto3 JSON mapping (and therefore JSON responses) only covers
    // years 0001..=9999; storing anything else would make JSON serialization
    // fail later.
    if !(1..=9999).contains(&date.year()) {
        return Err(AppError::BadRequest(
            "date must be between the years 0001 and 9999".into(),
        ));
    }

    Ok(date)
}

pub fn chrono_to_timestamp(date: DateTime<Utc>) -> Timestamp {
    Timestamp {
        seconds: date.timestamp(),
        nanos: date.timestamp_subsec_nanos() as i32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_the_proto3_json_range() {
        // 0001-01-01T00:00:00Z ..= 9999-12-31T23:59:59Z
        assert!(
            timestamp_to_chrono(&Timestamp {
                seconds: -62_135_596_800,
                nanos: 0
            })
            .is_ok()
        );
        assert!(
            timestamp_to_chrono(&Timestamp {
                seconds: 253_402_300_799,
                nanos: 0
            })
            .is_ok()
        );

        assert!(
            timestamp_to_chrono(&Timestamp {
                seconds: -62_135_596_801,
                nanos: 0
            })
            .is_err()
        );
        assert!(
            timestamp_to_chrono(&Timestamp {
                seconds: 253_402_300_800,
                nanos: 0
            })
            .is_err()
        );
        // Negative nanos must not be reinterpreted as a huge unsigned value.
        assert!(
            timestamp_to_chrono(&Timestamp {
                seconds: 0,
                nanos: -1
            })
            .is_err()
        );
    }
}
