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
            description: Set(record.description),
            ..Default::default()
        })
    }
}

pub fn validate_name(name: String) -> Result<String, AppError> {
    if name.trim().is_empty() {
        return Err(AppError::BadRequest("name must not be empty".into()));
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
