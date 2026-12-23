use std::net::SocketAddr;

use axum::{
    extract::{ConnectInfo, State},
    http::{HeaderValue, StatusCode, header::SET_COOKIE},
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Utc};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder, QuerySelect, Set,
};
use serde::Deserialize;
use utoipa_axum::{router::OpenApiRouter, routes};
use utoipa_swagger_ui::SwaggerUi;

use crate::{
    auth::{self, AppState},
    consts::{DEFAULT_PAGE_SIZE, MAX_LOGIN_LEN, MAX_PAGE, MAX_PAGE_SIZE, MAX_PASSWORD_LEN},
    entity::records::{ActiveModel, Column, Entity as Records, Model as RecordModel},
    error::AppError,
    format::api_response,
    openapi,
    payload::{ApiPath, ApiQuery, Payload},
    proto::{
        DeleteRecordResponse, ErrorResponse, ListRecordsResponse, LoginRequest, LoginResponse,
        Record, RecordMinified, RecordPatch, StatisticsResponse,
    },
    util::{
        month::YearMonth,
        records::{to_active_model, validate_description, validate_name, validate_rating},
        statistics::monthly_statistics,
        time::timestamp_to_chrono,
    },
};

/// `/record`, `/auth` routes plus, when `enable_docs` is set, the API
/// reference page: Swagger UI at `/docs`, backed by the OpenAPI document at
/// `/api-docs/openapi.json`.
///
/// The router is generic over the application state; `main` binds the actual
/// [`AppState`] with `Router::with_state`.
pub fn router(enable_docs: bool) -> axum::Router<AppState> {
    let (router, api) = router_and_spec();
    if enable_docs {
        router.merge(SwaggerUi::new("/docs").url("/api-docs/openapi.json", api))
    } else {
        router
    }
}

/// The axum routes and the OpenAPI document assembled from the
/// `#[utoipa::path]` annotations below.
fn router_and_spec() -> (axum::Router<AppState>, utoipa::openapi::OpenApi) {
    OpenApiRouter::with_openapi(openapi::document())
        .routes(routes!(login))
        .routes(routes!(logout))
        .routes(routes!(list, create))
        .routes(routes!(statistics))
        .routes(routes!(get_one, update, partial_update, remove))
        .split_for_parts()
}

// --- auth handlers -----------------------------------------------------------

/// Log in with the admin credentials.
///
/// The JWT is returned in the body for API clients and also set as an
/// HttpOnly session cookie for browsers.
#[utoipa::path(
    post,
    path = "/auth/login",
    request_body = LoginRequest,
    responses(
        (status = 200, description = "Authenticated.", body = LoginResponse),
        (status = 400, description = "Invalid payload.", body = ErrorResponse),
        (status = 401, description = "Invalid credentials.", body = ErrorResponse),
        (status = 429, description = "Too many failed attempts.", body = ErrorResponse)
    )
)]
async fn login(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Payload(request): Payload<LoginRequest>,
) -> Result<Response, AppError> {
    if request.login.is_empty() {
        return Err(AppError::BadRequest("login must not be empty".into()));
    }
    if request.login.len() > MAX_LOGIN_LEN {
        return Err(AppError::BadRequest(format!(
            "login must be at most {MAX_LOGIN_LEN} bytes"
        )));
    }
    if request.password.len() > MAX_PASSWORD_LEN {
        return Err(AppError::BadRequest(format!(
            "password must be at most {MAX_PASSWORD_LEN} bytes"
        )));
    }

    auth::authenticate_throttled(&state, addr.ip(), &request.login, &request.password).await?;

    let (token, expires_at) = auth::issue_token(&state.jwt, &request.login)?;
    let cookie = auth::session_cookie(&token, state.jwt.ttl, state.jwt.cookie_secure);

    let mut response = api_response(StatusCode::OK, LoginResponse { token, expires_at });
    response.headers_mut().insert(
        SET_COOKIE,
        HeaderValue::from_str(&cookie)
            .map_err(|_| AppError::Internal("could not build session cookie".into()))?,
    );
    Ok(response)
}

/// Log out by clearing the session cookie.
#[utoipa::path(
    post,
    path = "/auth/logout",
    responses((status = 204, description = "Session cookie cleared."))
)]
async fn logout(State(state): State<AppState>) -> Response {
    let mut response = StatusCode::NO_CONTENT.into_response();
    if let Ok(cookie) = HeaderValue::from_str(&auth::clear_session_cookie(state.jwt.cookie_secure))
    {
        response.headers_mut().insert(SET_COOKIE, cookie);
    }
    response
}

// --- handlers ---------------------------------------------------------------

/// Query-string parameters of GET /record.
#[derive(Debug, Deserialize)]
struct ListParams {
    /// 1-based page number (default 1).
    page: Option<u64>,
    /// Records per page, 1..=100 (default 20).
    page_size: Option<u64>,
    /// Only records watched in this month (`YYYY-MM`, UTC).
    month: Option<String>,
}

/// List records, newest first.
///
/// Pagination and an optional month filter come from the query string.
#[utoipa::path(
    get,
    path = "/record",
    params(
        ("page" = Option<u64>, Query, description = "1-based page number (default 1)."),
        ("page_size" = Option<u64>, Query, description = "Records per page, 1..=100 (default 20)."),
        ("month" = Option<String>, Query, description = "Only records watched in this month (`YYYY-MM`, UTC).")
    ),
    responses(
        (status = 200, description = "The requested page of records.", body = ListRecordsResponse),
        (status = 400, description = "Invalid `page`, `page_size` or `month`.", body = ErrorResponse)
    )
)]
async fn list(
    State(state): State<AppState>,
    ApiQuery(params): ApiQuery<ListParams>,
) -> Result<Response, AppError> {
    let page = params.page.unwrap_or(1);
    let page_size = params.page_size.unwrap_or(DEFAULT_PAGE_SIZE);

    if page == 0 {
        return Err(AppError::BadRequest("page must be >= 1".into()));
    }
    if page > MAX_PAGE {
        return Err(AppError::BadRequest(format!(
            "page must be at most {MAX_PAGE}, got {page}"
        )));
    }
    if !(1..=MAX_PAGE_SIZE).contains(&page_size) {
        return Err(AppError::BadRequest(format!(
            "page_size must be between 1 and {MAX_PAGE_SIZE}, got {page_size}"
        )));
    }

    let mut query = Records::find();
    if let Some(month) = &params.month {
        let month: YearMonth = month.parse()?;
        query = query
            .filter(Column::Date.gte(month.start()))
            .filter(Column::Date.lt(month.end_exclusive()));
    }

    let paginator = query
        .order_by_desc(Column::Date)
        // `date` alone is not unique; without a tiebreaker rows could drift
        // between pages.
        .order_by_desc(Column::Id)
        .paginate(&state.db, page_size);

    let total = paginator.num_items().await?;
    // SeaORM pages are 0-based; the API exposes 1-based page numbers.
    let records = paginator
        .fetch_page(page - 1)
        .await?
        .into_iter()
        .map(|model| RecordMinified::from(Record::from(model)))
        .collect();

    Ok(api_response(
        StatusCode::OK,
        ListRecordsResponse {
            records,
            total: i64::try_from(total).unwrap_or(i64::MAX),
            // Both are bounded by MAX_PAGE / MAX_PAGE_SIZE.
            page: page as i64,
            page_size: page_size as i64,
        },
    ))
}

/// Query-string parameters of GET /statistics.
#[derive(Debug, Deserialize)]
struct StatisticsParams {
    /// First month of the range (`YYYY-MM`, inclusive).
    from: String,
    /// Last month of the range (`YYYY-MM`, inclusive).
    to: String,
}

/// Rating aggregates per month, for charting.
///
/// The range is inclusive and may span at most `MAX_STATISTICS_MONTHS`
/// months (default 12); months without records are returned zero-filled,
/// oldest first.
#[utoipa::path(
    get,
    path = "/statistics",
    params(
        ("from" = String, Query, description = "First month of the range (`YYYY-MM`, inclusive)."),
        ("to" = String, Query, description = "Last month of the range (`YYYY-MM`, inclusive); at most 12 months after `from`.")
    ),
    responses(
        (status = 200, description = "Aggregates per month, oldest first.", body = StatisticsResponse),
        (status = 400, description = "Invalid or too wide month range.", body = ErrorResponse)
    )
)]
async fn statistics(
    State(state): State<AppState>,
    ApiQuery(params): ApiQuery<StatisticsParams>,
) -> Result<Response, AppError> {
    let from: YearMonth = params.from.parse()?;
    let to: YearMonth = params.to.parse()?;

    if to < from {
        return Err(AppError::BadRequest(
            "`to` must not be before `from`".into(),
        ));
    }
    let months = from.inclusive_months_to(to);
    if months > state.max_statistics_months {
        return Err(AppError::BadRequest(format!(
            "the range must span at most {} months, got {months}",
            state.max_statistics_months
        )));
    }

    // Only the two aggregated columns are fetched, for at most 12 months;
    // the grouping itself is done in Rust so the month boundaries are
    // unambiguously UTC regardless of the database session time zone.
    let rows: Vec<(DateTime<Utc>, i32)> = Records::find()
        .select_only()
        .column(Column::Date)
        .column(Column::Rating)
        .filter(Column::Date.gte(from.start()))
        .filter(Column::Date.lt(to.end_exclusive()))
        .into_tuple()
        .all(&state.db)
        .await?;

    Ok(api_response(
        StatusCode::OK,
        monthly_statistics(from, to, state.max_rating, rows),
    ))
}

/// Fetch a single record by id.
#[utoipa::path(
    get,
    path = "/record/{id}",
    params(("id" = i64, Path, description = "Record id.")),
    responses(
        (status = 200, description = "The record.", body = Record),
        (status = 404, description = "No record with this id.", body = ErrorResponse)
    )
)]
async fn get_one(
    ApiPath(id): ApiPath<i64>,
    State(state): State<AppState>,
) -> Result<Response, AppError> {
    let model = fetch_record(&state.db, id).await?;
    Ok(api_response(StatusCode::OK, Record::from(model)))
}

/// Create a record; the server assigns the id.
///
/// `name`, `date` and `rating` are validated: `name` must be non-empty,
/// `rating` must be in 0..=`MAX_RATING` (default 5) and `date` must be set.
#[utoipa::path(
    post,
    path = "/record",
    request_body = Record,
    responses(
        (status = 201, description = "The created record.", body = Record),
        (status = 400, description = "Invalid payload.", body = ErrorResponse)
    )
)]
async fn create(
    State(state): State<AppState>,
    Payload(payload): Payload<Record>,
) -> Result<Response, AppError> {
    let model = to_active_model(payload, state.max_rating)?
        .insert(&state.db)
        .await?;

    Ok(api_response(StatusCode::CREATED, Record::from(model)))
}

/// Replace a record completely.
///
/// The id comes from the path; an `id` in the body is ignored. `version` must
/// match the stored version (optimistic concurrency) and is incremented by
/// the server.
#[utoipa::path(
    put,
    path = "/record/{id}",
    params(("id" = i64, Path, description = "Record id.")),
    request_body = Record,
    responses(
        (status = 200, description = "The updated record.", body = Record),
        (status = 400, description = "Invalid payload or missing version.", body = ErrorResponse),
        (status = 404, description = "No record with this id.", body = ErrorResponse),
        (status = 409, description = "The record was modified concurrently.", body = ErrorResponse)
    )
)]
async fn update(
    ApiPath(id): ApiPath<i64>,
    State(state): State<AppState>,
    Payload(payload): Payload<Record>,
) -> Result<Response, AppError> {
    let expected = require_version(payload.version)?;
    let mut active = to_active_model(payload, state.max_rating)?;
    active.version = Set(next_version(expected)?);

    let model = Records::update_many()
        .set(active)
        .filter(Column::Id.eq(id))
        .filter(Column::Version.eq(expected))
        .exec_with_returning(&state.db)
        .await?
        .into_iter()
        .next();

    let Some(model) = model else {
        return Err(conflict_or_not_found(&state.db, id).await?);
    };

    Ok(api_response(StatusCode::OK, Record::from(model)))
}

/// Update only the fields present in the body.
///
/// At least one of `name`, `date`, `rating` or `description` must be set, and
/// `version` must match the stored version (optimistic concurrency).
#[utoipa::path(
    patch,
    path = "/record/{id}",
    params(("id" = i64, Path, description = "Record id.")),
    request_body = RecordPatch,
    responses(
        (status = 200, description = "The updated record.", body = Record),
        (
            status = 400,
            description = "Empty patch, missing version or an invalid field value.",
            body = ErrorResponse
        ),
        (status = 404, description = "No record with this id.", body = ErrorResponse),
        (status = 409, description = "The record was modified concurrently.", body = ErrorResponse)
    )
)]
async fn partial_update(
    ApiPath(id): ApiPath<i64>,
    State(state): State<AppState>,
    Payload(patch): Payload<RecordPatch>,
) -> Result<Response, AppError> {
    if is_empty_patch(&patch) {
        return Err(AppError::BadRequest(
            "patch must set at least one of name, date, rating or description".into(),
        ));
    }
    let expected = require_version(patch.version.unwrap_or(0))?;

    // The record is never read first: `set` only puts the patched columns in
    // the SET clause (everything else stays `NotSet`), so a single
    // `UPDATE ... RETURNING` applies the patch and yields the merged row.
    // Columns the patch leaves alone keep their stored values.
    let mut active: ActiveModel = Default::default();
    apply_patch(&mut active, patch, state.max_rating)?;
    active.version = Set(next_version(expected)?);

    let model = Records::update_many()
        .set(active)
        .filter(Column::Id.eq(id))
        .filter(Column::Version.eq(expected))
        .exec_with_returning(&state.db)
        .await?
        .into_iter()
        .next();

    let Some(model) = model else {
        return Err(conflict_or_not_found(&state.db, id).await?);
    };

    Ok(api_response(StatusCode::OK, Record::from(model)))
}

/// Delete a record.
#[utoipa::path(
    delete,
    path = "/record/{id}",
    params(("id" = i64, Path, description = "Record id.")),
    responses(
        (status = 200, description = "The record was deleted.", body = DeleteRecordResponse),
        (status = 404, description = "No record with this id.", body = ErrorResponse)
    )
)]
async fn remove(
    ApiPath(id): ApiPath<i64>,
    State(state): State<AppState>,
) -> Result<Response, AppError> {
    let deleted = Records::delete_by_id(id)
        .exec(&state.db)
        .await?
        .rows_affected
        > 0;

    if !deleted {
        return Err(not_found(id));
    }

    Ok(api_response(
        StatusCode::OK,
        DeleteRecordResponse { deleted: true },
    ))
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

/// Reject updates that do not carry the version they expect to overwrite.
fn require_version(version: i64) -> Result<i64, AppError> {
    if version < 1 {
        return Err(AppError::BadRequest(
            "version is required for updates (fetch the record first)".into(),
        ));
    }
    Ok(version)
}

fn next_version(version: i64) -> Result<i64, AppError> {
    version
        .checked_add(1)
        .ok_or_else(|| AppError::BadRequest("version is too large to increment".into()))
}

/// Map a failed compare-and-swap: `409` when the row exists (someone else
/// updated it), `404` when it does not.
async fn conflict_or_not_found(db: &DatabaseConnection, id: i64) -> Result<AppError, AppError> {
    if Records::find_by_id(id).one(db).await?.is_some() {
        Ok(AppError::Conflict(format!(
            "record {id} was modified concurrently; reload it and retry"
        )))
    } else {
        Ok(not_found(id))
    }
}

/// Whether a `RecordPatch` carries no field at all.
fn is_empty_patch(patch: &RecordPatch) -> bool {
    patch.name.is_none()
        && patch.date.is_none()
        && patch.rating.is_none()
        && patch.description.is_none()
}

/// Copy the fields set in a `RecordPatch` onto `active`, validating them.
fn apply_patch(
    active: &mut ActiveModel,
    patch: RecordPatch,
    max_rating: i32,
) -> Result<(), AppError> {
    if let Some(name) = patch.name {
        active.name = Set(validate_name(name)?);
    }
    if let Some(date) = patch.date.as_ref() {
        active.date = Set(timestamp_to_chrono(date)?);
    }
    if let Some(rating) = patch.rating {
        active.rating = Set(validate_rating(rating, max_rating)?);
    }
    if let Some(description) = patch.description {
        active.description = Set(validate_description(description)?);
    }
    Ok(())
}

// --- tests ------------------------------------------------------------------

#[cfg(test)]
mod tests;
