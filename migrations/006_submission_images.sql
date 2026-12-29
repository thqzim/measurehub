-- =========================================
-- MEASUREHUB
-- Migration 006: Submission Photographs
-- =========================================

CREATE TABLE submission_images (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,

    submission_id BIGINT NOT NULL,
    revision_number INTEGER NOT NULL DEFAULT 1,

    storage_key TEXT NOT NULL UNIQUE,

    original_filename TEXT NOT NULL,
    mime_type TEXT NOT NULL,
    byte_size BIGINT NOT NULL,
    alt_text TEXT,

    uploaded_by BIGINT,
    promoted_image_id BIGINT UNIQUE,

    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT submission_images_revision_fk
        FOREIGN KEY (submission_id, revision_number)
        REFERENCES equipment_submission_revisions (
            submission_id,
            revision_number
        )
        ON DELETE RESTRICT,

    CONSTRAINT submission_images_uploaded_by_fk
        FOREIGN KEY (uploaded_by)
        REFERENCES users(id)
        ON DELETE SET NULL,

    CONSTRAINT submission_images_promoted_image_fk
        FOREIGN KEY (promoted_image_id)
        REFERENCES equipment_images(id)
        ON DELETE SET NULL,

    CONSTRAINT submission_images_mime_type_check
        CHECK (
            mime_type IN (
                'image/jpeg',
                'image/png',
                'image/webp'
            )
        ),

    CONSTRAINT submission_images_size_positive
        CHECK (byte_size > 0),

    CONSTRAINT submission_images_filename_not_blank
        CHECK (BTRIM(original_filename) <> ''),

    CONSTRAINT submission_images_revision_positive
        CHECK (revision_number >= 1)
);

CREATE INDEX submission_images_submission_idx
    ON submission_images(submission_id, revision_number, id);

CREATE INDEX submission_images_uploaded_by_idx
    ON submission_images(uploaded_by);

CREATE INDEX submission_images_promoted_image_idx
    ON submission_images(promoted_image_id)
    WHERE promoted_image_id IS NOT NULL;