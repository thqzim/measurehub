use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};

use serde::Serialize;
use serde_json::Value;
use sqlx::{FromRow, types::Json as SqlxJson};

use crate::AppState;

// ==========================================
// DATABASE ROW
// ==========================================

#[derive(FromRow)]
struct EquipmentVersionRow {
    version_number: i32,
    snapshot: SqlxJson<Value>,
    created_at: String,
}

// ==========================================
// PUBLIC RESPONSE
// ==========================================

#[derive(Serialize)]
pub struct EquipmentVersionResponse {
    pub version_number: i32,
    pub snapshot: Value,
    pub created_at: String,
}

// ==========================================
// LIST EQUIPMENT VERSION HISTORY
// GET /api/equipment/{id}/versions
// ==========================================

pub async fn list_equipment_versions(
    State(state): State<AppState>,
    Path(equipment_id): Path<i64>,
) -> Result<Json<Vec<EquipmentVersionResponse>>, StatusCode> {
    if equipment_id <= 0 {
        return Err(StatusCode::BAD_REQUEST);
    }

    // Only expose version history for active catalogue equipment.
    let exists = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM equipment
            WHERE id = $1
              AND status = 'ACTIVE'
        )
        "#,
    )
    .bind(equipment_id)
    .fetch_one(&state.db)
    .await
    .map_err(|error| {
        tracing::error!("Equipment existence check failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    if !exists {
        return Err(StatusCode::NOT_FOUND);
    }

    // Return only public equipment history information.
    // Internal reviewer and submission metadata are excluded.
    let rows = sqlx::query_as::<_, EquipmentVersionRow>(
        r#"
        SELECT
            ev.version_number,
            ev.snapshot,
            ev.created_at::text AS created_at
        FROM equipment_versions ev
        JOIN equipment e
            ON e.id = ev.equipment_id
        WHERE ev.equipment_id = $1
          AND e.status = 'ACTIVE'
        ORDER BY ev.version_number DESC
        "#,
    )
    .bind(equipment_id)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!("Equipment version query failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let versions = rows
        .into_iter()
        .map(|row| EquipmentVersionResponse {
            version_number: row.version_number,
            snapshot: row.snapshot.0,
            created_at: row.created_at,
        })
        .collect();

    Ok(Json(versions))
}
