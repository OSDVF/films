use axum::{
    body::Bytes,
    extract::{Path, State},
    http::StatusCode,
    response::Response,
};
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::error::{AppError, decode_body, protobuf_response};
use crate::proto::{
    DeleteRecordResponse, ListRecordsResponse, Record, RecordMinified, RecordPatch,
};

/// `/record` routes. The router is generic over `PgPool` state; `main` binds
/// the actual pool with `Router::with_state`.
pub fn router() -> axum::Router<PgPool> {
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

/// Row shape of the `records` table.
#[derive(Debug, sqlx::FromRow)]
struct RecordRow {
    id: i64,
    name: String,
    date: DateTime<Utc>,
    rating: i32,
    description: String,
}

/// Row shape for the list endpoint, which leaves `description` in the database.
#[derive(Debug, sqlx::FromRow)]
struct RecordMinifiedRow {
    id: i64,
    name: String,
    date: DateTime<Utc>,
    rating: i32,
}

impl From<RecordRow> for Record {
    fn from(row: RecordRow) -> Self {
        Record {
            id: row.id,
            name: row.name,
            date: Some(chrono_to_timestamp(row.date)),
            rating: row.rating,
            description: row.description,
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

const LIST_SQL: &str = "SELECT id, name, date, rating FROM records ORDER BY date DESC";
const BY_ID_SQL: &str = "SELECT id, name, date, rating, description FROM records WHERE id = $1";

// --- handlers ---------------------------------------------------------------

/// GET /record
async fn list(State(pool): State<PgPool>) -> Result<Response, AppError> {
    let rows: Vec<RecordMinifiedRow> = sqlx::query_as(LIST_SQL).fetch_all(&pool).await?;

    Ok(protobuf_response(
        StatusCode::OK,
        &ListRecordsResponse {
            records: rows.into_iter().map(RecordMinified::from).collect(),
        },
    ))
}

/// GET /record/{id}
async fn get_one(Path(id): Path<i64>, State(pool): State<PgPool>) -> Result<Response, AppError> {
    let row = fetch_record(&pool, id).await?;
    Ok(protobuf_response(StatusCode::OK, &Record::from(row)))
}

/// POST /record
async fn create(State(pool): State<PgPool>, body: Bytes) -> Result<Response, AppError> {
    let payload: Record = decode_body(&body)?;
    let (name, date, rating, description) = validate_full_record(payload)?;

    let row: RecordRow = sqlx::query_as(
        "INSERT INTO records (name, date, rating, description) VALUES ($1, $2, $3, $4) \
         RETURNING id, name, date, rating, description",
    )
    .bind(name)
    .bind(date)
    .bind(rating)
    .bind(description)
    .fetch_one(&pool)
    .await?;

    Ok(protobuf_response(StatusCode::CREATED, &Record::from(row)))
}

/// PUT /record/{id} -- full replacement.
async fn update(
    Path(id): Path<i64>,
    State(pool): State<PgPool>,
    body: Bytes,
) -> Result<Response, AppError> {
    let payload: Record = decode_body(&body)?;
    let (name, date, rating, description) = validate_full_record(payload)?;

    let row: RecordRow = sqlx::query_as(
        "UPDATE records SET name = $2, date = $3, rating = $4, description = $5 WHERE id = $1 \
         RETURNING id, name, date, rating, description",
    )
    .bind(id)
    .bind(name)
    .bind(date)
    .bind(rating)
    .bind(description)
    .fetch_optional(&pool)
    .await?
    .ok_or_else(|| not_found(id))?;

    Ok(protobuf_response(StatusCode::OK, &Record::from(row)))
}

/// PATCH /record/{id} -- partial update of the provided fields only.
async fn partial_update(
    Path(id): Path<i64>,
    State(pool): State<PgPool>,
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

    let row: RecordRow = sqlx::query_as(
        "UPDATE records \
         SET name = COALESCE($2, name), \
             date = COALESCE($3, date), \
             rating = COALESCE($4, rating), \
             description = COALESCE($5, description) \
         WHERE id = $1 \
         RETURNING id, name, date, rating, description",
    )
    .bind(id)
    .bind(name)
    .bind(date)
    .bind(rating)
    .bind(description)
    .fetch_optional(&pool)
    .await?
    .ok_or_else(|| not_found(id))?;

    Ok(protobuf_response(StatusCode::OK, &Record::from(row)))
}

/// DELETE /record/{id}
async fn remove(Path(id): Path<i64>, State(pool): State<PgPool>) -> Result<Response, AppError> {
    let deleted = sqlx::query("DELETE FROM records WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await?
        .rows_affected()
        > 0;

    if !deleted {
        return Err(not_found(id));
    }

    Ok(protobuf_response(
        StatusCode::OK,
        &DeleteRecordResponse { deleted: true },
    ))
}

// --- helpers ----------------------------------------------------------------

async fn fetch_record(pool: &PgPool, id: i64) -> Result<RecordRow, AppError> {
    sqlx::query_as(BY_ID_SQL)
        .bind(id)
        .fetch_optional(pool)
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
