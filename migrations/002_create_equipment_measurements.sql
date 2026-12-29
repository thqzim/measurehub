-- =========================================
-- MEASUREHUB
-- Migration 002: Equipment and Measurements
-- =========================================


-- 1. UNITS
-- Defines supported physical measurement units.

CREATE TABLE units (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,

    code TEXT NOT NULL UNIQUE,

    symbol TEXT NOT NULL,

    quantity_type TEXT NOT NULL,

    conversion_to_base NUMERIC(24, 12) NOT NULL,

    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT units_quantity_type_check
        CHECK (
            quantity_type IN (
                'LENGTH',
                'MASS',
                'VOLUME',
                'PRESSURE'
            )
        ),

    CONSTRAINT units_conversion_positive
        CHECK (conversion_to_base > 0),

    CONSTRAINT units_code_format
        CHECK (code ~ '^[A-Z0-9_]+$'),

    CONSTRAINT units_id_quantity_type_unique
        UNIQUE (id, quantity_type)
);

-- 2. MEASUREMENT ATTRIBUTES

CREATE TABLE measurement_attributes (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,

    code TEXT NOT NULL UNIQUE,

    name TEXT NOT NULL,

    quantity_type TEXT NOT NULL,

    canonical_unit_id BIGINT NOT NULL,

    description TEXT,

    is_active BOOLEAN NOT NULL DEFAULT TRUE,

    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT attributes_code_format
        CHECK (code ~ '^[A-Z0-9_]+$'),

    CONSTRAINT attributes_name_not_blank
        CHECK (BTRIM(name) <> ''),

    CONSTRAINT attributes_unit_quantity_fk
        FOREIGN KEY (canonical_unit_id, quantity_type)
        REFERENCES units(id, quantity_type)
        ON DELETE RESTRICT
);

CREATE UNIQUE INDEX measurement_attributes_name_lower_idx
    ON measurement_attributes(LOWER(name));

-- 3. EQUIPMENT
-- Stores approved equipment records.

CREATE TABLE equipment (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,

    manufacturer_id BIGINT NOT NULL,

    equipment_type_id BIGINT NOT NULL,

    name TEXT NOT NULL,

    model_number TEXT NOT NULL,

    description TEXT,

    status TEXT NOT NULL DEFAULT 'ACTIVE',

    current_version INTEGER NOT NULL DEFAULT 1,

    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT equipment_manufacturer_fk
        FOREIGN KEY (manufacturer_id)
        REFERENCES manufacturers(id)
        ON DELETE RESTRICT,

    CONSTRAINT equipment_type_fk
        FOREIGN KEY (equipment_type_id)
        REFERENCES equipment_types(id)
        ON DELETE RESTRICT,

    CONSTRAINT equipment_name_not_blank
        CHECK (BTRIM(name) <> ''),

    CONSTRAINT equipment_model_not_blank
        CHECK (BTRIM(model_number) <> ''),

    CONSTRAINT equipment_status_check
        CHECK (status IN ('ACTIVE', 'ARCHIVED')),

    CONSTRAINT equipment_version_positive
        CHECK (current_version >= 1)
);

CREATE UNIQUE INDEX equipment_manufacturer_model_idx
    ON equipment(manufacturer_id, LOWER(model_number));

CREATE INDEX equipment_type_id_idx
    ON equipment(equipment_type_id);

CREATE INDEX equipment_status_idx
    ON equipment(status);

CREATE INDEX equipment_name_lower_idx
    ON equipment(LOWER(name));

-- 4. EQUIPMENT MEASUREMENTS
-- Stores the physical specifications of equipment.

CREATE TABLE equipment_measurements (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,

    equipment_id BIGINT NOT NULL,

    attribute_id BIGINT NOT NULL,

    value NUMERIC(20, 6) NOT NULL,

    tolerance_plus NUMERIC(20, 6),

    tolerance_minus NUMERIC(20, 6),

    notes TEXT,

    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT measurement_equipment_fk
        FOREIGN KEY (equipment_id)
        REFERENCES equipment(id)
        ON DELETE CASCADE,

    CONSTRAINT measurement_attribute_fk
        FOREIGN KEY (attribute_id)
        REFERENCES measurement_attributes(id)
        ON DELETE RESTRICT,

    CONSTRAINT measurement_unique_attribute
        UNIQUE (equipment_id, attribute_id),

    CONSTRAINT tolerance_plus_nonnegative
        CHECK (tolerance_plus IS NULL OR tolerance_plus >= 0),

    CONSTRAINT tolerance_minus_nonnegative
        CHECK (tolerance_minus IS NULL OR tolerance_minus >= 0)
);

CREATE INDEX equipment_measurements_attribute_idx
    ON equipment_measurements(attribute_id);

-- 5. EQUIPMENT IMAGES
-- Stores references and metadata for approved images.

CREATE TABLE equipment_images (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,

    equipment_id BIGINT NOT NULL,

    storage_key TEXT NOT NULL UNIQUE,

    original_filename TEXT NOT NULL,

    mime_type TEXT NOT NULL,

    byte_size BIGINT NOT NULL,

    is_primary BOOLEAN NOT NULL DEFAULT FALSE,

    display_order INTEGER NOT NULL DEFAULT 0,

    alt_text TEXT,

    uploaded_by BIGINT,

    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT equipment_images_equipment_fk
        FOREIGN KEY (equipment_id)
        REFERENCES equipment(id)
        ON DELETE CASCADE,

    CONSTRAINT equipment_images_uploaded_by_fk
        FOREIGN KEY (uploaded_by)
        REFERENCES users(id)
        ON DELETE SET NULL,

    CONSTRAINT equipment_images_mime_type_check
        CHECK (
            mime_type IN (
                'image/jpeg',
                'image/png',
                'image/webp'
            )
        ),

    CONSTRAINT equipment_images_size_positive
        CHECK (byte_size > 0),

    CONSTRAINT equipment_images_order_nonnegative
        CHECK (display_order >= 0),

    CONSTRAINT equipment_images_filename_not_blank
        CHECK (BTRIM(original_filename) <> '')
);

CREATE INDEX equipment_images_equipment_idx
    ON equipment_images(equipment_id);

CREATE UNIQUE INDEX equipment_images_one_primary_idx
    ON equipment_images(equipment_id)
    WHERE is_primary = TRUE;

-- =========================================
-- INITIAL UNIT DATA
-- =========================================

INSERT INTO units (code, symbol, quantity_type, conversion_to_base)
VALUES
    ('MM', 'mm', 'LENGTH', 1),
    ('CM', 'cm', 'LENGTH', 10),
    ('M', 'm', 'LENGTH', 1000),
    ('IN', 'in', 'LENGTH', 25.4),

    ('KG', 'kg', 'MASS', 1),
    ('G', 'g', 'MASS', 0.001),
    ('TONNE', 't', 'MASS', 1000),

    ('L', 'L', 'VOLUME', 1),
    ('ML', 'mL', 'VOLUME', 0.001),
    ('M3', 'm3', 'VOLUME', 1000),

    ('BAR', 'bar', 'PRESSURE', 1),
    ('KPA', 'kPa', 'PRESSURE', 0.01),
    ('PA', 'Pa', 'PRESSURE', 0.00001),
    ('MPA', 'MPa', 'PRESSURE', 10)

ON CONFLICT (code) DO NOTHING;

-- =========================================
-- INITIAL MEASUREMENT ATTRIBUTES
-- =========================================

INSERT INTO measurement_attributes
    (code, name, quantity_type, canonical_unit_id, description)

SELECT
    attributes.code,
    attributes.name,
    attributes.quantity_type,
    units.id,
    attributes.description

FROM (
    VALUES
        ('OVERALL_LENGTH', 'Overall Length', 'LENGTH',
         'MM', 'Total length of equipment'),

        ('OVERALL_WIDTH', 'Overall Width', 'LENGTH',
         'MM', 'Total width of equipment'),

        ('OVERALL_HEIGHT', 'Overall Height', 'LENGTH',
         'MM', 'Total height of equipment'),

        ('WORKING_WIDTH', 'Working Width', 'LENGTH',
         'MM', 'Width during operation'),

        ('WORKING_DEPTH', 'Working Depth', 'LENGTH',
         'MM', 'Depth during operation'),

        ('OUTER_DIAMETER', 'Outer Diameter', 'LENGTH',
         'MM', 'External diameter'),

        ('INNER_DIAMETER', 'Inner Diameter', 'LENGTH',
         'MM', 'Internal diameter'),

        ('STROKE_LENGTH', 'Stroke Length', 'LENGTH',
         'MM', 'Maximum linear travel'),

        ('THICKNESS', 'Thickness', 'LENGTH',
         'MM', 'Material or component thickness'),

        ('WEIGHT', 'Weight', 'MASS',
         'KG', 'Equipment mass'),

        ('CAPACITY', 'Capacity', 'VOLUME',
         'L', 'Volume capacity'),

        ('OPERATING_PRESSURE', 'Operating Pressure', 'PRESSURE',
         'BAR', 'Operating pressure rating')

) AS attributes(code, name, quantity_type, unit_code, description)

JOIN units ON units.code = attributes.unit_code

ON CONFLICT (code) DO NOTHING;