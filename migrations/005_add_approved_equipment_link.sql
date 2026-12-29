-- =========================================
-- MEASUREHUB
-- Migration 005: Link approved submissions
-- =========================================

ALTER TABLE equipment_submissions
ADD COLUMN resulting_equipment_id BIGINT;

ALTER TABLE equipment_submissions
ADD CONSTRAINT submissions_resulting_equipment_fk
FOREIGN KEY (resulting_equipment_id)
REFERENCES equipment(id)
ON DELETE RESTRICT;

CREATE UNIQUE INDEX equipment_submissions_resulting_equipment_idx
ON equipment_submissions(resulting_equipment_id)
WHERE resulting_equipment_id IS NOT NULL;
