use axum::{
    Json as AxumJson,
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::Response,
};

use serde::Serialize;
use serde_json::json;
use sqlx::{Postgres, Transaction, types::Json as SqlxJson};

use std::path::{Component, Path as FsPath, PathBuf};
use uuid::Uuid;

use crate::{AppState, auth};

const PRIVATE_UPLOAD_DIRECTORY: &str = "submission_uploads";
const PUBLIC_UPLOAD_DIRECTORY: &str = "uploads";

// ==========================================
// RESPONSE
// ==========================================

#[derive(Serialize)]
pub struct ReviewSubmissionImageResponse {
    pub id: i64,
    pub original_filename: String,
    pub mime_type: String,
    pub byte_size: i64,
    pub alt_text: Option<String>,
    pub url: String,
}

// ==========================================
// AUTHORIZATION
// ==========================================

async fn require_reviewer(state: &AppState, headers: &HeaderMap) -> Result<(), StatusCode> {
    let user = auth::require_authenticated_user(&state.db, headers).await?;

    if !user.role.eq_ignore_ascii_case("REVIEWER") && !user.role.eq_ignore_ascii_case("ADMIN") {
        return Err(StatusCode::FORBIDDEN);
    }

    Ok(())
}

// ==========================================
// HELPERS
// ==========================================

fn map_db_error(error: sqlx::Error) -> StatusCode {
    tracing::error!("Submission image database operation failed: {error}");

    StatusCode::INTERNAL_SERVER_ERROR
}

fn safe_storage_path(directory: &str, storage_key: &str) -> Result<PathBuf, StatusCode> {
    let relative = FsPath::new(storage_key);

    if relative.components().count() != 1
        || !matches!(relative.components().next(), Some(Component::Normal(_)))
    {
        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    }

    Ok(FsPath::new(directory).join(relative))
}

// ==========================================
// REVIEWER IMAGE LIST
// GET /api/review/submissions/{id}/images
// ==========================================

pub async fn list_review_submission_images(
    State(state): State<AppState>,
    Path(submission_id): Path<i64>,
    headers: HeaderMap,
) -> Result<AxumJson<Vec<ReviewSubmissionImageResponse>>, StatusCode> {
    require_reviewer(&state, &headers).await?;

    let exists = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM equipment_submissions
            WHERE id = $1
              AND status IN ('PENDING', 'IN_REVIEW')
        )
        "#,
    )
    .bind(submission_id)
    .fetch_one(&state.db)
    .await
    .map_err(map_db_error)?;

    if !exists {
        return Err(StatusCode::NOT_FOUND);
    }

    let rows = sqlx::query_as::<_, (i64, String, String, i64, Option<String>)>(
        r#"
        SELECT
            id,
            original_filename,
            mime_type,
            byte_size,
            alt_text
        FROM submission_images
        WHERE submission_id = $1
                AND revision_number = (
      SELECT MAX(revision_number)
      FROM submission_images
      WHERE submission_id = $1
  )
        ORDER BY id
        "#,
    )
    .bind(submission_id)
    .fetch_all(&state.db)
    .await
    .map_err(map_db_error)?;

    let images = rows
        .into_iter()
        .map(|(id, original_filename, mime_type, byte_size, alt_text)| {
            ReviewSubmissionImageResponse {
                id,
                original_filename,
                mime_type,
                byte_size,
                alt_text,
                url: format!("/api/review/submissions/{submission_id}/images/{id}/file"),
            }
        })
        .collect();

    Ok(AxumJson(images))
}

// ==========================================
// PRIVATE IMAGE FILE
// GET /api/review/submissions/{submission_id}/images/{image_id}/file
// ==========================================

pub async fn get_review_submission_image_file(
    State(state): State<AppState>,
    Path((submission_id, image_id)): Path<(i64, i64)>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    require_reviewer(&state, &headers).await?;

    let row = sqlx::query_as::<_, (String, String, Option<String>)>(
        r#"
        SELECT
            si.storage_key,
            si.mime_type,
            ei.storage_key AS published_storage_key
        FROM submission_images si
        JOIN equipment_submissions s
            ON s.id = si.submission_id
        LEFT JOIN equipment_images ei
            ON ei.id = si.promoted_image_id
        WHERE si.id = $1
          AND si.submission_id = $2
          AND s.status IN ('PENDING', 'IN_REVIEW')
        "#,
    )
    .bind(image_id)
    .bind(submission_id)
    .fetch_optional(&state.db)
    .await
    .map_err(map_db_error)?
    .ok_or(StatusCode::NOT_FOUND)?;

    let (private_key, mime_type, _) = row;

    let path = safe_storage_path(PRIVATE_UPLOAD_DIRECTORY, &private_key)?;

    let bytes = tokio::fs::read(&path).await.map_err(|error| {
        tracing::error!("Unable to read private submission photograph: {error}");
        StatusCode::NOT_FOUND
    })?;

    let mut response = Response::new(Body::from(bytes));

    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&mime_type).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
    );

    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));

    response.headers_mut().insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );

    Ok(response)
}

// ==========================================
// CLEANUP FOR FAILED APPROVAL
// ==========================================

#[derive(Default)]
pub struct PromotionFileCleanup {
    paths: Vec<PathBuf>,
    committed: bool,
}

impl PromotionFileCleanup {
    fn track(&mut self, path: PathBuf) {
        self.paths.push(path);
    }

    pub fn mark_committed(&mut self) {
        self.committed = true;
    }
}

impl Drop for PromotionFileCleanup {
    fn drop(&mut self) {
        if !self.committed {
            for path in &self.paths {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

// ==========================================
// FILE EXTENSION
// ==========================================

fn extension_for_mime(mime_type: &str) -> Result<&'static str, StatusCode> {
    match mime_type {
        "image/jpeg" => Ok("jpg"),
        "image/png" => Ok("png"),
        "image/webp" => Ok("webp"),
        _ => Err(StatusCode::UNSUPPORTED_MEDIA_TYPE),
    }
}

// ==========================================
// PROMOTE PHOTOGRAPHS AFTER APPROVAL
// ==========================================

pub async fn promote_submission_images(
    tx: &mut Transaction<'_, Postgres>,
    submission_id: i64,
    equipment_id: i64,
    reviewer_id: i64,
    cleanup: &mut PromotionFileCleanup,
) -> Result<Vec<PathBuf>, StatusCode> {
    let images = sqlx::query_as::<
        _,
        (
            i64,
            String,
            String,
            String,
            i64,
            Option<String>,
            Option<i64>,
        ),
    >(
        r#"
        SELECT
            id,
            storage_key,
            original_filename,
            mime_type,
            byte_size,
            alt_text,
            uploaded_by
        FROM submission_images
        WHERE submission_id = $1
  AND revision_number = (
      SELECT MAX(revision_number)
      FROM submission_images
      WHERE submission_id = $1
  )
  AND promoted_image_id IS NULL
ORDER BY id
FOR UPDATE
        "#,
    )
    .bind(submission_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_db_error)?;

    let mut staged_paths_to_remove = Vec::new();
    let mut published_image_ids = Vec::new();

    if images.is_empty() {
        return Ok(staged_paths_to_remove);
    }

    let (has_primary_image, next_display_order): (bool, i32) = sqlx::query_as(
        r#"
        SELECT
            EXISTS (
                SELECT 1
                FROM equipment_images
                WHERE equipment_id = $1
                  AND is_primary = TRUE
            ),
            COALESCE(MAX(display_order) + 1, 0)::INTEGER
        FROM equipment_images
        WHERE equipment_id = $1
        "#,
    )
    .bind(equipment_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_db_error)?;

    tokio::fs::create_dir_all(PUBLIC_UPLOAD_DIRECTORY)
        .await
        .map_err(|error| {
            tracing::error!("Unable to prepare public image directory: {error}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    for (index, image) in images.into_iter().enumerate() {
        let (image_id, private_key, filename, mime_type, byte_size, alt_text, uploaded_by) = image;

        let staged_path = safe_storage_path(PRIVATE_UPLOAD_DIRECTORY, &private_key)?;

        let extension = extension_for_mime(&mime_type)?;

        let public_key = format!("{}.{}", Uuid::new_v4(), extension);

        let public_path = safe_storage_path(PUBLIC_UPLOAD_DIRECTORY, &public_key)?;

        // Track the file before copying so partial files are removed
        // if any later part of approval fails.
        cleanup.track(public_path.clone());

        tokio::fs::copy(&staged_path, &public_path)
            .await
            .map_err(|error| {
                tracing::error!("Unable to publish submission photograph: {error}");
                StatusCode::INTERNAL_SERVER_ERROR
            })?;

        let image_index = i32::try_from(index).map_err(|_| StatusCode::CONFLICT)?;

        let display_order = next_display_order
            .checked_add(image_index)
            .ok_or(StatusCode::CONFLICT)?;

        let is_primary = !has_primary_image && index == 0;

        let published_image_id = sqlx::query_scalar::<_, i64>(
            r#"
                INSERT INTO equipment_images (
                    equipment_id,
                    storage_key,
                    original_filename,
                    mime_type,
                    byte_size,
                    is_primary,
                    display_order,
                    alt_text,
                    uploaded_by
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
                RETURNING id
                "#,
        )
        .bind(equipment_id)
        .bind(&public_key)
        .bind(&filename)
        .bind(&mime_type)
        .bind(byte_size)
        .bind(is_primary)
        .bind(display_order)
        .bind(alt_text.as_deref())
        .bind(uploaded_by)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_db_error)?;

        sqlx::query(
            r#"
            UPDATE submission_images
            SET promoted_image_id = $1
            WHERE id = $2
            "#,
        )
        .bind(published_image_id)
        .bind(image_id)
        .execute(&mut **tx)
        .await
        .map_err(map_db_error)?;

        staged_paths_to_remove.push(staged_path);
        published_image_ids.push(published_image_id);
    }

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
    .bind(reviewer_id)
    .bind("EQUIPMENT_IMAGES_PUBLISHED_FROM_SUBMISSION")
    .bind("EQUIPMENT")
    .bind(equipment_id)
    .bind(SqlxJson(json!({
        "submission_id": submission_id,
        "image_ids": published_image_ids
    })))
    .execute(&mut **tx)
    .await
    .map_err(map_db_error)?;

    Ok(staged_paths_to_remove)
}

pub async fn cleanup_unpromoted_staged_files(state: &AppState, submission_id: i64) {
    let storage_keys = match sqlx::query_scalar::<_, String>(
        r#"
        SELECT storage_key
        FROM submission_images
        WHERE submission_id = $1
          AND promoted_image_id IS NULL
        "#,
    )
    .bind(submission_id)
    .fetch_all(&state.db)
    .await
    {
        Ok(keys) => keys,
        Err(error) => {
            tracing::warn!(
                "Unable to find unused submission images for cleanup: {}",
                error
            );
            return;
        }
    };

    for storage_key in storage_keys {
        let path = match safe_storage_path(PRIVATE_UPLOAD_DIRECTORY, &storage_key) {
            Ok(path) => path,
            Err(error) => {
                tracing::warn!("Invalid private submission image path: {}", error);
                continue;
            }
        };

        if let Err(error) = tokio::fs::remove_file(&path).await {
            if error.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!(
                    "Unable to remove unused submission image {:?}: {}",
                    path,
                    error
                );
            }
        }
    }
}
