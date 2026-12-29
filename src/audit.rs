use axum::{
    Json,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, types::Json as SqlxJson};

use crate::{AppState, auth};

// ==========================================
// QUERY PARAMETERS
// ==========================================

#[derive(Deserialize)]
pub struct AuditQuery {
    pub page: Option<i64>,
    pub per_page: Option<i64>,
    pub action: Option<String>,
    pub entity_type: Option<String>,
    pub search: Option<String>,
}

// ==========================================
// DATABASE ROW
// ==========================================

#[derive(FromRow)]
struct AuditEventRow {
    id: i64,
    actor_user_id: Option<i64>,
    actor_name: Option<String>,
    actor_email: Option<String>,
    action: String,
    entity_type: String,
    entity_id: Option<i64>,
    details: SqlxJson<Value>,
    created_at: String,
}

// ==========================================
// RESPONSE
// ==========================================

#[derive(Serialize)]
pub struct AuditEventItem {
    pub id: i64,
    pub actor_user_id: Option<i64>,
    pub actor_name: Option<String>,
    pub actor_email: Option<String>,
    pub action: String,
    pub entity_type: String,
    pub entity_id: Option<i64>,
    pub details: Value,
    pub created_at: String,
}

#[derive(Serialize)]
pub struct AuditLogResponse {
    pub page: i64,
    pub per_page: i64,
    pub total: i64,
    pub items: Vec<AuditEventItem>,
}

// ==========================================
// ADMIN AUTHORIZATION
// ==========================================

async fn require_admin(state: &AppState, headers: &HeaderMap) -> Result<(), StatusCode> {
    let user = auth::require_authenticated_user(&state.db, headers).await?;

    if !user.role.eq_ignore_ascii_case("ADMIN") {
        return Err(StatusCode::FORBIDDEN);
    }

    Ok(())
}

// ==========================================
// GET AUDIT EVENTS
// GET /api/admin/audit-events
// ==========================================

pub async fn list_audit_events(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AuditQuery>,
) -> Result<Json<AuditLogResponse>, StatusCode> {
    require_admin(&state, &headers).await?;

    let page = query.page.unwrap_or(1).clamp(1, 1_000_000);

    let per_page = query.per_page.unwrap_or(50).clamp(10, 100);

    let offset = (page - 1) * per_page;

    let action = query
        .action
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(|v| format!("%{}%", v));

    let entity_type = query
        .entity_type
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(|v| format!("%{}%", v));

    let search = query
        .search
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(|v| format!("%{}%", v));

    if action.as_ref().is_some_and(|v| v.len() > 205)
        || entity_type.as_ref().is_some_and(|v| v.len() > 205)
        || search.as_ref().is_some_and(|v| v.len() > 205)
    {
        return Err(StatusCode::BAD_REQUEST);
    }

    let total = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COUNT(*)::BIGINT
        FROM audit_events ae
        LEFT JOIN users u
            ON u.id = ae.actor_user_id
        WHERE
            ($1::TEXT IS NULL OR ae.action ILIKE $1)
            AND
            ($2::TEXT IS NULL OR ae.entity_type ILIKE $2)
            AND
            (
                $3::TEXT IS NULL
                OR ae.entity_id::TEXT ILIKE $3
                OR u.name ILIKE $3
                OR u.email ILIKE $3
            )
        "#,
    )
    .bind(action.as_deref())
    .bind(entity_type.as_deref())
    .bind(search.as_deref())
    .fetch_one(&state.db)
    .await
    .map_err(|error| {
        tracing::error!("Audit event count failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let rows = sqlx::query_as::<_, AuditEventRow>(
        r#"
        SELECT
            ae.id,
            ae.actor_user_id,
            u.name AS actor_name,
            u.email AS actor_email,
            ae.action,
            ae.entity_type,
            ae.entity_id,
            ae.details,
            ae.created_at::TEXT AS created_at

        FROM audit_events ae

        LEFT JOIN users u
            ON u.id = ae.actor_user_id

        WHERE
            ($1::TEXT IS NULL OR ae.action ILIKE $1)
            AND
            ($2::TEXT IS NULL OR ae.entity_type ILIKE $2)
            AND
            (
                $3::TEXT IS NULL
                OR ae.entity_id::TEXT ILIKE $3
                OR u.name ILIKE $3
                OR u.email ILIKE $3
            )

        ORDER BY ae.created_at DESC, ae.id DESC

        LIMIT $4
        OFFSET $5
        "#,
    )
    .bind(action.as_deref())
    .bind(entity_type.as_deref())
    .bind(search.as_deref())
    .bind(per_page)
    .bind(offset)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!("Audit event query failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let items = rows
        .into_iter()
        .map(|row| AuditEventItem {
            id: row.id,
            actor_user_id: row.actor_user_id,
            actor_name: row.actor_name,
            actor_email: row.actor_email,
            action: row.action,
            entity_type: row.entity_type,
            entity_id: row.entity_id,
            details: row.details.0,
            created_at: row.created_at,
        })
        .collect();

    Ok(Json(AuditLogResponse {
        page,
        per_page,
        total,
        items,
    }))
}
