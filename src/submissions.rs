const MAX_MEASUREMENTS_PER_SUBMISSION: usize = 100;

use axum::{
    Json as AxumJson,
    extract::{Multipart, Path, State},
    http::{HeaderMap, StatusCode},
};

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as SqlxJson};
use std::collections::HashSet;
use std::path::PathBuf;
use uuid::Uuid;

use crate::{AppState, auth, images};

fn deserialize_optional_decimal<'de, D>(deserializer: D) -> Result<Option<Decimal>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct OptionalDecimalVisitor;

    impl<'de> serde::de::Visitor<'de> for OptionalDecimalVisitor {
        type Value = Option<Decimal>;

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("a decimal number or null")
        }

        fn visit_none<E>(self) -> Result<Self::Value, E>
        where
            E: serde::de::Error,
        {
            Ok(None)
        }

        fn visit_unit<E>(self) -> Result<Self::Value, E>
        where
            E: serde::de::Error,
        {
            Ok(None)
        }

        fn visit_some<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
        where
            D: serde::Deserializer<'de>,
        {
            rust_decimal::serde::arbitrary_precision::deserialize(deserializer).map(Some)
        }
    }

    deserializer.deserialize_option(OptionalDecimalVisitor)
}

#[derive(Deserialize, Serialize)]
pub struct MeasurementInput {
    pub attribute_id: i64,

    #[serde(with = "rust_decimal::serde::arbitrary_precision")]
    pub value: Decimal,

    #[serde(
        default,
        deserialize_with = "deserialize_optional_decimal",
        serialize_with = "rust_decimal::serde::arbitrary_precision_option::serialize"
    )]
    pub tolerance_plus: Option<Decimal>,

    #[serde(
        default,
        deserialize_with = "deserialize_optional_decimal",
        serialize_with = "rust_decimal::serde::arbitrary_precision_option::serialize"
    )]
    pub tolerance_minus: Option<Decimal>,

    pub notes: Option<String>,
}

#[derive(Deserialize, Serialize)]
pub struct NewEquipmentSubmission {
    pub name: String,
    pub model_number: String,
    pub manufacturer_id: i64,
    pub equipment_type_id: i64,
    pub description: Option<String>,
    pub measurements: Vec<MeasurementInput>,
}

#[derive(Serialize)]
pub struct CreateSubmissionResponse {
    id: i64,
    status: String,
    revision_number: i32,
}

#[derive(Deserialize)]
pub struct EditEquipmentRequest {
    #[serde(flatten)]
    pub proposed: NewEquipmentSubmission,

    pub expected_version: i32,
    pub reason: String,
}

#[derive(Serialize)]
pub struct MySubmissionResponse {
    pub id: i64,
    pub submission_type: String,
    pub status: String,
    pub revision_number: i32,
    pub equipment_id: Option<i64>,
    pub equipment_name: String,
    pub model_number: String,
    pub submitter_comment: Option<String>,
    pub created_at: String,
    pub proposed_data: Value,
    pub review_history: Value,
}

#[derive(FromRow)]
struct MySubmissionDbRow {
    id: i64,
    submission_type: String,
    status: String,
    revision_number: i32,
    equipment_id: Option<i64>,
    equipment_name: String,
    model_number: String,
    submitter_comment: Option<String>,
    created_at: String,
    proposed_data: SqlxJson<Value>,
    review_history: SqlxJson<Value>,
}

async fn validate_submission(
    db: &sqlx::PgPool,
    payload: &NewEquipmentSubmission,
) -> Result<(), StatusCode> {
    if payload.name.trim().is_empty()
        || payload.name.len() > 200
        || payload.model_number.trim().is_empty()
        || payload.model_number.len() > 100
        || payload.manufacturer_id <= 0
        || payload.equipment_type_id <= 0
        || payload.measurements.is_empty()
        || payload.measurements.len() > MAX_MEASUREMENTS_PER_SUBMISSION
    {
        return Err(StatusCode::BAD_REQUEST);
    }

    if payload.description.as_ref().is_some_and(|v| v.len() > 5000) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let manufacturer_exists =
        sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM manufacturers WHERE id = $1)")
            .bind(payload.manufacturer_id)
            .fetch_one(db)
            .await
            .map_err(|error| {
                tracing::error!("Manufacturer validation failed: {error}");
                StatusCode::INTERNAL_SERVER_ERROR
            })?;

    if !manufacturer_exists {
        return Err(StatusCode::BAD_REQUEST);
    }

    let type_exists = sqlx::query_scalar::<_, bool>(
        "
        SELECT EXISTS(
            SELECT 1
            FROM equipment_types
            WHERE id = $1 AND is_active = TRUE
        )
        ",
    )
    .bind(payload.equipment_type_id)
    .fetch_one(db)
    .await
    .map_err(|error| {
        tracing::error!("Equipment type validation failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    if !type_exists {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut attribute_ids = HashSet::new();

    for measurement in &payload.measurements {
        if measurement.attribute_id <= 0
            || measurement.value < Decimal::ZERO
            || measurement
                .tolerance_plus
                .is_some_and(|v| v < Decimal::ZERO)
            || measurement
                .tolerance_minus
                .is_some_and(|v| v < Decimal::ZERO)
            || measurement.notes.as_ref().is_some_and(|v| v.len() > 1000)
        {
            return Err(StatusCode::BAD_REQUEST);
        }

        if !attribute_ids.insert(measurement.attribute_id) {
            return Err(StatusCode::BAD_REQUEST);
        }
    }

    let ids: Vec<i64> = attribute_ids.into_iter().collect();

    let valid_count = sqlx::query_scalar::<_, i64>(
        "
        SELECT COUNT(*)
        FROM measurement_attributes
        WHERE id = ANY($1)
          AND is_active = TRUE
        ",
    )
    .bind(&ids)
    .fetch_one(db)
    .await
    .map_err(|error| {
        tracing::error!("Measurement validation failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    if valid_count != ids.len() as i64 {
        return Err(StatusCode::BAD_REQUEST);
    }

    Ok(())
}

pub async fn create_submission(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumJson(payload): AxumJson<NewEquipmentSubmission>,
) -> Result<(StatusCode, AxumJson<CreateSubmissionResponse>), StatusCode> {
    let user = auth::require_authenticated_user(&state.db, &headers).await?;

    validate_submission(&state.db, &payload).await?;

    let proposed_data = serde_json::to_value(&payload).map_err(|error| {
        tracing::error!("Submission serialization failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let mut tx = state.db.begin().await.map_err(|error| {
        tracing::error!("Submission transaction failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let submission_id = sqlx::query_scalar::<_, i64>(
        "
        INSERT INTO equipment_submissions (
            submission_type,
            submitted_by,
            status
        )
        VALUES ('NEW', $1, 'PENDING')
        RETURNING id
        ",
    )
    .bind(user.id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!("Submission creation failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    sqlx::query(
        "
        INSERT INTO equipment_submission_revisions (
            submission_id,
            revision_number,
            proposed_data,
            submitted_by
        )
        VALUES ($1, 1, $2, $3)
        ",
    )
    .bind(submission_id)
    .bind(SqlxJson(proposed_data))
    .bind(user.id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!("Submission revision creation failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    sqlx::query(
        "
        INSERT INTO audit_events (
            actor_user_id,
            action,
            entity_type,
            entity_id,
            details
        )
        VALUES ($1, 'SUBMISSION_CREATED',
                'EQUIPMENT_SUBMISSION', $2, $3)
        ",
    )
    .bind(user.id)
    .bind(submission_id)
    .bind(SqlxJson(json!({
        "submission_type": "NEW",
        "revision_number": 1
    })))
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!("Submission audit failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    tx.commit().await.map_err(|error| {
        tracing::error!("Submission commit failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok((
        StatusCode::CREATED,
        AxumJson(CreateSubmissionResponse {
            id: submission_id,
            status: "PENDING".to_string(),
            revision_number: 1,
        }),
    ))
}

const MAX_SUBMISSION_IMAGES: usize = 5;
const MAX_TOTAL_SUBMISSION_IMAGE_BYTES: usize = 50 * 1024 * 1024;

struct PreparedSubmissionImage {
    original_filename: String,
    mime_type: String,
    extension: String,
    bytes: Vec<u8>,
}

struct StoredSubmissionImage {
    storage_key: String,
    original_filename: String,
    mime_type: String,
    byte_size: i64,
}

#[derive(Default)]
struct SubmissionUploadCleanup {
    paths: Vec<PathBuf>,
    keep: bool,
}

impl Drop for SubmissionUploadCleanup {
    fn drop(&mut self) {
        if !self.keep {
            for path in &self.paths {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

async fn parse_submission_multipart(
    mut multipart: Multipart,
) -> Result<(String, Vec<PreparedSubmissionImage>), StatusCode> {
    let mut payload_text: Option<String> = None;
    let mut prepared_images = Vec::new();
    let mut total_bytes = 0usize;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| StatusCode::BAD_REQUEST)?
    {
        let field_name = field.name().unwrap_or("").to_string();

        match field_name.as_str() {
            "payload" => {
                if payload_text.is_some() {
                    return Err(StatusCode::BAD_REQUEST);
                }

                payload_text = Some(field.text().await.map_err(|_| StatusCode::BAD_REQUEST)?);
            }

            "images" => {
                if prepared_images.len() >= MAX_SUBMISSION_IMAGES {
                    return Err(StatusCode::BAD_REQUEST);
                }

                let original_filename =
                    images::clean_filename(field.file_name().unwrap_or("upload"));

                if original_filename.is_empty() {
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

                let mut field = field;
                let mut bytes = Vec::new();

                while let Some(chunk) = field.chunk().await.map_err(|_| StatusCode::BAD_REQUEST)? {
                    if bytes.len() + chunk.len() > images::MAX_IMAGE_SIZE {
                        return Err(StatusCode::PAYLOAD_TOO_LARGE);
                    }

                    bytes.extend_from_slice(&chunk);
                }

                if bytes.is_empty() {
                    return Err(StatusCode::BAD_REQUEST);
                }

                total_bytes = total_bytes
                    .checked_add(bytes.len())
                    .ok_or(StatusCode::PAYLOAD_TOO_LARGE)?;

                if total_bytes > MAX_TOTAL_SUBMISSION_IMAGE_BYTES {
                    return Err(StatusCode::PAYLOAD_TOO_LARGE);
                }

                let (normalized_bytes, extension) = images::normalize_image(&mime_type, &bytes)?;

                prepared_images.push(PreparedSubmissionImage {
                    original_filename,
                    mime_type,
                    extension: extension.to_string(),
                    bytes: normalized_bytes,
                });
            }

            _ => return Err(StatusCode::BAD_REQUEST),
        }
    }

    let payload_text = payload_text.ok_or(StatusCode::BAD_REQUEST)?;

    Ok((payload_text, prepared_images))
}

async fn stage_prepared_submission_images(
    prepared_images: Vec<PreparedSubmissionImage>,
) -> Result<(Vec<StoredSubmissionImage>, SubmissionUploadCleanup), StatusCode> {
    let mut cleanup = SubmissionUploadCleanup::default();
    let mut stored_images = Vec::new();

    if prepared_images.is_empty() {
        return Ok((stored_images, cleanup));
    }

    tokio::fs::create_dir_all("submission_uploads")
        .await
        .map_err(|error| {
            tracing::error!("Unable to create submission image directory: {error}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    for image in prepared_images {
        let storage_key = format!("{}.{}", Uuid::new_v4(), image.extension);

        let path = PathBuf::from("submission_uploads").join(&storage_key);

        let byte_size =
            i64::try_from(image.bytes.len()).map_err(|_| StatusCode::PAYLOAD_TOO_LARGE)?;

        cleanup.paths.push(path.clone());

        tokio::fs::write(&path, &image.bytes)
            .await
            .map_err(|error| {
                tracing::error!("Unable to save submission image: {error}");
                StatusCode::INTERNAL_SERVER_ERROR
            })?;

        stored_images.push(StoredSubmissionImage {
            storage_key,
            original_filename: image.original_filename,
            mime_type: image.mime_type,
            byte_size,
        });
    }

    Ok((stored_images, cleanup))
}

async fn insert_submission_image_rows(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    submission_id: i64,
    revision_number: i32,
    user_id: i64,
    stored_images: &[StoredSubmissionImage],
) -> Result<(), StatusCode> {
    for image in stored_images {
        sqlx::query(
            r#"
            INSERT INTO submission_images (
                submission_id,
                revision_number,
                storage_key,
                original_filename,
                mime_type,
                byte_size,
                uploaded_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(submission_id)
        .bind(revision_number)
        .bind(&image.storage_key)
        .bind(&image.original_filename)
        .bind(&image.mime_type)
        .bind(image.byte_size)
        .bind(user_id)
        .execute(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!("Submission image metadata insert failed: {error}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;
    }

    if !stored_images.is_empty() {
        sqlx::query(
            r#"
            INSERT INTO audit_events (
                actor_user_id,
                action,
                entity_type,
                entity_id,
                details
            )
            VALUES ($1, 'SUBMISSION_IMAGES_ATTACHED',
                    'EQUIPMENT_SUBMISSION', $2, $3)
            "#,
        )
        .bind(user_id)
        .bind(submission_id)
        .bind(SqlxJson(json!({
            "revision_number": revision_number,
            "image_count": stored_images.len(),
            "filenames": stored_images
                .iter()
                .map(|image| image.original_filename.clone())
                .collect::<Vec<_>>()
        })))
        .execute(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!("Submission image audit insert failed: {error}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;
    }

    Ok(())
}

pub async fn create_submission_with_images(
    State(state): State<AppState>,
    headers: HeaderMap,
    multipart: Multipart,
) -> Result<(StatusCode, AxumJson<CreateSubmissionResponse>), StatusCode> {
    let user = auth::require_authenticated_user(&state.db, &headers).await?;

    let (payload_text, prepared_images) = parse_submission_multipart(multipart).await?;

    if prepared_images.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }

    let payload: NewEquipmentSubmission =
        serde_json::from_str(&payload_text).map_err(|_| StatusCode::BAD_REQUEST)?;

    validate_submission(&state.db, &payload).await?;

    let proposed_data =
        serde_json::to_value(&payload).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let (stored_images, mut cleanup) = stage_prepared_submission_images(prepared_images).await?;

    let mut tx = state.db.begin().await.map_err(|error| {
        tracing::error!("Submission transaction failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let submission_id = sqlx::query_scalar::<_, i64>(
        r#"
        INSERT INTO equipment_submissions (
            submission_type,
            submitted_by,
            status
        )
        VALUES ('NEW', $1, 'PENDING')
        RETURNING id
        "#,
    )
    .bind(user.id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!("Submission creation failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    sqlx::query(
        r#"
        INSERT INTO equipment_submission_revisions (
            submission_id,
            revision_number,
            proposed_data,
            submitted_by
        )
        VALUES ($1, 1, $2, $3)
        "#,
    )
    .bind(submission_id)
    .bind(SqlxJson(proposed_data))
    .bind(user.id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!("Submission revision creation failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    insert_submission_image_rows(&mut tx, submission_id, 1, user.id, &stored_images).await?;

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
    .bind("SUBMISSION_CREATED")
    .bind("EQUIPMENT_SUBMISSION")
    .bind(submission_id)
    .bind(SqlxJson(json!({
        "submission_type": "NEW",
        "revision_number": 1,
        "image_count": stored_images.len()
    })))
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!("Submission audit insert failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    tx.commit().await.map_err(|error| {
        tracing::error!("Submission commit failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    cleanup.keep = true;

    Ok((
        StatusCode::CREATED,
        AxumJson(CreateSubmissionResponse {
            id: submission_id,
            status: "PENDING".to_string(),
            revision_number: 1,
        }),
    ))
}

pub async fn list_my_submissions(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<AxumJson<Vec<MySubmissionResponse>>, StatusCode> {
    let user = auth::require_authenticated_user(&state.db, &headers).await?;

    let rows = sqlx::query_as::<_, MySubmissionDbRow>(
        r#"
        SELECT
            s.id,
            s.submission_type,
            s.status,
            r.revision_number,
            s.equipment_id,

            COALESCE(r.proposed_data->>'name', e.name, '')
                AS equipment_name,

            COALESCE(r.proposed_data->>'model_number', e.model_number, '')
                AS model_number,

            r.submitter_comment,
            s.created_at::text AS created_at,
            r.proposed_data,

            COALESCE(
                (
                    SELECT jsonb_agg(
                        jsonb_build_object(
                            'revision_number', sr.revision_number,
                            'decision', sr.decision,
                            'comments', sr.comments,
                            'reviewer_name', reviewer.name,
                            'reviewed_at', sr.reviewed_at
                        )
                        ORDER BY sr.reviewed_at ASC
                    )
                    FROM submission_reviews sr
                    LEFT JOIN users reviewer
                        ON reviewer.id = sr.reviewer_id
                    WHERE sr.submission_id = s.id
                ),
                '[]'::jsonb
            ) AS review_history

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

        LEFT JOIN equipment e
            ON e.id = s.equipment_id

        WHERE s.submitted_by = $1

        ORDER BY s.created_at DESC, s.id DESC
        "#,
    )
    .bind(user.id)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!("My submissions query failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let submissions = rows
        .into_iter()
        .map(|row| MySubmissionResponse {
            id: row.id,
            submission_type: row.submission_type,
            status: row.status,
            revision_number: row.revision_number,
            equipment_id: row.equipment_id,
            equipment_name: row.equipment_name,
            model_number: row.model_number,
            submitter_comment: row.submitter_comment,
            created_at: row.created_at,
            proposed_data: row.proposed_data.0,
            review_history: row.review_history.0,
        })
        .collect();

    Ok(AxumJson(submissions))
}

#[derive(Deserialize)]
pub struct ResubmitSubmissionRequest {
    #[serde(flatten)]
    pub proposed: NewEquipmentSubmission,

    pub expected_version: Option<i32>,
    pub reason: String,
}

async fn revise_submission_inner(
    state: &AppState,
    user_id: i64,
    submission_id: i64,
    payload: ResubmitSubmissionRequest,
    stored_images: &[StoredSubmissionImage],
) -> Result<CreateSubmissionResponse, StatusCode> {
    let reason = payload.reason.trim();

    if reason.is_empty() || reason.len() > 1000 {
        return Err(StatusCode::BAD_REQUEST);
    }

    validate_submission(&state.db, &payload.proposed).await?;

    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let submission = sqlx::query_as::<_, (String, String, Option<i64>)>(
        r#"
        SELECT submission_type, status, equipment_id
        FROM equipment_submissions
        WHERE id = $1
          AND submitted_by = $2
        FOR UPDATE
        "#,
    )
    .bind(submission_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::NOT_FOUND)?;

    let (submission_type, status, equipment_id) = submission;

    if status != "NEEDS_CHANGES" {
        return Err(StatusCode::CONFLICT);
    }

    let (latest_revision, previous_data) = sqlx::query_as::<_, (i32, SqlxJson<Value>)>(
        r#"
            SELECT revision_number, proposed_data
            FROM equipment_submission_revisions
            WHERE submission_id = $1
            ORDER BY revision_number DESC
            LIMIT 1
            "#,
    )
    .bind(submission_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::NOT_FOUND)?;

    let new_revision = latest_revision.checked_add(1).ok_or(StatusCode::CONFLICT)?;

    let mut proposed_data =
        serde_json::to_value(&payload.proposed).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if submission_type == "EDIT" {
        let equipment_id = equipment_id.ok_or(StatusCode::BAD_REQUEST)?;

        let previous_expected_version = previous_data
            .0
            .get("expected_version")
            .and_then(Value::as_i64)
            .and_then(|v| i32::try_from(v).ok());

        let expected_version = payload
            .expected_version
            .or(previous_expected_version)
            .ok_or(StatusCode::BAD_REQUEST)?;

        if expected_version <= 0 {
            return Err(StatusCode::BAD_REQUEST);
        }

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
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;

        if current.0 != expected_version || !current.1.eq_ignore_ascii_case("ACTIVE") {
            return Err(StatusCode::CONFLICT);
        }

        proposed_data["expected_version"] = json!(expected_version);
    } else if submission_type != "NEW" {
        return Err(StatusCode::BAD_REQUEST);
    }

    sqlx::query(
        r#"
        INSERT INTO equipment_submission_revisions (
            submission_id,
            revision_number,
            proposed_data,
            submitted_by,
            submitter_comment
        )
        VALUES ($1, $2, $3, $4, $5)
        "#,
    )
    .bind(submission_id)
    .bind(new_revision)
    .bind(SqlxJson(proposed_data))
    .bind(user_id)
    .bind(reason)
    .execute(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    insert_submission_image_rows(&mut tx, submission_id, new_revision, user_id, stored_images)
        .await?;

    sqlx::query(
        r#"
        UPDATE equipment_submissions
        SET
            status = 'PENDING',
            assigned_reviewer_id = NULL,
            updated_at = CURRENT_TIMESTAMP
        WHERE id = $1
        "#,
    )
    .bind(submission_id)
    .execute(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    sqlx::query(
        r#"
        INSERT INTO audit_events (
            actor_user_id,
            action,
            entity_type,
            entity_id,
            details
        )
        VALUES ($1, 'SUBMISSION_RESUBMITTED',
                'EQUIPMENT_SUBMISSION', $2, $3)
        "#,
    )
    .bind(user_id)
    .bind(submission_id)
    .bind(SqlxJson(json!({
        "submission_type": submission_type,
        "revision_number": new_revision,
        "reason": reason,
        "image_count": stored_images.len()
    })))
    .execute(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    tx.commit()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(CreateSubmissionResponse {
        id: submission_id,
        status: "PENDING".to_string(),
        revision_number: new_revision,
    })
}

pub async fn revise_submission(
    State(state): State<AppState>,
    Path(submission_id): Path<i64>,
    headers: HeaderMap,
    AxumJson(payload): AxumJson<ResubmitSubmissionRequest>,
) -> Result<(StatusCode, AxumJson<CreateSubmissionResponse>), StatusCode> {
    let user = auth::require_authenticated_user(&state.db, &headers).await?;

    let response = revise_submission_inner(&state, user.id, submission_id, payload, &[]).await?;

    Ok((StatusCode::CREATED, AxumJson(response)))
}

pub async fn revise_submission_with_images(
    State(state): State<AppState>,
    Path(submission_id): Path<i64>,
    headers: HeaderMap,
    multipart: Multipart,
) -> Result<(StatusCode, AxumJson<CreateSubmissionResponse>), StatusCode> {
    let user = auth::require_authenticated_user(&state.db, &headers).await?;

    let (payload_text, prepared_images) = parse_submission_multipart(multipart).await?;

    if prepared_images.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }

    let payload: ResubmitSubmissionRequest =
        serde_json::from_str(&payload_text).map_err(|_| StatusCode::BAD_REQUEST)?;

    let (stored_images, mut cleanup) = stage_prepared_submission_images(prepared_images).await?;

    let response =
        revise_submission_inner(&state, user.id, submission_id, payload, &stored_images).await?;

    cleanup.keep = true;

    Ok((StatusCode::CREATED, AxumJson(response)))
}

async fn create_edit_request_inner(
    state: &AppState,
    user_id: i64,
    equipment_id: i64,
    payload: EditEquipmentRequest,
    stored_images: &[StoredSubmissionImage],
) -> Result<CreateSubmissionResponse, StatusCode> {
    if payload.expected_version <= 0
        || payload.reason.trim().is_empty()
        || payload.reason.trim().len() > 1000
    {
        return Err(StatusCode::BAD_REQUEST);
    }

    validate_submission(&state.db, &payload.proposed).await?;

    let mut proposed_data =
        serde_json::to_value(&payload.proposed).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    proposed_data["expected_version"] = json!(payload.expected_version);

    let reason = payload.reason.trim().to_string();

    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let equipment = sqlx::query_as::<_, (i32, String)>(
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
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::NOT_FOUND)?;

    let (current_version, equipment_status) = equipment;

    if !equipment_status.eq_ignore_ascii_case("ACTIVE")
        || current_version != payload.expected_version
    {
        return Err(StatusCode::CONFLICT);
    }

    let has_open_request = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM equipment_submissions
            WHERE equipment_id = $1
              AND submission_type = 'EDIT'
              AND status IN ('PENDING', 'IN_REVIEW', 'NEEDS_CHANGES')
        )
        "#,
    )
    .bind(equipment_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if has_open_request {
        return Err(StatusCode::CONFLICT);
    }

    let submission_id = sqlx::query_scalar::<_, i64>(
        r#"
        INSERT INTO equipment_submissions (
            equipment_id,
            submission_type,
            submitted_by,
            status
        )
        VALUES ($1, 'EDIT', $2, 'PENDING')
        RETURNING id
        "#,
    )
    .bind(equipment_id)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    sqlx::query(
        r#"
        INSERT INTO equipment_submission_revisions (
            submission_id,
            revision_number,
            proposed_data,
            submitted_by,
            submitter_comment
        )
        VALUES ($1, 1, $2, $3, $4)
        "#,
    )
    .bind(submission_id)
    .bind(SqlxJson(proposed_data))
    .bind(user_id)
    .bind(&reason)
    .execute(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    insert_submission_image_rows(&mut tx, submission_id, 1, user_id, stored_images).await?;

    sqlx::query(
        r#"
        INSERT INTO audit_events (
            actor_user_id,
            action,
            entity_type,
            entity_id,
            details
        )
        VALUES ($1, 'EDIT_REQUEST_CREATED',
                'EQUIPMENT_SUBMISSION', $2, $3)
        "#,
    )
    .bind(user_id)
    .bind(submission_id)
    .bind(SqlxJson(json!({
        "equipment_id": equipment_id,
        "expected_version": payload.expected_version,
        "reason": reason,
        "image_count": stored_images.len()
    })))
    .execute(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    tx.commit()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(CreateSubmissionResponse {
        id: submission_id,
        status: "PENDING".to_string(),
        revision_number: 1,
    })
}

pub async fn create_edit_request(
    State(state): State<AppState>,
    Path(equipment_id): Path<i64>,
    headers: HeaderMap,
    AxumJson(payload): AxumJson<EditEquipmentRequest>,
) -> Result<(StatusCode, AxumJson<CreateSubmissionResponse>), StatusCode> {
    let user = auth::require_authenticated_user(&state.db, &headers).await?;

    let response = create_edit_request_inner(&state, user.id, equipment_id, payload, &[]).await?;

    Ok((StatusCode::CREATED, AxumJson(response)))
}

pub async fn create_edit_request_with_images(
    State(state): State<AppState>,
    Path(equipment_id): Path<i64>,
    headers: HeaderMap,
    multipart: Multipart,
) -> Result<(StatusCode, AxumJson<CreateSubmissionResponse>), StatusCode> {
    let user = auth::require_authenticated_user(&state.db, &headers).await?;

    let (payload_text, prepared_images) = parse_submission_multipart(multipart).await?;

    if prepared_images.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }

    let payload: EditEquipmentRequest =
        serde_json::from_str(&payload_text).map_err(|_| StatusCode::BAD_REQUEST)?;

    let (stored_images, mut cleanup) = stage_prepared_submission_images(prepared_images).await?;

    let response =
        create_edit_request_inner(&state, user.id, equipment_id, payload, &stored_images).await?;

    cleanup.keep = true;

    Ok((StatusCode::CREATED, AxumJson(response)))
}

#[cfg(test)]
mod optional_decimal_tests {
    use super::*;

    #[derive(Deserialize)]
    struct ToleranceTest {
        #[serde(default, deserialize_with = "deserialize_optional_decimal")]
        tolerance: Option<Decimal>,
    }

    #[test]
    fn accepts_explicit_null() {
        let result: ToleranceTest = serde_json::from_str(r#"{"tolerance":null}"#).unwrap();

        assert!(result.tolerance.is_none());
    }

    #[test]
    fn accepts_missing_field() {
        let result: ToleranceTest = serde_json::from_str("{}").unwrap();

        assert!(result.tolerance.is_none());
    }

    #[test]
    fn accepts_decimal_number() {
        let result: ToleranceTest = serde_json::from_str(r#"{"tolerance":1.25}"#).unwrap();

        assert_eq!(result.tolerance.unwrap().to_string(), "1.25");
    }
}
