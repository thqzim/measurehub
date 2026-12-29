use axum::{
    Json as AxumJson,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};

use serde::Deserialize;
use serde_json::json;

use sqlx::{FromRow, types::Json as SqlxJson};

use crate::{AppState, auth};

// ==========================================
// REQUEST STRUCTURE
// ==========================================

#[derive(Deserialize)]
pub struct ArchiveEquipmentRequest {
    pub reason: String,
}

// ==========================================
// DATABASE STRUCTURE
// ==========================================

#[derive(FromRow)]
struct EquipmentToArchive {
    name: String,
    model_number: String,
    status: String,
    current_version: i32,
}

// ==========================================
// REVIEWER AUTHORIZATION
// ==========================================

async fn require_equipment_archiver(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<auth::AuthUserResponse, StatusCode> {
    let user = auth::require_authenticated_user(&state.db, headers).await?;

    if !user.role.eq_ignore_ascii_case("REVIEWER") && !user.role.eq_ignore_ascii_case("ADMIN") {
        return Err(StatusCode::FORBIDDEN);
    }

    Ok(user)
}

// ==========================================
// DATABASE ERROR HANDLING
// ==========================================

fn map_db_error(error: sqlx::Error) -> StatusCode {
    tracing::error!("Equipment archiving database operation failed: {error}");

    StatusCode::INTERNAL_SERVER_ERROR
}

// ==========================================
// ARCHIVE EQUIPMENT
// POST /api/equipment/{id}/archive
// ==========================================

pub async fn archive_equipment(
    State(state): State<AppState>,
    Path(equipment_id): Path<i64>,
    headers: HeaderMap,
    AxumJson(payload): AxumJson<ArchiveEquipmentRequest>,
) -> Result<AxumJson<serde_json::Value>, StatusCode> {
    // 1. Authenticate and authorize the user.

    let user = require_equipment_archiver(&state, &headers).await?;

    // 2. Validate the archiving reason.

    let reason = payload.reason.trim();

    let reason_length = reason.chars().count();

    if !(10..=1000).contains(&reason_length) {
        return Err(StatusCode::BAD_REQUEST);
    }

    // 3. Begin database transaction.

    let mut tx = state.db.begin().await.map_err(map_db_error)?;

    // 4. Lock the equipment record.

    let equipment = sqlx::query_as::<_, EquipmentToArchive>(
        r#"
            SELECT
                name,
                model_number,
                status,
                current_version
            FROM equipment
            WHERE id = $1
            FOR UPDATE
            "#,
    )
    .bind(equipment_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db_error)?
    .ok_or(StatusCode::NOT_FOUND)?;

    // 5. Prevent repeated archiving.

    if !equipment.status.eq_ignore_ascii_case("ACTIVE") {
        return Err(StatusCode::CONFLICT);
    }

    // 6. Change the equipment status.

    sqlx::query(
        r#"
        UPDATE equipment
        SET
            status = 'ARCHIVED',
            updated_at = CURRENT_TIMESTAMP
        WHERE id = $1
        "#,
    )
    .bind(equipment_id)
    .execute(&mut *tx)
    .await
    .map_err(map_db_error)?;

    // 7. Record the archive operation in the audit trail.

    sqlx::query(
        r#"
        INSERT INTO audit_events (
            actor_user_id,
            action,
            entity_type,
            entity_id,
            details
        )
        VALUES ($1, $2, $3, $4, $5)
        "#,
    )
    .bind(user.id)
    .bind("EQUIPMENT_ARCHIVED")
    .bind("EQUIPMENT")
    .bind(equipment_id)
    .bind(SqlxJson(json!({
        "equipment_name": &equipment.name,
        "model_number": &equipment.model_number,
        "previous_status": &equipment.status,
        "new_status": "ARCHIVED",
        "current_version": equipment.current_version,
        "reason": reason
    })))
    .execute(&mut *tx)
    .await
    .map_err(map_db_error)?;

    // 8. Commit both changes together.

    tx.commit().await.map_err(map_db_error)?;

    // 9. Return confirmation.

    Ok(AxumJson(json!({
        "success": true,
        "equipment_id": equipment_id,
        "status": "ARCHIVED"
    })))
}
