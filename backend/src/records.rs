use axum::{
    body::Bytes,
    extract::{Path, State},
    http::StatusCode,
    response::Response,
};
use chrono::{DateTime, Utc};
use sea_orm::{
    ActiveModelTrait, DatabaseConnection, EntityTrait, FromQueryResult, QueryOrder, QuerySelect,
    Set,
};

use crate::entity::records::{ActiveModel, Column, Entity as Records, Model};
use crate::error::{AppError, decode_body, protobuf_response};
use crate::proto::{
    DeleteRecordResponse, ListRecordsResponse, Record, RecordMinified, RecordPatch,
};

/// `/record` routes. The router is generic over the database connection;
/// `main` binds the actual `DatabaseConnection` with `Router::with_state`.
pub fn router() -> axum::Router<DatabaseConnection> {
    axum::Router::new()
        .route("/record", axum::routing::get(list).post(create))
        .route(
            "/record/{id}",
            axum::routing::get(get_one)
                .put(update)
                .patch(partial_update)
                .delete(remove),
        )
}

/// Row shape for the list endpoint, which leaves `description` in the database.
#[derive(Debug, FromQueryResult)]
struct RecordMinifiedRow {
    id: i64,
    name: String,
    date: DateTime<Utc>,
    rating: i32,
}

impl From<Model> for Record {
    fn from(model: Model) -> Self {
        Record {
            id: model.id,
            name: model.name,
            date: Some(chrono_to_timestamp(model.date)),
            rating: model.rating,
            description: model.description,
        }
    }
}

impl From<RecordMinifiedRow> for RecordMinified {
    fn from(row: RecordMinifiedRow) -> Self {
        RecordMinified {
            id: row.id,
            name: row.name,
            date: Some(chrono_to_timestamp(row.date)),
            rating: row.rating,
        }
    }
}

// --- handlers ---------------------------------------------------------------

/// GET /record
async fn list(State(db): State<DatabaseConnection>) -> Result<Response, AppError> {
    let rows: Vec<RecordMinifiedRow> = Records::find()
        .select_only()
        .columns([Column::Id, Column::Name, Column::Date, Column::Rating])
        .order_by_desc(Column::Date)
        .into_model()
        .all(&db)
        .await?;

    Ok(protobuf_response(
        StatusCode::OK,
        &ListRecordsResponse {
            records: rows.into_iter().map(RecordMinified::from).collect(),
        },
    ))
}

/// GET /record/{id}
async fn get_one(
    Path(id): Path<i64>,
    State(db): State<DatabaseConnection>,
) -> Result<Response, AppError> {
    let model = fetch_record(&db, id).await?;
    Ok(protobuf_response(StatusCode::OK, &Record::from(model)))
}

/// POST /record
async fn create(State(db): State<DatabaseConnection>, body: Bytes) -> Result<Response, AppError> {
    let payload: Record = decode_body(&body)?;
    let (name, date, rating, description) = validate_full_record(payload)?;

    let model = ActiveModel {
        name: Set(name),
        date: Set(date),
        rating: Set(rating),
        description: Set(description),
        ..Default::default()
    }
    .insert(&db)
    .await?;

    Ok(protobuf_response(StatusCode::CREATED, &Record::from(model)))
}

/// PUT /record/{id} -- full replacement.
async fn update(
    Path(id): Path<i64>,
    State(db): State<DatabaseConnection>,
    body: Bytes,
) -> Result<Response, AppError> {
    let payload: Record = decode_body(&body)?;
    let (name, date, rating, description) = validate_full_record(payload)?;

    let mut active: ActiveModel = fetch_record(&db, id).await?.into();
    active.name = Set(name);
    active.date = Set(date);
    active.rating = Set(rating);
    active.description = Set(description);

    let model = active.update(&db).await?;
    Ok(protobuf_response(StatusCode::OK, &Record::from(model)))
}

/// PATCH /record/{id} -- partial update of the provided fields only.
async fn partial_update(
    Path(id): Path<i64>,
    State(db): State<DatabaseConnection>,
    body: Bytes,
) -> Result<Response, AppError> {
    let patch: RecordPatch = decode_body(&body)?;

    let name = patch.name.map(validate_name).transpose()?;
    let rating = patch.rating.map(validate_rating).transpose()?;
    let date = patch.date.as_ref().map(timestamp_to_chrono).transpose()?;
    let description = patch.description;

    if name.is_none() && date.is_none() && rating.is_none() && description.is_none() {
        return Err(AppError::BadRequest(
            "patch must set at least one of name, date, rating or description".into(),
        ));
    }

    let mut active: ActiveModel = fetch_record(&db, id).await?.into();
    if let Some(name) = name {
        active.name = Set(name);
    }
    if let Some(date) = date {
        active.date = Set(date);
    }
    if let Some(rating) = rating {
        active.rating = Set(rating);
    }
    if let Some(description) = description {
        active.description = Set(description);
    }

    let model = active.update(&db).await?;
    Ok(protobuf_response(StatusCode::OK, &Record::from(model)))
}

/// DELETE /record/{id}
async fn remove(
    Path(id): Path<i64>,
    State(db): State<DatabaseConnection>,
) -> Result<Response, AppError> {
    let deleted = Records::delete_by_id(id).exec(&db).await?.rows_affected > 0;

    if !deleted {
        return Err(not_found(id));
    }

    Ok(protobuf_response(
        StatusCode::OK,
        &DeleteRecordResponse { deleted: true },
    ))
}

// --- helpers ----------------------------------------------------------------

async fn fetch_record(db: &DatabaseConnection, id: i64) -> Result<Model, AppError> {
    Records::find_by_id(id)
        .one(db)
        .await?
        .ok_or_else(|| not_found(id))
}

fn not_found(id: i64) -> AppError {
    AppError::NotFound(format!("record {id} does not exist"))
}

/// Validate a `Record` used for create/replace and return its column values.
fn validate_full_record(record: Record) -> Result<(String, DateTime<Utc>, i32, String), AppError> {
    let name = validate_name(record.name)?;
    let rating = validate_rating(record.rating)?;
    let date = record
        .date
        .as_ref()
        .map(timestamp_to_chrono)
        .transpose()?
        .ok_or_else(|| AppError::BadRequest("date is required".into()))?;
    Ok((name, date, rating, record.description))
}

fn validate_name(name: String) -> Result<String, AppError> {
    if name.trim().is_empty() {
        return Err(AppError::BadRequest("name must not be empty".into()));
    }
    Ok(name)
}

fn validate_rating(rating: i32) -> Result<i32, AppError> {
    if !(0..=5).contains(&rating) {
        return Err(AppError::BadRequest(format!(
            "rating must be between 0 and 5, got {rating}"
        )));
    }
    Ok(rating)
}

fn timestamp_to_chrono(ts: &prost_types::Timestamp) -> Result<DateTime<Utc>, AppError> {
    DateTime::from_timestamp(ts.seconds, ts.nanos as u32)
        .ok_or_else(|| AppError::BadRequest("date is not a valid timestamp".into()))
}

fn chrono_to_timestamp(date: DateTime<Utc>) -> prost_types::Timestamp {
    prost_types::Timestamp {
        seconds: date.timestamp(),
        nanos: date.timestamp_subsec_nanos() as i32,
    }
}
