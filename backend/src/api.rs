use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::Response,
};
use sea_orm::{
    ActiveModelTrait, DatabaseConnection, DbErr, EntityTrait, PaginatorTrait, QueryOrder, Set,
};
use serde::Deserialize;

use crate::{
    consts::{DEFAULT_PAGE_SIZE, MAX_PAGE_SIZE},
    entity::records::{ActiveModel, Column, Entity as Records, Model as RecordModel},
    error::AppError,
    format::ResponseFormat,
    payload::Payload,
    proto::{DeleteRecordResponse, ListRecordsResponse, Record, RecordMinified, RecordPatch},
    util::{
        records::{validate_name, validate_rating},
        time::timestamp_to_chrono,
    },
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

// --- handlers ---------------------------------------------------------------

/// Query-string parameters of GET /record.
#[derive(Debug, Deserialize)]
struct ListParams {
    /// 1-based page number (default 1).
    page: Option<u64>,
    /// Records per page, 1..=100 (default 20).
    page_size: Option<u64>,
}

/// GET /record
async fn list(
    State(db): State<DatabaseConnection>,
    Query(params): Query<ListParams>,
    format: ResponseFormat,
) -> Result<Response, AppError> {
    let page = params.page.unwrap_or(1);
    let page_size = params.page_size.unwrap_or(DEFAULT_PAGE_SIZE);

    if page == 0 {
        return Err(AppError::BadRequest("page must be >= 1".into()));
    }
    if !(1..=MAX_PAGE_SIZE).contains(&page_size) {
        return Err(AppError::BadRequest(format!(
            "page_size must be between 1 and {MAX_PAGE_SIZE}, got {page_size}"
        )));
    }

    let paginator = Records::find()
        .order_by_desc(Column::Date)
        .paginate(&db, page_size);

    let total = paginator.num_items().await?;
    // SeaORM pages are 0-based; the API exposes 1-based page numbers.
    let records = paginator
        .fetch_page(page - 1)
        .await?
        .into_iter()
        .map(|model| RecordMinified::from(Record::from(model)))
        .collect();

    Ok(format.response(
        StatusCode::OK,
        &ListRecordsResponse {
            records,
            total: total as i64,
            page: page as i64,
            page_size: page_size as i64,
        },
    ))
}

/// GET /record/{id}
async fn get_one(
    Path(id): Path<i64>,
    State(db): State<DatabaseConnection>,
    format: ResponseFormat,
) -> Result<Response, AppError> {
    let model = fetch_record(&db, id).await?;
    Ok(format.response(StatusCode::OK, &Record::from(model)))
}

/// POST /record
async fn create(
    State(db): State<DatabaseConnection>,
    format: ResponseFormat,
    Payload(payload): Payload<Record>,
) -> Result<Response, AppError> {
    let model = ActiveModel::try_from(payload)?.insert(&db).await?;

    Ok(format.response(StatusCode::CREATED, &Record::from(model)))
}

/// PUT /record/{id} -- full replacement.
async fn update(
    Path(id): Path<i64>,
    State(db): State<DatabaseConnection>,
    format: ResponseFormat,
    Payload(payload): Payload<Record>,
) -> Result<Response, AppError> {
    let active = ActiveModel {
        id: Set(id),
        ..ActiveModel::try_from(payload)?
    };

    let model = active.update(&db).await.map_err(|err| match err {
        DbErr::RecordNotUpdated => not_found(id),
        err => err.into(),
    })?;

    Ok(format.response(StatusCode::OK, &Record::from(model)))
}

/// PATCH /record/{id} -- partial update of the provided fields only.
async fn partial_update(
    Path(id): Path<i64>,
    State(db): State<DatabaseConnection>,
    format: ResponseFormat,
    Payload(patch): Payload<RecordPatch>,
) -> Result<Response, AppError> {
    if is_empty_patch(&patch) {
        return Err(AppError::BadRequest(
            "patch must set at least one of name, date, rating or description".into(),
        ));
    }

    let mut active: ActiveModel = fetch_record(&db, id).await?.into();
    apply_patch(&mut active, patch)?;

    let model = active.update(&db).await?;
    Ok(format.response(StatusCode::OK, &Record::from(model)))
}

/// DELETE /record/{id}
async fn remove(
    Path(id): Path<i64>,
    State(db): State<DatabaseConnection>,
    format: ResponseFormat,
) -> Result<Response, AppError> {
    let deleted = Records::delete_by_id(id).exec(&db).await?.rows_affected > 0;

    if !deleted {
        return Err(not_found(id));
    }

    Ok(format.response(StatusCode::OK, &DeleteRecordResponse { deleted: true }))
}

// --- helpers ----------------------------------------------------------------

async fn fetch_record(db: &DatabaseConnection, id: i64) -> Result<RecordModel, AppError> {
    Records::find_by_id(id)
        .one(db)
        .await?
        .ok_or_else(|| not_found(id))
}

fn not_found(id: i64) -> AppError {
    AppError::NotFound(format!("record {id} does not exist"))
}

/// Whether a `RecordPatch` carries no field at all.
fn is_empty_patch(patch: &RecordPatch) -> bool {
    patch.name.is_none()
        && patch.date.is_none()
        && patch.rating.is_none()
        && patch.description.is_none()
}

/// Copy the fields set in a `RecordPatch` onto `active`, validating them.
fn apply_patch(active: &mut ActiveModel, patch: RecordPatch) -> Result<(), AppError> {
    if let Some(name) = patch.name {
        active.name = Set(validate_name(name)?);
    }
    if let Some(date) = patch.date.as_ref() {
        active.date = Set(timestamp_to_chrono(date)?);
    }
    if let Some(rating) = patch.rating {
        active.rating = Set(validate_rating(rating)?);
    }
    if let Some(description) = patch.description {
        active.description = Set(description);
    }
    Ok(())
}
