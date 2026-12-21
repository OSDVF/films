use std::net::SocketAddr;

use axum::{
    extract::{ConnectInfo, State},
    http::{HeaderValue, StatusCode, header::SET_COOKIE},
    response::{IntoResponse, Response},
};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, DbErr, EntityTrait, PaginatorTrait,
    QueryFilter, QueryOrder, Set,
};
use serde::Deserialize;
use utoipa_axum::{router::OpenApiRouter, routes};
use utoipa_swagger_ui::SwaggerUi;

use crate::{
    auth::{self, AuthState},
    consts::{DEFAULT_PAGE_SIZE, MAX_LOGIN_LEN, MAX_PAGE, MAX_PAGE_SIZE, MAX_PASSWORD_LEN},
    entity::records::{ActiveModel, Column, Entity as Records, Model as RecordModel},
    error::AppError,
    format::api_response,
    openapi,
    payload::{ApiPath, ApiQuery, Payload},
    proto::{
        DeleteRecordResponse, ErrorResponse, ListRecordsResponse, LoginRequest, LoginResponse,
        Record, RecordMinified, RecordPatch,
    },
    util::{
        records::{validate_description, validate_name, validate_rating},
        time::timestamp_to_chrono,
    },
};

/// `/record`, `/auth` routes plus, when `enable_docs` is set, the API
/// reference page: Swagger UI at `/docs`, backed by the OpenAPI document at
/// `/api-docs/openapi.json`.
///
/// The router is generic over the application state; `main` binds the actual
/// [`AuthState`] with `Router::with_state`.
pub fn router(enable_docs: bool) -> axum::Router<AuthState> {
    let (router, api) = router_and_spec();
    if enable_docs {
        router.merge(SwaggerUi::new("/docs").url("/api-docs/openapi.json", api))
    } else {
        router
    }
}

/// The axum routes and the OpenAPI document assembled from the
/// `#[utoipa::path]` annotations below.
fn router_and_spec() -> (axum::Router<AuthState>, utoipa::openapi::OpenApi) {
    OpenApiRouter::with_openapi(openapi::document())
        .routes(routes!(login))
        .routes(routes!(logout))
        .routes(routes!(list, create))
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
    State(state): State<AuthState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Payload(request): Payload<LoginRequest>,
) -> Result<Response, AppError> {
    if request.login.is_empty()
        || request.login.len() > MAX_LOGIN_LEN
        || request.password.len() > MAX_PASSWORD_LEN
    {
        return Err(AppError::BadRequest(
            "login and password are required and must be within the allowed length".into(),
        ));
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
async fn logout(State(state): State<AuthState>) -> Response {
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
}

/// List records, newest first.
///
/// Pagination comes from the query string.
#[utoipa::path(
    get,
    path = "/record",
    params(
        ("page" = Option<u64>, Query, description = "1-based page number (default 1)."),
        ("page_size" = Option<u64>, Query, description = "Records per page, 1..=100 (default 20).")
    ),
    responses(
        (status = 200, description = "The requested page of records.", body = ListRecordsResponse),
        (status = 400, description = "Invalid `page` or `page_size`.", body = ErrorResponse)
    )
)]
async fn list(
    State(state): State<AuthState>,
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

    let paginator = Records::find()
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
    State(state): State<AuthState>,
) -> Result<Response, AppError> {
    let model = fetch_record(&state.db, id).await?;
    Ok(api_response(StatusCode::OK, Record::from(model)))
}

/// Create a record; the server assigns the id.
///
/// `name`, `date` and `rating` are validated: `name` must be non-empty,
/// `rating` must be in 0..=5 and `date` must be set.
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
    State(state): State<AuthState>,
    Payload(payload): Payload<Record>,
) -> Result<Response, AppError> {
    let model = ActiveModel::try_from(payload)?.insert(&state.db).await?;

    Ok(api_response(StatusCode::CREATED, Record::from(model)))
}

/// Replace a record completely.
///
/// The id comes from the path; an `id` in the body is ignored.
#[utoipa::path(
    put,
    path = "/record/{id}",
    params(("id" = i64, Path, description = "Record id.")),
    request_body = Record,
    responses(
        (status = 200, description = "The updated record.", body = Record),
        (status = 400, description = "Invalid payload.", body = ErrorResponse),
        (status = 404, description = "No record with this id.", body = ErrorResponse)
    )
)]
async fn update(
    ApiPath(id): ApiPath<i64>,
    State(state): State<AuthState>,
    Payload(payload): Payload<Record>,
) -> Result<Response, AppError> {
    let active = ActiveModel {
        id: Set(id),
        ..ActiveModel::try_from(payload)?
    };

    let model = active.update(&state.db).await.map_err(|err| match err {
        DbErr::RecordNotUpdated => not_found(id),
        err => err.into(),
    })?;

    Ok(api_response(StatusCode::OK, Record::from(model)))
}

/// Update only the fields present in the body.
///
/// At least one of `name`, `date`, `rating` or `description` must be set.
#[utoipa::path(
    patch,
    path = "/record/{id}",
    params(("id" = i64, Path, description = "Record id.")),
    request_body = RecordPatch,
    responses(
        (status = 200, description = "The updated record.", body = Record),
        (
            status = 400,
            description = "Empty patch or an invalid field value.",
            body = ErrorResponse
        ),
        (status = 404, description = "No record with this id.", body = ErrorResponse)
    )
)]
async fn partial_update(
    ApiPath(id): ApiPath<i64>,
    State(state): State<AuthState>,
    Payload(patch): Payload<RecordPatch>,
) -> Result<Response, AppError> {
    if is_empty_patch(&patch) {
        return Err(AppError::BadRequest(
            "patch must set at least one of name, date, rating or description".into(),
        ));
    }

    // The record is never read first: `set` only puts the patched columns in
    // the SET clause (everything else stays `NotSet`), so a single
    // `UPDATE ... RETURNING` applies the patch and yields the merged row.
    // Columns the patch leaves alone keep their stored values.
    let mut active: ActiveModel = Default::default();
    apply_patch(&mut active, patch)?;

    let model = Records::update_many()
        .set(active)
        .filter(Column::Id.eq(id))
        .exec_with_returning(&state.db)
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| not_found(id))?;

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
    State(state): State<AuthState>,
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
        active.description = Set(validate_description(description)?);
    }
    Ok(())
}

// --- tests ------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// The spec must document every route and mirror the JSON field names and
    /// types that `pbjson` actually emits (proto3 JSON mapping).
    #[test]
    fn openapi_documents_record_api() {
        let (_, api) = router_and_spec();
        let spec = serde_json::to_value(api).expect("OpenApi serializes to JSON");

        // All six operations are documented.
        let paths = &spec["paths"];
        for (path, method) in [
            ("/record", "get"),
            ("/record", "post"),
            ("/record/{id}", "get"),
            ("/record/{id}", "put"),
            ("/record/{id}", "patch"),
            ("/record/{id}", "delete"),
            ("/auth/login", "post"),
            ("/auth/logout", "post"),
        ] {
            assert!(
                paths[path][method].is_object(),
                "missing {method} {path} in the spec"
            );
        }

        let schemas = &spec["components"]["schemas"];

        // proto3 JSON mapping: `page_size` travels as `pageSize` ...
        assert!(
            schemas["ListRecordsResponse"]["properties"]["pageSize"].is_object(),
            "ListRecordsResponse must expose `pageSize`"
        );
        // ... and int64 fields are JSON strings.
        assert_eq!(schemas["Record"]["properties"]["id"]["type"], "string");
        assert_eq!(
            schemas["ListRecordsResponse"]["properties"]["total"]["type"],
            "string"
        );

        // `date` is an RFC 3339 string, inline or via the shared `Timestamp`
        // schema that `build.rs` points the prost `date` fields at.
        let date = &schemas["Record"]["properties"]["date"];
        let date = if date["$ref"].is_string() {
            &schemas["Timestamp"]
        } else {
            date
        };
        assert_eq!(date["type"], "string");
        assert_eq!(date["format"], "date-time");

        // The server assigns `id`, so clients need not send it; proto3 omits
        // default-valued fields (`rating` 0, empty `description`), so only
        // `name` and `date` are genuinely required on the wire.
        let required = schemas["Record"]["required"]
            .as_array()
            .expect("Record.required");
        let required: Vec<_> = required.iter().filter_map(|value| value.as_str()).collect();
        assert_eq!(required, ["name", "date"], "Record.required");

        let minified_required = schemas["RecordMinified"]["required"]
            .as_array()
            .expect("RecordMinified.required");
        let minified_required: Vec<_> = minified_required
            .iter()
            .filter_map(|value| value.as_str())
            .collect();
        assert_eq!(
            minified_required,
            ["name", "date"],
            "RecordMinified.required"
        );

        // An empty page omits `records` and (with no rows at all) `total`,
        // but `page`/`pageSize` are always >= 1.
        let list_required = schemas["ListRecordsResponse"]["required"]
            .as_array()
            .expect("ListRecordsResponse.required");
        let list_required: Vec<_> = list_required
            .iter()
            .filter_map(|value| value.as_str())
            .collect();
        assert_eq!(
            list_required,
            ["page", "pageSize"],
            "ListRecordsResponse.required"
        );

        // A patch may set any subset of fields.
        let patch_required = schemas["RecordPatch"]
            .get("required")
            .and_then(|required| required.as_array())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        assert!(
            patch_required.is_empty(),
            "RecordPatch must not require any field"
        );

        // Swagger UI shows the range next to the field; the text comes from
        // the `// Rating from 0 to 5.` comment in record.proto.
        assert_eq!(
            schemas["Record"]["properties"]["rating"]["description"],
            "Rating from 0 to 5."
        );
    }
}
