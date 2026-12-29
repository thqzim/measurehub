-- =========================================
-- MEASUREHUB
-- Migration 003: Review Workflow and History
-- =========================================

-- 1. EQUIPMENT SUBMISSIONS
CREATE TABLE equipment_submissions (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,

    submission_type TEXT NOT NULL,
    equipment_id BIGINT,

    submitted_by BIGINT NOT NULL,
    assigned_reviewer_id BIGINT,

    status TEXT NOT NULL DEFAULT 'PENDING',

    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT submissions_type_check
        CHECK (submission_type IN ('NEW', 'EDIT')),

    CONSTRAINT submissions_status_check
        CHECK (
            status IN (
                'PENDING',
                'IN_REVIEW',
                'NEEDS_CHANGES',
                'APPROVED',
                'REJECTED',
                'CANCELLED'
            )
        ),

    CONSTRAINT submissions_target_check
        CHECK (
            (submission_type = 'NEW' AND equipment_id IS NULL)
            OR
            (submission_type = 'EDIT' AND equipment_id IS NOT NULL)
        ),

    CONSTRAINT submissions_equipment_fk
        FOREIGN KEY (equipment_id)
        REFERENCES equipment(id)
        ON DELETE RESTRICT,

    CONSTRAINT submissions_submitted_by_fk
        FOREIGN KEY (submitted_by)
        REFERENCES users(id)
        ON DELETE RESTRICT,

    CONSTRAINT submissions_reviewer_fk
        FOREIGN KEY (assigned_reviewer_id)
        REFERENCES users(id)
        ON DELETE SET NULL
);

CREATE INDEX equipment_submissions_status_idx
    ON equipment_submissions(status);

CREATE INDEX equipment_submissions_submitted_by_idx
    ON equipment_submissions(submitted_by);

CREATE INDEX equipment_submissions_equipment_idx
    ON equipment_submissions(equipment_id);


-- 2. SUBMISSION REVISIONS
CREATE TABLE equipment_submission_revisions (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,

    submission_id BIGINT NOT NULL,
    revision_number INTEGER NOT NULL,

    proposed_data JSONB NOT NULL,
    submitter_comment TEXT,

    submitted_by BIGINT NOT NULL,

    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT submission_revisions_submission_fk
        FOREIGN KEY (submission_id)
        REFERENCES equipment_submissions(id)
        ON DELETE RESTRICT,

    CONSTRAINT submission_revisions_user_fk
        FOREIGN KEY (submitted_by)
        REFERENCES users(id)
        ON DELETE RESTRICT,

    CONSTRAINT submission_revisions_number_positive
        CHECK (revision_number >= 1),

    CONSTRAINT submission_revisions_json_object
        CHECK (jsonb_typeof(proposed_data) = 'object'),

    CONSTRAINT submission_revisions_unique
        UNIQUE (submission_id, revision_number)
);


-- 3. SUBMISSION REVIEWS
CREATE TABLE submission_reviews (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,

    submission_id BIGINT NOT NULL,
    revision_number INTEGER NOT NULL,

    reviewer_id BIGINT NOT NULL,

    decision TEXT NOT NULL,
    comments TEXT,

    reviewed_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT submission_reviews_revision_fk
        FOREIGN KEY (submission_id, revision_number)
        REFERENCES equipment_submission_revisions(
            submission_id,
            revision_number
        )
        ON DELETE RESTRICT,

    CONSTRAINT submission_reviews_reviewer_fk
        FOREIGN KEY (reviewer_id)
        REFERENCES users(id)
        ON DELETE RESTRICT,

    CONSTRAINT submission_reviews_decision_check
        CHECK (
            decision IN (
                'APPROVED',
                'REJECTED',
                'NEEDS_CHANGES'
            )
        )
);

CREATE INDEX submission_reviews_submission_idx
    ON submission_reviews(submission_id);


-- 4. APPROVED EQUIPMENT VERSION HISTORY
CREATE TABLE equipment_versions (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,

    equipment_id BIGINT NOT NULL,
    version_number INTEGER NOT NULL,

    snapshot JSONB NOT NULL,

    changed_by BIGINT,
    source_submission_id BIGINT,

    change_reason TEXT,

    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT equipment_versions_equipment_fk
        FOREIGN KEY (equipment_id)
        REFERENCES equipment(id)
        ON DELETE RESTRICT,

    CONSTRAINT equipment_versions_user_fk
        FOREIGN KEY (changed_by)
        REFERENCES users(id)
        ON DELETE SET NULL,

    CONSTRAINT equipment_versions_submission_fk
        FOREIGN KEY (source_submission_id)
        REFERENCES equipment_submissions(id)
        ON DELETE SET NULL,

    CONSTRAINT equipment_versions_number_positive
        CHECK (version_number >= 1),

    CONSTRAINT equipment_versions_snapshot_object
        CHECK (jsonb_typeof(snapshot) = 'object'),

    CONSTRAINT equipment_versions_unique
        UNIQUE (equipment_id, version_number)
);

CREATE INDEX equipment_versions_equipment_idx
    ON equipment_versions(equipment_id);


-- 5. AUDIT EVENTS
CREATE TABLE audit_events (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,

    actor_user_id BIGINT,

    action TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id BIGINT NOT NULL,

    details JSONB NOT NULL DEFAULT '{}'::jsonb,

    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT audit_events_actor_fk
        FOREIGN KEY (actor_user_id)
        REFERENCES users(id)
        ON DELETE SET NULL,

    CONSTRAINT audit_events_action_not_blank
        CHECK (BTRIM(action) <> ''),

    CONSTRAINT audit_events_entity_type_not_blank
        CHECK (BTRIM(entity_type) <> ''),

    CONSTRAINT audit_events_details_object
        CHECK (jsonb_typeof(details) = 'object')
);

CREATE INDEX audit_events_created_at_idx
    ON audit_events(created_at DESC);

CREATE INDEX audit_events_entity_idx
    ON audit_events(entity_type, entity_id);

CREATE INDEX audit_events_actor_idx
    ON audit_events(actor_user_id);

    