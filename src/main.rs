mod archive;
mod audit;
mod auth;
mod images;
mod openapi;
mod reviewer;
mod submission_images;
mod submissions;
mod versions;

use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, HeaderValue, Method, Request, StatusCode, Uri},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
};

use axum_governor::{GovernorConfigBuilder, GovernorLayer, Quota, extractor::PeerIp, nz};

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::net::SocketAddr;
use tower_http::services::ServeDir;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

// ==========================================
// APPLICATION STATE
// ==========================================

#[derive(Clone)]
pub(crate) struct AppState {
    pub(crate) db: PgPool,
}

// ==========================================
// ENVIRONMENT CONFIGURATION
// ==========================================

pub(crate) fn is_production_environment() -> Result<bool, StatusCode> {
    match std::env::var("APP_ENV") {
        Ok(value) if value.trim().eq_ignore_ascii_case("development") => Ok(false),

        Ok(value) if value.trim().eq_ignore_ascii_case("production") => Ok(true),

        Ok(_) => {
            tracing::error!("APP_ENV must be either development or production");
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }

        Err(error) => {
            tracing::error!("Unable to read APP_ENV: {error}");
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}

// ==========================================
// CSRF PROTECTION AND HTTP SECURITY
// ==========================================

fn extract_origin(value: &str, origin_only: bool) -> Option<String> {
    let uri = value.parse::<Uri>().ok()?;

    let scheme = uri.scheme_str()?;

    if !matches!(scheme, "http" | "https") {
        return None;
    }

    let authority = uri.authority()?.as_str();

    // Reject URLs containing user information.
    if authority.contains('@') {
        return None;
    }

    // Origin headers must not contain a path, query or other URL data.
    if origin_only {
        if let Some(path_and_query) = uri.path_and_query() {
            if path_and_query.as_str() != "/" {
                return None;
            }
        }
    }

    Some(format!(
        "{}://{}",
        scheme.to_ascii_lowercase(),
        authority.to_ascii_lowercase()
    ))
}

fn configured_app_origin() -> Result<String, StatusCode> {
    let production = is_production_environment()?;

    let configured_origin = match std::env::var("APP_ORIGIN") {
        Ok(value) => value,

        // A development default keeps local setup simple.
        Err(std::env::VarError::NotPresent) if !production => "http://127.0.0.1:3000".to_string(),

        Err(error) => {
            tracing::error!("APP_ORIGIN configuration error: {error}");
            return Err(StatusCode::INTERNAL_SERVER_ERROR);
        }
    };

    extract_origin(&configured_origin, true).ok_or_else(|| {
        tracing::error!("APP_ORIGIN is not a valid application origin");
        StatusCode::INTERNAL_SERVER_ERROR
    })
}

fn is_csrf_request_allowed(headers: &HeaderMap) -> Result<bool, StatusCode> {
    let expected_origin = configured_app_origin()?;

    // Check browser Fetch Metadata.
    // "same-site" is not sufficient because another subdomain
    // can still be controlled by a different application.
    if let Some(site_header) = headers.get("sec-fetch-site") {
        let site = match site_header.to_str() {
            Ok(value) => value,
            Err(_) => return Ok(false),
        };

        if !site.eq_ignore_ascii_case("same-origin") && !site.eq_ignore_ascii_case("none") {
            return Ok(false);
        }
    }

    // Origin is preferred when the browser supplies it.
    if let Some(origin_header) = headers.get("origin") {
        let origin = match origin_header.to_str() {
            Ok(value) => value,
            Err(_) => return Ok(false),
        };

        return Ok(extract_origin(origin, true).as_deref() == Some(expected_origin.as_str()));
    }

    // Use Referer when Origin is not supplied.
    if let Some(referer_header) = headers.get("referer") {
        let referer = match referer_header.to_str() {
            Ok(value) => value,
            Err(_) => return Ok(false),
        };

        return Ok(extract_origin(referer, false).as_deref() == Some(expected_origin.as_str()));
    }

    // Requests without browser-origin metadata are treated as
    // programmatic API requests. SameSite=Lax remains enabled
    // for browser cookies.
    Ok(true)
}

async fn security_middleware(request: Request<Body>, next: Next) -> Response {
    let method = request.method().clone();

    let state_changing =
        method != Method::GET && method != Method::HEAD && method != Method::OPTIONS;

    let is_api_request = request.uri().path().starts_with("/api/");

    let csrf_result = if state_changing {
        is_csrf_request_allowed(request.headers())
    } else {
        Ok(true)
    };

    // Create a response for every outcome.
    // Security headers will be applied afterwards in all cases.
    let mut response = match csrf_result {
        Ok(true) => next.run(request).await,

        Ok(false) => {
            tracing::warn!("Blocked cross-origin state-changing request");
            StatusCode::FORBIDDEN.into_response()
        }

        Err(status) => status.into_response(),
    };

    let headers = response.headers_mut();

    headers.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );

    headers.insert("x-frame-options", HeaderValue::from_static("DENY"));

    headers.insert(
        "referrer-policy",
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );

    headers.insert(
        "permissions-policy",
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );

    // Enforce Content Security Policy
    headers.insert(
        "content-security-policy",
        HeaderValue::from_static(
            "default-src 'self'; \
             base-uri 'self'; \
             object-src 'none'; \
             frame-ancestors 'none'; \
             form-action 'self'; \
             img-src 'self' data: blob:; \
             connect-src 'self'; \
             script-src 'self'; \
             script-src-attr 'none'; \
             style-src 'self' 'unsafe-inline'",
        ),
    );

    if is_api_request {
        headers.insert("cache-control", HeaderValue::from_static("no-store"));
    }

    let production = match is_production_environment() {
        Ok(value) => value,
        Err(status) => return status.into_response(),
    };

    if production {
        headers.insert(
            "strict-transport-security",
            HeaderValue::from_static("max-age=31536000"),
        );
    }

    response
}

// ==========================================
// RESPONSE STRUCTURES
// ==========================================

// Equipment categories
#[derive(Serialize, sqlx::FromRow, utoipa::ToSchema)]
struct EquipmentTypeResponse {
    id: i64,
    code: String,
    name: String,
    description: Option<String>,
}

// Manufacturers
#[derive(Serialize, sqlx::FromRow, utoipa::ToSchema)]
struct ManufacturerResponse {
    id: i64,
    name: String,
    website_url: Option<String>,
}

// Measurement attributes
#[derive(Serialize, sqlx::FromRow, utoipa::ToSchema)]
struct MeasurementAttributeResponse {
    id: i64,
    code: String,
    name: String,
    quantity_type: String,
    canonical_unit_code: String,
    canonical_unit_symbol: String,
}

// Equipment catalogue item
#[derive(Serialize, sqlx::FromRow, utoipa::ToSchema)]
struct EquipmentSummary {
    id: i64,
    name: String,
    model_number: String,
    description: Option<String>,
    status: String,
    current_version: i32,

    manufacturer_id: i64,
    manufacturer_name: String,

    equipment_type_id: i64,
    equipment_type_code: String,
    equipment_type_name: String,
}

// Pagination response
#[derive(Serialize, utoipa::ToSchema)]
struct EquipmentListResponse {
    page: i64,
    per_page: i64,
    total: i64,
    items: Vec<EquipmentSummary>,
}

// Equipment detail base record
#[derive(sqlx::FromRow)]
struct EquipmentDetailRow {
    id: i64,
    name: String,
    model_number: String,
    description: Option<String>,
    status: String,
    current_version: i32,

    manufacturer_id: i64,
    manufacturer_name: String,

    equipment_type_id: i64,
    equipment_type_code: String,
    equipment_type_name: String,
}

// Manufacturer information inside equipment details
#[derive(Serialize, utoipa::ToSchema)]
struct ManufacturerSummary {
    id: i64,
    name: String,
}

// Equipment category inside equipment details
#[derive(Serialize, utoipa::ToSchema)]
struct EquipmentTypeSummary {
    id: i64,
    code: String,
    name: String,
}

// Measurement information for equipment details
#[derive(Serialize, sqlx::FromRow, utoipa::ToSchema)]
struct EquipmentMeasurementResponse {
    id: i64,
    attribute_id: i64,
    attribute_code: String,
    attribute_name: String,
    quantity_type: String,

    #[schema(value_type = f64)]
    #[serde(with = "rust_decimal::serde::arbitrary_precision")]
    value: Decimal,

    canonical_unit_code: String,
    canonical_unit_symbol: String,

    #[schema(value_type = Option<f64>)]
    #[serde(with = "rust_decimal::serde::arbitrary_precision_option")]
    tolerance_plus: Option<Decimal>,

    #[schema(value_type = Option<f64>)]
    #[serde(with = "rust_decimal::serde::arbitrary_precision_option")]
    tolerance_minus: Option<Decimal>,

    notes: Option<String>,
}

// Image metadata
#[derive(Serialize, sqlx::FromRow, utoipa::ToSchema)]
struct EquipmentImageResponse {
    id: i64,
    original_filename: String,
    mime_type: String,
    byte_size: i64,
    is_primary: bool,
    display_order: i32,
    alt_text: Option<String>,
}

// Complete equipment detail response
#[derive(Serialize, utoipa::ToSchema)]
struct EquipmentDetailResponse {
    id: i64,
    name: String,
    model_number: String,
    description: Option<String>,
    status: String,
    current_version: i32,

    manufacturer: ManufacturerSummary,
    equipment_type: EquipmentTypeSummary,

    measurements: Vec<EquipmentMeasurementResponse>,
    images: Vec<EquipmentImageResponse>,
}

// Equipment search and pagination parameters
#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
struct EquipmentListParams {
    search: Option<String>,
    manufacturer_id: Option<i64>,
    equipment_type_id: Option<i64>,
    page: Option<i64>,
    per_page: Option<i64>,
}

// ==========================================
// HEALTH CHECK ENDPOINTS
// ==========================================

#[utoipa::path(
    get,
    path = "/health",
    tag = "System",
    responses(
        (
            status = 200,
            description = "API service is running",
            body = serde_json::Value
        )
    )
)]
async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "ok",
        "service": "measurehub-api"
    }))
}

#[utoipa::path(
    get,
    path = "/db-health",
    tag = "System",
    responses(
        (
            status = 200,
            description = "Database connection is healthy",
            body = serde_json::Value
        ),
        (
            status = 503,
            description = "Database unavailable"
        )
    )
)]
async fn database_health(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let (database_name,): (String,) = sqlx::query_as("SELECT current_database()")
        .fetch_one(&state.db)
        .await
        .map_err(|error| {
            tracing::error!("Database health check failed: {error}");
            StatusCode::SERVICE_UNAVAILABLE
        })?;

    Ok(Json(serde_json::json!({
        "status": "ok",
        "database": database_name
    })))
}

// ==========================================
// EQUIPMENT CATEGORY ENDPOINT
// GET /api/equipment-types
// ==========================================

#[utoipa::path(
    get,
    path = "/api/equipment-types",
    tag = "Reference Data",
    responses(
        (
            status = 200,
            description = "Equipment types retrieved",
            body = Vec<EquipmentTypeResponse>
        ),
        (
            status = 500,
            description = "Internal server error"
        )
    )
)]
async fn list_equipment_types(
    State(state): State<AppState>,
) -> Result<Json<Vec<EquipmentTypeResponse>>, StatusCode> {
    let records = sqlx::query_as::<_, EquipmentTypeResponse>(
        "
            SELECT id, code, name, description
            FROM equipment_types
            WHERE is_active = TRUE
            ORDER BY name
        ",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!("Equipment types query failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(records))
}

// ==========================================
// MANUFACTURER ENDPOINT
// GET /api/manufacturers
// ==========================================

#[utoipa::path(
    get,
    path = "/api/manufacturers",
    tag = "Reference Data",
    responses(
        (
            status = 200,
            description = "Manufacturers retrieved",
            body = Vec<ManufacturerResponse>
        ),
        (
            status = 500,
            description = "Internal server error"
        )
    )
)]
async fn list_manufacturers(
    State(state): State<AppState>,
) -> Result<Json<Vec<ManufacturerResponse>>, StatusCode> {
    let records = sqlx::query_as::<_, ManufacturerResponse>(
        "
            SELECT id, name, website_url
            FROM manufacturers
            ORDER BY name
        ",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!("Manufacturers query failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(records))
}

// ==========================================
// MEASUREMENT ATTRIBUTES ENDPOINT
// GET /api/measurement-attributes
// ==========================================

#[utoipa::path(
    get,
    path = "/api/measurement-attributes",
    tag = "Reference Data",
    responses(
        (
            status = 200,
            description = "Measurement attributes retrieved",
            body = Vec<MeasurementAttributeResponse>
        ),
        (
            status = 500,
            description = "Internal server error"
        )
    )
)]
async fn list_measurement_attributes(
    State(state): State<AppState>,
) -> Result<Json<Vec<MeasurementAttributeResponse>>, StatusCode> {
    let records = sqlx::query_as::<_, MeasurementAttributeResponse>(
        "
            SELECT
                a.id,
                a.code,
                a.name,
                a.quantity_type,
                u.code AS canonical_unit_code,
                u.symbol AS canonical_unit_symbol
            FROM measurement_attributes a
            JOIN units u
                ON u.id = a.canonical_unit_id
            WHERE a.is_active = TRUE
            ORDER BY a.name
        ",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!("Measurement attributes query failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(records))
}

// ==========================================
// EQUIPMENT CATALOGUE ENDPOINT
// GET /api/equipment
// ==========================================

#[utoipa::path(
    get,
    path = "/api/equipment",
    tag = "Equipment Catalogue",
    params(EquipmentListParams),
    responses(
        (
            status = 200,
            description = "Equipment catalogue retrieved",
            body = EquipmentListResponse
        ),
        (
            status = 500,
            description = "Internal server error"
        )
    )
)]
async fn list_equipment(
    State(state): State<AppState>,
    Query(params): Query<EquipmentListParams>,
) -> Result<Json<EquipmentListResponse>, StatusCode> {
    // Prepare search text
    let search_pattern = params
        .search
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| format!("%{value}%"));

    // Apply safe pagination limits
    let page = params.page.unwrap_or(1).clamp(1, 1_000_000_000);
    let per_page = params.per_page.unwrap_or(20).clamp(1, 100);
    let offset = (page - 1) * per_page;

    // Count matching equipment records
    let total = sqlx::query_scalar::<_, i64>(
        "
        SELECT COUNT(*)::BIGINT
        FROM equipment e
        JOIN manufacturers m
            ON m.id = e.manufacturer_id
        WHERE e.status = 'ACTIVE'
          AND (
              $1::TEXT IS NULL
              OR e.name ILIKE $1
              OR e.model_number ILIKE $1
              OR m.name ILIKE $1
          )
          AND (
              $2::BIGINT IS NULL
              OR e.manufacturer_id = $2
          )
          AND (
              $3::BIGINT IS NULL
              OR e.equipment_type_id = $3
          )
        ",
    )
    .bind(search_pattern.as_deref())
    .bind(params.manufacturer_id)
    .bind(params.equipment_type_id)
    .fetch_one(&state.db)
    .await
    .map_err(|error| {
        tracing::error!("Equipment count query failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    // Retrieve the requested page of equipment
    let items = sqlx::query_as::<_, EquipmentSummary>(
        "
            SELECT
                e.id,
                e.name,
                e.model_number,
                e.description,
                e.status,
                e.current_version,

                m.id AS manufacturer_id,
                m.name AS manufacturer_name,

                et.id AS equipment_type_id,
                et.code AS equipment_type_code,
                et.name AS equipment_type_name

            FROM equipment e

            JOIN manufacturers m
                ON m.id = e.manufacturer_id

            JOIN equipment_types et
                ON et.id = e.equipment_type_id

            WHERE e.status = 'ACTIVE'
              AND (
                  $1::TEXT IS NULL
                  OR e.name ILIKE $1
                  OR e.model_number ILIKE $1
                  OR m.name ILIKE $1
              )
              AND (
                  $2::BIGINT IS NULL
                  OR e.manufacturer_id = $2
              )
              AND (
                  $3::BIGINT IS NULL
                  OR e.equipment_type_id = $3
              )

            ORDER BY e.name, e.model_number
            LIMIT $4
            OFFSET $5
        ",
    )
    .bind(search_pattern.as_deref())
    .bind(params.manufacturer_id)
    .bind(params.equipment_type_id)
    .bind(per_page)
    .bind(offset)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!("Equipment list query failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(EquipmentListResponse {
        page,
        per_page,
        total,
        items,
    }))
}

// ==========================================
// INDIVIDUAL EQUIPMENT DETAIL ENDPOINT
// GET /api/equipment/{id}
// ==========================================

#[utoipa::path(
    get,
    path = "/api/equipment/{id}",
    tag = "Equipment Catalogue",
    params(
        (
            "id" = i64,
            Path,
            description = "Equipment record ID"
        )
    ),
    responses(
        (
            status = 200,
            description = "Equipment details retrieved",
            body = EquipmentDetailResponse
        ),
        (
            status = 404,
            description = "Equipment not found"
        ),
        (
            status = 500,
            description = "Internal server error"
        )
    )
)]
async fn get_equipment(
    State(state): State<AppState>,
    Path(equipment_id): Path<i64>,
) -> Result<Json<EquipmentDetailResponse>, StatusCode> {
    // Retrieve the main equipment record
    let equipment = sqlx::query_as::<_, EquipmentDetailRow>(
        "
            SELECT
                e.id,
                e.name,
                e.model_number,
                e.description,
                e.status,
                e.current_version,

                m.id AS manufacturer_id,
                m.name AS manufacturer_name,

                et.id AS equipment_type_id,
                et.code AS equipment_type_code,
                et.name AS equipment_type_name

            FROM equipment e

            JOIN manufacturers m
                ON m.id = e.manufacturer_id

            JOIN equipment_types et
                ON et.id = e.equipment_type_id

            WHERE e.id = $1
              AND e.status = 'ACTIVE'
        ",
    )
    .bind(equipment_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|error| {
        tracing::error!("Equipment detail query failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?
    .ok_or(StatusCode::NOT_FOUND)?;

    // Retrieve equipment measurements
    let measurements = sqlx::query_as::<_, EquipmentMeasurementResponse>(
        "
            SELECT
                em.id,
                em.attribute_id,
                a.code AS attribute_code,
                a.name AS attribute_name,
                a.quantity_type,
                em.value,
                u.code AS canonical_unit_code,
                u.symbol AS canonical_unit_symbol,
                em.tolerance_plus,
                em.tolerance_minus,
                em.notes

            FROM equipment_measurements em

            JOIN measurement_attributes a
                ON a.id = em.attribute_id

            JOIN units u
                ON u.id = a.canonical_unit_id

            WHERE em.equipment_id = $1
            ORDER BY a.name
        ",
    )
    .bind(equipment_id)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!("Equipment measurements query failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    // Retrieve image information
    let images = sqlx::query_as::<_, EquipmentImageResponse>(
        "
            SELECT
                id,
                original_filename,
                mime_type,
                byte_size,
                is_primary,
                display_order,
                alt_text

            FROM equipment_images

            WHERE equipment_id = $1
            ORDER BY display_order, id
        ",
    )
    .bind(equipment_id)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!("Equipment images query failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    // Assemble the complete response
    let response = EquipmentDetailResponse {
        id: equipment.id,
        name: equipment.name,
        model_number: equipment.model_number,
        description: equipment.description,
        status: equipment.status,
        current_version: equipment.current_version,

        manufacturer: ManufacturerSummary {
            id: equipment.manufacturer_id,
            name: equipment.manufacturer_name,
        },

        equipment_type: EquipmentTypeSummary {
            id: equipment.equipment_type_id,
            code: equipment.equipment_type_code,
            name: equipment.equipment_type_name,
        },

        measurements,
        images,
    };

    Ok(Json(response))
}

// ==========================================
// MAIN APPLICATION
// ==========================================

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Load environment variables
    dotenvy::dotenv().ok();

    // Initialize logging
    tracing_subscriber::fmt().with_env_filter("info").init();

    // Read database connection details
    let database_url = std::env::var("DATABASE_URL")?;

    // Connect to PostgreSQL
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await?;

    tracing::info!("Connected to PostgreSQL successfully");

    let state = AppState { db: pool };

    let auth_rate_limit = GovernorConfigBuilder::default()
        .with_extractor(PeerIp::default())
        .expect_connect_info()
        .quota_default(Quota::requests_per_minute(nz!(20u32)))
        .finish()
        .expect("Authentication rate limit configuration must be valid");

    let auth_routes = Router::new()
        .route("/register", post(auth::register))
        .route("/login", post(auth::login))
        .route("/me", get(auth::me))
        .route("/logout", post(auth::logout))
        .route("/reviewer-access", post(auth::activate_reviewer))
        .layer(GovernorLayer::new(auth_rate_limit));

    let app = Router::new()
        // Swagger UI and OpenAPI specification
        .merge(
            SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", openapi::ApiDoc::openapi()),
        )
        .nest("/api/auth", auth_routes)
        // Health checks
        .route("/health", get(health))
        .route("/db-health", get(database_health))
        // Reference data
        .route("/api/equipment-types", get(list_equipment_types))
        .route("/api/manufacturers", get(list_manufacturers))
        .route(
            "/api/measurement-attributes",
            get(list_measurement_attributes),
        )
        // Equipment catalogue
        .route("/api/equipment", get(list_equipment))
        .route("/api/equipment/{id}", get(get_equipment))
        .route(
            "/api/equipment/{id}/archive",
            post(archive::archive_equipment),
        )
        .route(
            "/api/equipment/{id}/edit-requests",
            post(submissions::create_edit_request),
        )
        // Equipment submissions
        .route("/api/submissions", post(submissions::create_submission))
        .route(
            "/api/submissions/with-images",
            post(submissions::create_submission_with_images)
                .layer(DefaultBodyLimit::max(52 * 1024 * 1024)),
        )
        .route(
            "/api/submissions/mine",
            get(submissions::list_my_submissions),
        )
        // Reviewer operations
        .route("/api/review/submissions", get(reviewer::list_review_queue))
        .route(
            "/api/review/submissions/{id}/decision",
            post(reviewer::decide_submission),
        )
        .route(
            "/api/review/submissions/{id}/images",
            get(submission_images::list_review_submission_images),
        )
        .route(
            "/api/review/submissions/{submission_id}/images/{image_id}/file",
            get(submission_images::get_review_submission_image_file),
        )
        // Administrator audit log
        .route("/api/admin/audit-events", get(audit::list_audit_events))
        .route(
            "/api/submissions/{id}/revisions",
            post(submissions::revise_submission),
        )
        // Equipment version history
        .route(
            "/api/equipment/{id}/versions",
            get(versions::list_equipment_versions),
        )
        // Equipment image listing and upload
        .route(
            "/api/equipment/{id}/images",
            get(images::list_equipment_images).post(images::upload_equipment_image),
        )
        // Set primary equipment image
        .route(
            "/api/equipment/{equipment_id}/images/{image_id}/primary",
            put(images::set_primary_image),
        )
        // Delete equipment image
        .route(
            "/api/equipment/{equipment_id}/images/{image_id}",
            delete(images::delete_equipment_image),
        )
        // Reorder equipment images
        .route(
            "/api/equipment/{id}/images/reorder",
            put(images::reorder_equipment_images),
        )
        .route(
            "/api/submissions/{id}/revisions/with-images",
            post(submissions::revise_submission_with_images)
                .layer(DefaultBodyLimit::max(52 * 1024 * 1024)),
        )
        .route(
            "/api/equipment/{id}/edit-requests/with-images",
            post(submissions::create_edit_request_with_images)
                .layer(DefaultBodyLimit::max(52 * 1024 * 1024)),
        )
        // Serve uploaded images
        .nest_service("/uploads", ServeDir::new("uploads"))
        // Allow 10 MB images plus multipart overhead
        .layer(DefaultBodyLimit::max(11 * 1024 * 1024))
        // Application state
        .with_state(state)
        // Serve frontend files
        .fallback_service(ServeDir::new("frontend"))
        // Apply CSRF checks and security headers to all responses
        .layer(middleware::from_fn(security_middleware));

    // Start the HTTP server
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;

    tracing::info!("MeasureHub API listening on port 3000");

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;

    Ok(())
}
