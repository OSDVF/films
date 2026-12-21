use crate::consts::{MAX_DESCRIPTION_LEN, MAX_NAME_LEN};
use crate::entity::records::{ActiveModel, Model as RecordModel};
use crate::error::AppError;
use crate::proto::{Record, RecordMinified};
use crate::util::time::{chrono_to_timestamp, timestamp_to_chrono};
use sea_orm::Set;

// --- wire <-> storage conversions --------------------------------------------
//
// `Record`/`RecordMinified` (proto) are the wire format and `Model`/
// `ActiveModel` (SeaORM) the storage format. These impls are the only place
// that knows both field sets, so a schema change touches the .proto file, the
// entity and this block -- not every handler.

impl From<RecordModel> for Record {
    fn from(model: RecordModel) -> Self {
        Record {
            id: model.id,
            name: model.name,
            date: Some(chrono_to_timestamp(model.date)),
            rating: model.rating,
            description: model.description,
        }
    }
}

/// The list projection: same as `Record` without the description field.
impl From<Record> for RecordMinified {
    fn from(record: Record) -> Self {
        RecordMinified {
            id: record.id,
            name: record.name,
            date: record.date,
            rating: record.rating,
        }
    }
}

/// A full `Record` payload (POST/PUT), validated into an insert/update model.
impl TryFrom<Record> for ActiveModel {
    type Error = AppError;

    fn try_from(record: Record) -> Result<Self, Self::Error> {
        let date = record
            .date
            .as_ref()
            .map(timestamp_to_chrono)
            .transpose()?
            .ok_or_else(|| AppError::BadRequest("date is required".into()))?;

        Ok(ActiveModel {
            name: Set(validate_name(record.name)?),
            date: Set(date),
            rating: Set(validate_rating(record.rating)?),
            description: Set(validate_description(record.description)?),
            ..Default::default()
        })
    }
}

pub fn validate_name(name: String) -> Result<String, AppError> {
    if name.trim().is_empty() {
        return Err(AppError::BadRequest("name must not be empty".into()));
    }
    if name.chars().count() > MAX_NAME_LEN {
        return Err(AppError::BadRequest(format!(
            "name must be at most {MAX_NAME_LEN} characters"
        )));
    }
    if name.chars().any(char::is_control) {
        return Err(AppError::BadRequest(
            "name must not contain control characters".into(),
        ));
    }
    Ok(name)
}

pub fn validate_rating(rating: i32) -> Result<i32, AppError> {
    if !(0..=5).contains(&rating) {
        return Err(AppError::BadRequest(format!(
            "rating must be between 0 and 5, got {rating}"
        )));
    }
    Ok(rating)
}

/// Free-form notes: bounded in size but allowed to span lines.
pub fn validate_description(description: String) -> Result<String, AppError> {
    if description.chars().count() > MAX_DESCRIPTION_LEN {
        return Err(AppError::BadRequest(format!(
            "description must be at most {MAX_DESCRIPTION_LEN} characters"
        )));
    }
    if description
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(AppError::BadRequest(
            "description must not contain control characters (except newlines and tabs)".into(),
        ));
    }
    Ok(description)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_validation() {
        assert!(validate_name("Dune".into()).is_ok());
        assert!(validate_name("".into()).is_err());
        assert!(validate_name("   ".into()).is_err());
        assert!(validate_name("x".repeat(MAX_NAME_LEN)).is_ok());
        assert!(validate_name("x".repeat(MAX_NAME_LEN + 1)).is_err());
        assert!(validate_name("bad\u{0}name".into()).is_err());
        assert!(validate_name("bad\nname".into()).is_err());
    }

    #[test]
    fn rating_validation() {
        for rating in 0..=5 {
            assert!(validate_rating(rating).is_ok());
        }
        assert!(validate_rating(-1).is_err());
        assert!(validate_rating(6).is_err());
        assert!(validate_rating(i32::MIN).is_err());
        assert!(validate_rating(i32::MAX).is_err());
    }

    #[test]
    fn description_validation() {
        assert!(validate_description("".into()).is_ok());
        assert!(validate_description("line one\nline two\ttabbed".into()).is_ok());
        assert!(validate_description("x".repeat(MAX_DESCRIPTION_LEN)).is_ok());
        assert!(validate_description("x".repeat(MAX_DESCRIPTION_LEN + 1)).is_err());
        assert!(validate_description("bell\u{7}".into()).is_err());
    }
}
