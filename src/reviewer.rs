use axum::{
    Json as AxumJson,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as SqlxJson};

use crate::{AppState, auth, submission_images, submissions::NewEquipmentSubmission};

// ==========================================
// RESPONSE STRUCTURES
// ==========================================

#[derive(Serialize)]
pub struct ReviewQueueItem {
    pub id: i64,
    pub submission_type: String,
    pub status: String,
    pub revision_number: i32,
    pub created_at: String,
    pub equipment_id: Option<i64>,
    pub equipment_name: String,
    pub model_number: String,
    pub manufacturer_name: Option<String>,
    pub equipment_type_name: Option<String>,
    pub submitter_name: String,
    pub submitter_email: String,
    pub submitter_comment: Option<String>,
    pub proposed_data: Value,
}

#[derive(Deserialize)]
pub struct ReviewDecisionRequest {
    pub decision: String,
    pub comments: Option<String>,
}

#[derive(Serialize)]
pub struct ReviewDecisionResponse {
    pub submission_id: i64,
    pub status: String,
    pub resulting_equipment_id: Option<i64>,
}

// ==========================================
// DATABASE ROW STRUCTURES
// ==========================================

#[derive(FromRow)]
struct ReviewQueueRow {
    id: i64,
    submission_type: String,
    status: String,
    revision_number: i32,
    created_at: String,
    equipment_id: Option<i64>,
    equipment_name: String,
    model_number: String,
    manufacturer_name: Option<String>,
    equipment_type_name: Option<String>,
    submitter_name: String,
    submitter_email: String,
    submitter_comment: Option<String>,
    proposed_data: SqlxJson<Value>,
}

#[derive(FromRow)]
struct LockedSubmission {
    submission_type: String,
    status: String,
    equipment_id: Option<i64>,
    revision_number: i32,
    proposed_data: SqlxJson<Value>,
    submitter_comment: Option<String>,
}

// ==========================================
// HELPERS
// ==========================================

async fn require_reviewer(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<auth::AuthUserResponse, StatusCode> {
    let user = auth::require_authenticated_user(&state.db, headers).await?;

    if !user.role.eq_ignore_ascii_case("REVIEWER") && !user.role.eq_ignore_ascii_case("ADMIN") {
        return Err(StatusCode::FORBIDDEN);
    }

    Ok(user)
}

fn map_db_error(error: sqlx::Error) -> StatusCode {
    if let Some(db_error) = error.as_database_error() {
        if db_error.code().as_deref() == Some("23505") {
            return StatusCode::CONFLICT;
        }
    }

    StatusCode::INTERNAL_SERVER_ERROR
}

// ==========================================
// GET REVIEW QUEUE
// ==========================================

pub async fn list_review_queue(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<AxumJson<Vec<ReviewQueueItem>>, StatusCode> {
    require_reviewer(&state, &headers).await?;

    let rows = sqlx::query_as::<_, ReviewQueueRow>(
        r#"
        SELECT
            s.id,
            s.submission_type,
            s.status,
            r.revision_number,
            s.created_at::text AS created_at,
            s.equipment_id,

            COALESCE(r.proposed_data->>'name', e.name, '') AS equipment_name,
            COALESCE(r.proposed_data->>'model_number', e.model_number, '') AS model_number,

            m.name AS manufacturer_name,
            et.name AS equipment_type_name,

            u.name AS submitter_name,
            u.email AS submitter_email,

            r.submitter_comment,
            r.proposed_data

        FROM equipment_submissions s

        JOIN users u
            ON u.id = s.submitted_by

        JOIN LATERAL (
            SELECT
                revision_number,
                proposed_data,
                submitter_comment
            FROM equipment_submission_revisions
            WHERE submission_id = s.id
            ORDER BY revision_number DESC
            LIMIT 1
        ) r ON TRUE

        LEFT JOIN equipment e
            ON e.id = s.equipment_id

        LEFT JOIN manufacturers m
            ON m.id = NULLIF(
                r.proposed_data->>'manufacturer_id',
                ''
            )::BIGINT

        LEFT JOIN equipment_types et
            ON et.id = NULLIF(
                r.proposed_data->>'equipment_type_id',
                ''
            )::BIGINT

        WHERE s.status IN ('PENDING', 'IN_REVIEW')

        ORDER BY s.created_at ASC, s.id ASC
        "#,
    )
    .fetch_all(&state.db)
    .await
    .map_err(map_db_error)?;

    let items = rows
        .into_iter()
        .map(|row| ReviewQueueItem {
            id: row.id,
            submission_type: row.submission_type,
            status: row.status,
            revision_number: row.revision_number,
            created_at: row.created_at,
            equipment_id: row.equipment_id,
            equipment_name: row.equipment_name,
            model_number: row.model_number,
            manufacturer_name: row.manufacturer_name,
            equipment_type_name: row.equipment_type_name,
            submitter_name: row.submitter_name,
            submitter_email: row.submitter_email,
            submitter_comment: row.submitter_comment,
            proposed_data: row.proposed_data.0,
        })
        .collect();

    Ok(AxumJson(items))
}

// ==========================================
// REVIEW A SUBMISSION
// ==========================================

pub async fn decide_submission(
    State(state): State<AppState>,
    Path(submission_id): Path<i64>,
    headers: HeaderMap,
    AxumJson(payload): AxumJson<ReviewDecisionRequest>,
) -> Result<(StatusCode, AxumJson<ReviewDecisionResponse>), StatusCode> {
    let reviewer = require_reviewer(&state, &headers).await?;

    let decision = payload.decision.trim().to_ascii_uppercase();

    if !["APPROVED", "REJECTED", "NEEDS_CHANGES"].contains(&decision.as_str()) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let comments = payload
        .comments
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);

    if comments
        .as_ref()
        .is_some_and(|value| value.chars().count() > 2000)
    {
        return Err(StatusCode::BAD_REQUEST);
    }

    if decision != "APPROVED" && comments.is_none() {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = state.db.begin().await.map_err(map_db_error)?;

    let mut promoted_file_cleanup = submission_images::PromotionFileCleanup::default();

    let mut staged_image_paths_to_remove = Vec::new();

    // Lock the submission so two reviewers cannot approve it simultaneously.
    let submission = sqlx::query_as::<_, LockedSubmission>(
        r#"
        SELECT
            s.submission_type,
            s.status,
            s.equipment_id,
            r.revision_number,
            r.proposed_data,
            r.submitter_comment

        FROM equipment_submissions s

        JOIN LATERAL (
            SELECT
                revision_number,
                proposed_data,
                submitter_comment
            FROM equipment_submission_revisions
            WHERE submission_id = s.id
            ORDER BY revision_number DESC
            LIMIT 1
        ) r ON TRUE

        WHERE s.id = $1

        FOR UPDATE OF s
        "#,
    )
    .bind(submission_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db_error)?
    .ok_or(StatusCode::NOT_FOUND)?;

    if submission.status != "PENDING" && submission.status != "IN_REVIEW" {
        return Err(StatusCode::CONFLICT);
    }

    let mut response_equipment_id: Option<i64> = None;
    let mut database_resulting_equipment_id: Option<i64> = None;

    // ======================================
    // APPROVAL PROCESS
    // ======================================

    if decision == "APPROVED" {
        let proposed: NewEquipmentSubmission =
            serde_json::from_value(submission.proposed_data.0.clone())
                .map_err(|_| StatusCode::BAD_REQUEST)?;

        let snapshot =
            serde_json::to_value(&proposed).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        match submission.submission_type.as_str() {
            // ----------------------------------
            // NEW EQUIPMENT
            // ----------------------------------
            "NEW" => {
                let equipment_id = sqlx::query_scalar::<_, i64>(
                    r#"
                    INSERT INTO equipment (
                        manufacturer_id,
                        equipment_type_id,
                        name,
                        model_number,
                        description,
                        status,
                        current_version
                    )
                    VALUES ($1, $2, $3, $4, $5, 'ACTIVE', 1)
                    RETURNING id
                    "#,
                )
                .bind(proposed.manufacturer_id)
                .bind(proposed.equipment_type_id)
                .bind(&proposed.name)
                .bind(&proposed.model_number)
                .bind(proposed.description.as_deref())
                .fetch_one(&mut *tx)
                .await
                .map_err(map_db_error)?;

                for measurement in &proposed.measurements {
                    sqlx::query(
                        r#"
                        INSERT INTO equipment_measurements (
                            equipment_id,
                            attribute_id,
                            value,
                            tolerance_plus,
                            tolerance_minus,
                            notes
                        )
                        VALUES ($1, $2, $3, $4, $5, $6)
                        "#,
                    )
                    .bind(equipment_id)
                    .bind(measurement.attribute_id)
                    .bind(measurement.value)
                    .bind(measurement.tolerance_plus)
                    .bind(measurement.tolerance_minus)
                    .bind(measurement.notes.as_deref())
                    .execute(&mut *tx)
                    .await
                    .map_err(map_db_error)?;
                }

                sqlx::query(
                    r#"
                    INSERT INTO equipment_versions (
                        equipment_id,
                        version_number,
                        snapshot,
                        changed_by,
                        source_submission_id,
                        change_reason
                    )
                    VALUES ($1, 1, $2, $3, $4, $5)
                    "#,
                )
                .bind(equipment_id)
                .bind(SqlxJson(snapshot))
                .bind(reviewer.id)
                .bind(submission_id)
                .bind(submission.submitter_comment.as_deref())
                .execute(&mut *tx)
                .await
                .map_err(map_db_error)?;

                response_equipment_id = Some(equipment_id);
                database_resulting_equipment_id = Some(equipment_id);
            }

            // ----------------------------------
            // EDIT EXISTING EQUIPMENT
            // ----------------------------------
            "EDIT" => {
                let equipment_id = submission.equipment_id.ok_or(StatusCode::BAD_REQUEST)?;

                let expected_version = submission
                    .proposed_data
                    .0
                    .get("expected_version")
                    .and_then(Value::as_i64)
                    .and_then(|value| i32::try_from(value).ok())
                    .ok_or(StatusCode::BAD_REQUEST)?;

                // Lock the equipment record and read its current version.
                let current = sqlx::query_as::<_, (i32, String)>(
                    r#"
                    SELECT current_version, status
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

                let (current_version, equipment_status) = current;

                if !equipment_status.eq_ignore_ascii_case("ACTIVE") {
                    return Err(StatusCode::CONFLICT);
                }

                if current_version != expected_version {
                    return Err(StatusCode::CONFLICT);
                }

                let new_version = current_version.checked_add(1).ok_or(StatusCode::CONFLICT)?;

                sqlx::query(
                    r#"
                    UPDATE equipment
                    SET
                        manufacturer_id = $1,
                        equipment_type_id = $2,
                        name = $3,
                        model_number = $4,
                        description = $5,
                        current_version = $6,
                        updated_at = CURRENT_TIMESTAMP
                    WHERE id = $7
                    "#,
                )
                .bind(proposed.manufacturer_id)
                .bind(proposed.equipment_type_id)
                .bind(&proposed.name)
                .bind(&proposed.model_number)
                .bind(proposed.description.as_deref())
                .bind(new_version)
                .bind(equipment_id)
                .execute(&mut *tx)
                .await
                .map_err(map_db_error)?;

                sqlx::query("DELETE FROM equipment_measurements WHERE equipment_id = $1")
                    .bind(equipment_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(map_db_error)?;

                for measurement in &proposed.measurements {
                    sqlx::query(
                        r#"
                        INSERT INTO equipment_measurements (
                            equipment_id,
                            attribute_id,
                            value,
                            tolerance_plus,
                            tolerance_minus,
                            notes
                        )
                        VALUES ($1, $2, $3, $4, $5, $6)
                        "#,
                    )
                    .bind(equipment_id)
                    .bind(measurement.attribute_id)
                    .bind(measurement.value)
                    .bind(measurement.tolerance_plus)
                    .bind(measurement.tolerance_minus)
                    .bind(measurement.notes.as_deref())
                    .execute(&mut *tx)
                    .await
                    .map_err(map_db_error)?;
                }

                sqlx::query(
                    r#"
                    INSERT INTO equipment_versions (
                        equipment_id,
                        version_number,
                        snapshot,
                        changed_by,
                        source_submission_id,
                        change_reason
                    )
                    VALUES ($1, $2, $3, $4, $5, $6)
                    "#,
                )
                .bind(equipment_id)
                .bind(new_version)
                .bind(SqlxJson(snapshot))
                .bind(reviewer.id)
                .bind(submission_id)
                .bind(submission.submitter_comment.as_deref())
                .execute(&mut *tx)
                .await
                .map_err(map_db_error)?;

                response_equipment_id = Some(equipment_id);
            }

            _ => return Err(StatusCode::BAD_REQUEST),
        }

        // Promote photographs for both NEW and EDIT submissions.
        if let Some(equipment_id) = response_equipment_id {
            staged_image_paths_to_remove = submission_images::promote_submission_images(
                &mut tx,
                submission_id,
                equipment_id,
                reviewer.id,
                &mut promoted_file_cleanup,
            )
            .await?;
        }
    }

    // ======================================
    // RECORD REVIEW DECISION
    // ======================================

    sqlx::query(
        r#"
        INSERT INTO submission_reviews (
            submission_id,
            revision_number,
            reviewer_id,
            decision,
            comments
        )
        VALUES ($1, $2, $3, $4, $5)
        "#,
    )
    .bind(submission_id)
    .bind(submission.revision_number)
    .bind(reviewer.id)
    .bind(&decision)
    .bind(comments.as_deref())
    .execute(&mut *tx)
    .await
    .map_err(map_db_error)?;

    sqlx::query(
        r#"
        UPDATE equipment_submissions
        SET
            status = $1,
            assigned_reviewer_id = $2,
            resulting_equipment_id = COALESCE($3, resulting_equipment_id),
            updated_at = CURRENT_TIMESTAMP
        WHERE id = $4
        "#,
    )
    .bind(&decision)
    .bind(reviewer.id)
    .bind(database_resulting_equipment_id)
    .bind(submission_id)
    .execute(&mut *tx)
    .await
    .map_err(map_db_error)?;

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
    .bind(reviewer.id)
    .bind("SUBMISSION_REVIEWED")
    .bind("EQUIPMENT_SUBMISSION")
    .bind(submission_id)
    .bind(SqlxJson(json!({
        "decision": decision,
        "comments": comments,
        "submission_type": submission.submission_type,
        "equipment_id": submission.equipment_id,
        "resulting_equipment_id": response_equipment_id
    })))
    .execute(&mut *tx)
    .await
    .map_err(map_db_error)?;

    tx.commit().await.map_err(map_db_error)?;

    promoted_file_cleanup.mark_committed();

    for path in staged_image_paths_to_remove {
        if let Err(error) = tokio::fs::remove_file(&path).await {
            tracing::warn!(
                "Unable to remove promoted submission image {:?}: {}",
                path,
                error
            );
        }
    }

    // Once a submission is finally approved or rejected,
    // remove any remaining private, unpublished photographs.
    // Keep them when the reviewer requests changes.
    if decision == "APPROVED" || decision == "REJECTED" {
        submission_images::cleanup_unpromoted_staged_files(&state, submission_id).await;
    }

    Ok((
        StatusCode::OK,
        AxumJson(ReviewDecisionResponse {
            submission_id,
            status: decision,
            resulting_equipment_id: response_equipment_id,
        }),
    ))
}
