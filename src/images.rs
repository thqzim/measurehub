use axum::{
    Json as AxumJson,
    extract::{Multipart, Path, State},
    http::{HeaderMap, StatusCode},
};
use image::{ImageFormat, ImageReader, Limits};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{FromRow, types::Json as SqlxJson};
use std::collections::HashSet;
use std::io::Cursor;
use std::path::{Component, Path as FsPath, PathBuf};
use uuid::Uuid;

use crate::{AppState, auth};

pub(crate) const MAX_IMAGE_SIZE: usize = 10 * 1024 * 1024;
const UPLOAD_DIRECTORY: &str = "uploads";

// ==========================================
// RESPONSE STRUCTURES
// ==========================================

#[derive(Serialize, FromRow)]
pub struct EquipmentImageResponse {
    pub id: i64,
    pub original_filename: String,
    pub mime_type: String,
    pub byte_size: i64,
    pub is_primary: bool,
    pub display_order: i32,
    pub alt_text: Option<String>,
    pub uploaded_by: Option<i64>,
    pub uploaded_by_name: Option<String>,
    pub created_at: String,
    pub url: String,
}

// ==========================================
// UPLOAD DATA
// ==========================================

struct ImageFile {
    filename: String,
    mime_type: String,
    extension: String,
    bytes: Vec<u8>,
}

// ==========================================
// HELPERS
// ==========================================

async fn require_image_manager(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<auth::AuthUserResponse, StatusCode> {
    let user = auth::require_authenticated_user(&state.db, headers).await?;

    if !user.role.eq_ignore_ascii_case("REVIEWER") && !user.role.eq_ignore_ascii_case("ADMIN") {
        return Err(StatusCode::FORBIDDEN);
    }

    Ok(user)
}

fn safe_storage_path(storage_key: &str) -> Result<PathBuf, StatusCode> {
    let relative = FsPath::new(storage_key);

    if relative.is_absolute()
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    }

    Ok(FsPath::new(UPLOAD_DIRECTORY).join(relative))
}

pub(crate) fn clean_filename(filename: &str) -> String {
    let normalised = filename.replace('\\', "/");

    let basename = normalised.rsplit('/').next().unwrap_or("upload");

    let cleaned: String = basename
        .chars()
        .filter(|character| !character.is_control())
        .take(255)
        .collect();

    cleaned.trim().to_string()
}

pub(crate) fn normalize_image(
    mime_type: &str,
    bytes: &[u8],
) -> Result<(Vec<u8>, &'static str), StatusCode> {
    // Map the accepted MIME type to its expected image format.
    let (expected_format, extension) = match mime_type {
        "image/jpeg" => (ImageFormat::Jpeg, "jpg"),
        "image/png" => (ImageFormat::Png, "png"),
        "image/webp" => (ImageFormat::WebP, "webp"),
        _ => return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE),
    };

    // Configure decoder resource limits.
    let mut limits = Limits::default();

    limits.max_image_width = Some(6000);
    limits.max_image_height = Some(6000);
    limits.max_alloc = Some(128 * 1024 * 1024);

    // Detect the format from the file contents.
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| StatusCode::UNSUPPORTED_MEDIA_TYPE)?;

    // The actual format must match the declared MIME type.
    if reader.format() != Some(expected_format) {
        return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }

    // Apply decoder limits.
    reader.limits(limits);

    // Decode the actual image.
    let decoded = reader
        .decode()
        .map_err(|_| StatusCode::UNSUPPORTED_MEDIA_TYPE)?;

    let width = decoded.width();
    let height = decoded.height();

    // Apply an additional maximum pixel-count limit.
    let total_pixels = u64::from(width) * u64::from(height);

    if width == 0 || height == 0 || total_pixels > 20_000_000 {
        return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }

    // Convert JPEG to RGB because JPEG does not support alpha.
    let normalized = match expected_format {
        ImageFormat::Jpeg => image::DynamicImage::ImageRgb8(decoded.to_rgb8()),
        _ => decoded,
    };

    // Re-encode into the accepted original format.
    let mut output = Cursor::new(Vec::new());

    normalized
        .write_to(&mut output, expected_format)
        .map_err(|_| StatusCode::UNSUPPORTED_MEDIA_TYPE)?;

    let normalized_bytes = output.into_inner();

    if normalized_bytes.is_empty() {
        return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }

    // Re-encoding can change the file size, so check it again.
    if normalized_bytes.len() > MAX_IMAGE_SIZE {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }

    Ok((normalized_bytes, extension))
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
// LIST EQUIPMENT IMAGES
// ==========================================

pub async fn list_equipment_images(
    State(state): State<AppState>,
    Path(equipment_id): Path<i64>,
) -> Result<AxumJson<Vec<EquipmentImageResponse>>, StatusCode> {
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
    .map_err(map_db_error)?;

    if !exists {
        return Err(StatusCode::NOT_FOUND);
    }

    let rows = sqlx::query_as::<_, ImageRow>(
        r#"
        SELECT
            i.id,
            i.storage_key,
            i.original_filename,
            i.mime_type,
            i.byte_size,
            i.is_primary,
            i.display_order,
            i.alt_text,
            i.uploaded_by,
            u.name AS uploaded_by_name,
            i.created_at::text AS created_at
        FROM equipment_images i
        LEFT JOIN users u ON u.id = i.uploaded_by
        WHERE i.equipment_id = $1
        ORDER BY i.display_order ASC, i.created_at ASC, i.id ASC
        "#,
    )
    .bind(equipment_id)
    .fetch_all(&state.db)
    .await
    .map_err(map_db_error)?;

    let images = rows
        .into_iter()
        .map(|row| EquipmentImageResponse {
            id: row.id,
            original_filename: row.original_filename,
            mime_type: row.mime_type,
            byte_size: row.byte_size,
            is_primary: row.is_primary,
            display_order: row.display_order,
            alt_text: row.alt_text,
            uploaded_by: row.uploaded_by,
            uploaded_by_name: row.uploaded_by_name,
            created_at: row.created_at,
            url: format!("/uploads/{}", row.storage_key),
        })
        .collect();

    Ok(AxumJson(images))
}

#[derive(FromRow)]
struct ImageRow {
    id: i64,
    storage_key: String,
    original_filename: String,
    mime_type: String,
    byte_size: i64,
    is_primary: bool,
    display_order: i32,
    alt_text: Option<String>,
    uploaded_by: Option<i64>,
    uploaded_by_name: Option<String>,
    created_at: String,
}

// ==========================================
// UPLOAD EQUIPMENT IMAGE
// ==========================================

pub async fn upload_equipment_image(
    State(state): State<AppState>,
    Path(equipment_id): Path<i64>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<(StatusCode, AxumJson<EquipmentImageResponse>), StatusCode> {
    let user = require_image_manager(&state, &headers).await?;

    let mut image_file: Option<ImageFile> = None;
    let mut alt_text: Option<String> = None;
    let mut requested_primary = false;
    let mut requested_order: Option<i32> = None;

    // Read multipart fields.
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| StatusCode::BAD_REQUEST)?
    {
        let field_name = field.name().unwrap_or("").to_string();

        match field_name.as_str() {
            "file" => {
                if image_file.is_some() {
                    return Err(StatusCode::BAD_REQUEST);
                }

                let filename = clean_filename(field.file_name().unwrap_or("upload"));

                if filename.is_empty() {
                    return Err(StatusCode::BAD_REQUEST);
                }

                let mime_type = field
                    .content_type()
                    .unwrap_or("")
                    .split(';')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase();

                // Read the file in chunks and enforce the size limit.
                let mut bytes = Vec::new();

                let mut field = field;

                while let Some(chunk) = field.chunk().await.map_err(|_| StatusCode::BAD_REQUEST)? {
                    if bytes.len() + chunk.len() > MAX_IMAGE_SIZE {
                        return Err(StatusCode::PAYLOAD_TOO_LARGE);
                    }

                    bytes.extend_from_slice(&chunk);
                }

                if bytes.is_empty() {
                    return Err(StatusCode::BAD_REQUEST);
                }

                let (bytes, extension) = normalize_image(&mime_type, &bytes)?;

                image_file = Some(ImageFile {
                    filename,
                    mime_type,
                    extension: extension.to_string(),
                    bytes,
                });
            }

            "alt_text" => {
                let value = field.text().await.map_err(|_| StatusCode::BAD_REQUEST)?;

                let value = value.trim();

                if value.chars().count() > 500 {
                    return Err(StatusCode::BAD_REQUEST);
                }

                alt_text = if value.is_empty() {
                    None
                } else {
                    Some(value.to_string())
                };
            }

            "is_primary" => {
                let value = field.text().await.map_err(|_| StatusCode::BAD_REQUEST)?;

                requested_primary = value.trim().eq_ignore_ascii_case("true");
            }

            "display_order" => {
                let value = field.text().await.map_err(|_| StatusCode::BAD_REQUEST)?;

                let order = value
                    .trim()
                    .parse::<i32>()
                    .map_err(|_| StatusCode::BAD_REQUEST)?;

                if order < 0 {
                    return Err(StatusCode::BAD_REQUEST);
                }

                requested_order = Some(order);
            }

            _ => {}
        }
    }

    let file = image_file.ok_or(StatusCode::BAD_REQUEST)?;

    let storage_key = format!(
        "equipment/{}/{}.{}",
        equipment_id,
        Uuid::new_v4(),
        file.extension
    );

    let storage_path = safe_storage_path(&storage_key)?;

    // Perform file and database operations together.
    let db_result: Result<i64, StatusCode> = async {
        let mut tx = state.db.begin().await.map_err(map_db_error)?;

        // Serialize image changes for this equipment record.
        let equipment_status = sqlx::query_scalar::<_, String>(
            r#"
            SELECT status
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

        if !equipment_status.eq_ignore_ascii_case("ACTIVE") {
            return Err(StatusCode::CONFLICT);
        }

        tokio::fs::create_dir_all(
            storage_path
                .parent()
                .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?,
        )
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        tokio::fs::write(&storage_path, &file.bytes)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        // Check whether a primary image already exists.
        let existing_primary = sqlx::query_scalar::<_, bool>(
            r#"
    SELECT EXISTS (
        SELECT 1
        FROM equipment_images
        WHERE equipment_id = $1
          AND is_primary = TRUE
    )
    "#,
        )
        .bind(equipment_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(map_db_error)?;

        let make_primary = requested_primary || !existing_primary;

        // Read existing images in their current display order.
        let existing_ids = sqlx::query_scalar::<_, i64>(
            r#"
    SELECT id
    FROM equipment_images
    WHERE equipment_id = $1
    ORDER BY display_order ASC, id ASC
    FOR UPDATE
    "#,
        )
        .bind(equipment_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(map_db_error)?;

        // Find the current maximum display order.
        let max_order = sqlx::query_scalar::<_, i64>(
            r#"
    SELECT COALESCE(MAX(display_order)::BIGINT, -1)
    FROM equipment_images
    WHERE equipment_id = $1
    "#,
        )
        .bind(equipment_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(map_db_error)?;

        let display_order = if make_primary {
            // Temporarily move existing images to unique higher positions.
            // This also avoids collisions if a unique display-order index exists.
            for (index, id) in existing_ids.iter().enumerate() {
                let temporary_order = max_order
                    .checked_add(1 + index as i64)
                    .ok_or(StatusCode::CONFLICT)?;

                let temporary_order =
                    i32::try_from(temporary_order).map_err(|_| StatusCode::CONFLICT)?;

                sqlx::query(
                    r#"
            UPDATE equipment_images
            SET display_order = $1
            WHERE id = $2
              AND equipment_id = $3
            "#,
                )
                .bind(temporary_order)
                .bind(id)
                .bind(equipment_id)
                .execute(&mut *tx)
                .await
                .map_err(map_db_error)?;
            }

            // Shift existing images down, starting at position 1.
            for (index, id) in existing_ids.iter().enumerate() {
                let new_order = i32::try_from(index + 1).map_err(|_| StatusCode::CONFLICT)?;

                sqlx::query(
                    r#"
            UPDATE equipment_images
            SET display_order = $1
            WHERE id = $2
              AND equipment_id = $3
            "#,
                )
                .bind(new_order)
                .bind(id)
                .bind(equipment_id)
                .execute(&mut *tx)
                .await
                .map_err(map_db_error)?;
            }

            // Remove the old primary designation.
            sqlx::query(
                r#"
        UPDATE equipment_images
        SET is_primary = FALSE
        WHERE equipment_id = $1
          AND is_primary = TRUE
        "#,
            )
            .bind(equipment_id)
            .execute(&mut *tx)
            .await
            .map_err(map_db_error)?;

            // The newly uploaded image will occupy position zero.
            0
        } else {
            // Normal uploads go to the end of the gallery.
            match requested_order {
                Some(order) => order,
                None => i32::try_from(max_order + 1).map_err(|_| StatusCode::CONFLICT)?,
            }
        };
        let image_id = sqlx::query_scalar::<_, i64>(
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
        .bind(&storage_key)
        .bind(&file.filename)
        .bind(&file.mime_type)
        .bind(file.bytes.len() as i64)
        .bind(make_primary)
        .bind(display_order)
        .bind(alt_text.as_deref())
        .bind(user.id)
        .fetch_one(&mut *tx)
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
        .bind(user.id)
        .bind("EQUIPMENT_IMAGE_UPLOADED")
        .bind("EQUIPMENT_IMAGE")
        .bind(image_id)
        .bind(SqlxJson(json!({
            "equipment_id": equipment_id,
            "filename": file.filename,
            "mime_type": file.mime_type,
            "byte_size": file.bytes.len(),
            "is_primary": make_primary
        })))
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;

        tx.commit().await.map_err(map_db_error)?;

        Ok(image_id)
    }
    .await;

    let image_id = match db_result {
        Ok(id) => id,
        Err(error) => {
            let _ = tokio::fs::remove_file(&storage_path).await;
            return Err(error);
        }
    };

    // Return the actual saved row so primary state and display order are exact.
    let saved = sqlx::query_as::<_, ImageRow>(
        r#"
        SELECT
            i.id,
            i.storage_key,
            i.original_filename,
            i.mime_type,
            i.byte_size,
            i.is_primary,
            i.display_order,
            i.alt_text,
            i.uploaded_by,
            u.name AS uploaded_by_name,
            i.created_at::text AS created_at
        FROM equipment_images i
        LEFT JOIN users u ON u.id = i.uploaded_by
        WHERE i.id = $1
        "#,
    )
    .bind(image_id)
    .fetch_one(&state.db)
    .await
    .map_err(map_db_error)?;

    let response = EquipmentImageResponse {
        id: saved.id,
        original_filename: saved.original_filename,
        mime_type: saved.mime_type,
        byte_size: saved.byte_size,
        is_primary: saved.is_primary,
        display_order: saved.display_order,
        alt_text: saved.alt_text,
        uploaded_by: saved.uploaded_by,
        uploaded_by_name: saved.uploaded_by_name,
        created_at: saved.created_at,
        url: format!("/uploads/{}", saved.storage_key),
    };

    Ok((StatusCode::CREATED, AxumJson(response)))
}

// ==========================================
// SET PRIMARY IMAGE
// ==========================================

pub async fn set_primary_image(
    State(state): State<AppState>,
    Path((equipment_id, image_id)): Path<(i64, i64)>,
    headers: HeaderMap,
) -> Result<AxumJson<serde_json::Value>, StatusCode> {
    let user = require_image_manager(&state, &headers).await?;

    let mut tx = state.db.begin().await.map_err(map_db_error)?;

    // Lock the equipment record to serialize image-management operations.
    sqlx::query("SELECT id FROM equipment WHERE id = $1 FOR UPDATE")
        .bind(equipment_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(map_db_error)?
        .ok_or(StatusCode::NOT_FOUND)?;

    // Get all images in their existing display order.
    let existing_ids = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT id
        FROM equipment_images
        WHERE equipment_id = $1
        ORDER BY display_order ASC, id ASC
        FOR UPDATE
        "#,
    )
    .bind(equipment_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_error)?;

    // Check that the selected image belongs to this equipment.
    if !existing_ids.contains(&image_id) {
        return Err(StatusCode::NOT_FOUND);
    }

    // Put the selected image first and preserve the order of the others.
    let ordered_ids: Vec<i64> = std::iter::once(image_id)
        .chain(existing_ids.iter().copied().filter(|id| *id != image_id))
        .collect();

    // Find the highest existing display order.
    let max_order = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COALESCE(MAX(display_order)::BIGINT, -1)
        FROM equipment_images
        WHERE equipment_id = $1
        "#,
    )
    .bind(equipment_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_error)?;

    // Temporarily move every image to a unique order above the current range.
    // This avoids collisions if a unique display-order index exists.
    let count = i64::try_from(ordered_ids.len()).map_err(|_| StatusCode::CONFLICT)?;

    let last_temporary_order = max_order.checked_add(count).ok_or(StatusCode::CONFLICT)?;

    i32::try_from(last_temporary_order).map_err(|_| StatusCode::CONFLICT)?;

    for (index, id) in existing_ids.iter().enumerate() {
        let temporary_order = max_order
            .checked_add(1 + index as i64)
            .ok_or(StatusCode::CONFLICT)?;

        let temporary_order = i32::try_from(temporary_order).map_err(|_| StatusCode::CONFLICT)?;

        sqlx::query(
            r#"
            UPDATE equipment_images
            SET display_order = $1
            WHERE id = $2
              AND equipment_id = $3
            "#,
        )
        .bind(temporary_order)
        .bind(id)
        .bind(equipment_id)
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;
    }

    // Assign the final order: primary first, then the remaining images.
    for (position, id) in ordered_ids.iter().enumerate() {
        let display_order = i32::try_from(position).map_err(|_| StatusCode::CONFLICT)?;

        sqlx::query(
            r#"
            UPDATE equipment_images
            SET display_order = $1
            WHERE id = $2
              AND equipment_id = $3
            "#,
        )
        .bind(display_order)
        .bind(id)
        .bind(equipment_id)
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;
    }

    // Clear the previous primary designation.
    sqlx::query(
        r#"
        UPDATE equipment_images
        SET is_primary = FALSE
        WHERE equipment_id = $1
        "#,
    )
    .bind(equipment_id)
    .execute(&mut *tx)
    .await
    .map_err(map_db_error)?;

    // Set the selected image as the new primary.
    sqlx::query(
        r#"
        UPDATE equipment_images
        SET is_primary = TRUE
        WHERE id = $1
          AND equipment_id = $2
        "#,
    )
    .bind(image_id)
    .bind(equipment_id)
    .execute(&mut *tx)
    .await
    .map_err(map_db_error)?;

    // Audit the operation.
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
    .bind("EQUIPMENT_PRIMARY_IMAGE_CHANGED")
    .bind("EQUIPMENT_IMAGE")
    .bind(image_id)
    .bind(SqlxJson(json!({
        "equipment_id": equipment_id,
        "new_primary_image_id": image_id,
        "display_order": 0
    })))
    .execute(&mut *tx)
    .await
    .map_err(map_db_error)?;

    tx.commit().await.map_err(map_db_error)?;

    Ok(AxumJson(json!({
        "success": true,
        "equipment_id": equipment_id,
        "primary_image_id": image_id,
        "display_order": 0
    })))
}

// ==========================================
// DELETE IMAGE
// ==========================================

pub async fn delete_equipment_image(
    State(state): State<AppState>,
    Path((equipment_id, image_id)): Path<(i64, i64)>,
    headers: HeaderMap,
) -> Result<AxumJson<serde_json::Value>, StatusCode> {
    let user = require_image_manager(&state, &headers).await?;

    let result: Result<String, StatusCode> = async {
        let mut tx = state.db.begin().await.map_err(map_db_error)?;

        sqlx::query("SELECT id FROM equipment WHERE id = $1 FOR UPDATE")
            .bind(equipment_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(map_db_error)?
            .ok_or(StatusCode::NOT_FOUND)?;

        let image = sqlx::query_as::<_, (String, bool)>(
            r#"
            SELECT storage_key, is_primary
            FROM equipment_images
            WHERE id = $1 AND equipment_id = $2
            FOR UPDATE
            "#,
        )
        .bind(image_id)
        .bind(equipment_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(map_db_error)?
        .ok_or(StatusCode::NOT_FOUND)?;

        let (storage_key, was_primary) = image;

        sqlx::query("DELETE FROM equipment_images WHERE id = $1")
            .bind(image_id)
            .execute(&mut *tx)
            .await
            .map_err(map_db_error)?;

        if was_primary {
            let next_image = sqlx::query_scalar::<_, i64>(
                r#"
                SELECT id
                FROM equipment_images
                WHERE equipment_id = $1
                ORDER BY display_order ASC, created_at ASC
                LIMIT 1
                "#,
            )
            .bind(equipment_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(map_db_error)?;

            if let Some(next_id) = next_image {
                sqlx::query("UPDATE equipment_images SET is_primary = TRUE WHERE id = $1")
                    .bind(next_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(map_db_error)?;
            }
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
        .bind(user.id)
        .bind("EQUIPMENT_IMAGE_DELETED")
        .bind("EQUIPMENT_IMAGE")
        .bind(image_id)
        .bind(SqlxJson(json!({
            "equipment_id": equipment_id,
            "storage_key": storage_key
        })))
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;

        tx.commit().await.map_err(map_db_error)?;

        Ok(storage_key)
    }
    .await;

    let storage_key = result?;

    // Remove the physical file after the database deletion commits.
    if let Ok(path) = safe_storage_path(&storage_key) {
        let _ = tokio::fs::remove_file(path).await;
    }

    Ok(AxumJson(json!({
        "success": true,
        "deleted_image_id": image_id
    })))
}

// ==========================================
// REORDER EQUIPMENT IMAGES
// ==========================================

#[derive(Deserialize)]
pub struct ReorderImagesRequest {
    pub image_ids: Vec<i64>,
}

pub async fn reorder_equipment_images(
    State(state): State<AppState>,
    Path(equipment_id): Path<i64>,
    headers: HeaderMap,
    AxumJson(payload): AxumJson<ReorderImagesRequest>,
) -> Result<AxumJson<serde_json::Value>, StatusCode> {
    let user = require_image_manager(&state, &headers).await?;

    if payload.image_ids.len() > 100 {
        return Err(StatusCode::BAD_REQUEST);
    }

    // Reject duplicate image IDs.
    let requested_ids: HashSet<i64> = payload.image_ids.iter().copied().collect();

    if requested_ids.len() != payload.image_ids.len() {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = state.db.begin().await.map_err(map_db_error)?;

    // Lock equipment so another image operation cannot change the list
    // while this reorder is being processed.
    sqlx::query("SELECT id FROM equipment WHERE id = $1 FOR UPDATE")
        .bind(equipment_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(map_db_error)?
        .ok_or(StatusCode::NOT_FOUND)?;

    // Get every existing image belonging to this equipment.
    let existing_ids = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT id
        FROM equipment_images
        WHERE equipment_id = $1
        ORDER BY display_order, id
        FOR UPDATE
        "#,
    )
    .bind(equipment_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_error)?;

    let existing_set: HashSet<i64> = existing_ids.iter().copied().collect();

    // Require exactly the existing image IDs.
    if requested_ids != existing_set {
        return Err(StatusCode::BAD_REQUEST);
    }

    // Update the display order according to the supplied array.
    for (position, image_id) in payload.image_ids.iter().enumerate() {
        let order = i32::try_from(position).map_err(|_| StatusCode::BAD_REQUEST)?;

        sqlx::query(
            r#"
            UPDATE equipment_images
            SET display_order = $1
            WHERE id = $2
              AND equipment_id = $3
            "#,
        )
        .bind(order)
        .bind(image_id)
        .bind(equipment_id)
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;
    }

    // Record the manual reorder.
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
    .bind("EQUIPMENT_IMAGES_REORDERED")
    .bind("EQUIPMENT")
    .bind(equipment_id)
    .bind(SqlxJson(json!({
        "image_ids": payload.image_ids
    })))
    .execute(&mut *tx)
    .await
    .map_err(map_db_error)?;

    tx.commit().await.map_err(map_db_error)?;

    Ok(AxumJson(json!({
        "success": true,
        "equipment_id": equipment_id,
        "image_ids": payload.image_ids
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_image(format: ImageFormat) -> Vec<u8> {
        let image = image::DynamicImage::new_rgb8(4, 4);

        let mut output = Cursor::new(Vec::new());

        image
            .write_to(&mut output, format)
            .expect("test image should encode");

        output.into_inner()
    }

    #[test]
    fn accepts_valid_jpeg() {
        let bytes = create_test_image(ImageFormat::Jpeg);

        let result = normalize_image("image/jpeg", &bytes);

        assert!(result.is_ok());
        assert_eq!(result.unwrap().1, "jpg");
    }

    #[test]
    fn accepts_valid_png() {
        let bytes = create_test_image(ImageFormat::Png);

        let result = normalize_image("image/png", &bytes);

        assert!(result.is_ok());
        assert_eq!(result.unwrap().1, "png");
    }

    #[test]
    fn accepts_valid_webp() {
        let bytes = create_test_image(ImageFormat::WebP);

        let result = normalize_image("image/webp", &bytes);

        assert!(result.is_ok());
        assert_eq!(result.unwrap().1, "webp");
    }

    #[test]
    fn rejects_mismatched_mime_type() {
        let bytes = create_test_image(ImageFormat::Png);

        let result = normalize_image("image/jpeg", &bytes);

        assert!(result.is_err());
    }

    #[test]
    fn rejects_invalid_image_data() {
        let bytes = b"this is not a real image";

        let result = normalize_image("image/png", bytes);

        assert!(result.is_err());
    }

    #[test]
    fn rejects_unsupported_mime_type() {
        let bytes = create_test_image(ImageFormat::Png);

        let result = normalize_image("image/gif", &bytes);

        assert!(result.is_err());
    }
}
