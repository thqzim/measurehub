-- =========================================
-- MEASUREHUB
-- Migration 001: Core Tables
-- =========================================


-- 1. ROLES
-- Defines application user roles.

CREATE TABLE roles (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,

    name TEXT NOT NULL UNIQUE,

    description TEXT,

    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT roles_name_not_blank
        CHECK (BTRIM(name) <> '')
);


-- 2. USERS
-- Stores application users and their credentials.

CREATE TABLE users (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,

    name TEXT NOT NULL,

    email TEXT NOT NULL UNIQUE,

    password_hash TEXT NOT NULL,

    role_id BIGINT NOT NULL,

    is_active BOOLEAN NOT NULL DEFAULT TRUE,

    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT users_role_fk
        FOREIGN KEY (role_id)
        REFERENCES roles(id)
        ON DELETE RESTRICT,

    CONSTRAINT users_name_not_blank
        CHECK (BTRIM(name) <> ''),

    CONSTRAINT users_email_normalized
        CHECK (email <> '' AND email = LOWER(BTRIM(email))),

    CONSTRAINT users_password_hash_not_blank
        CHECK (BTRIM(password_hash) <> '')
);

CREATE INDEX users_role_id_idx
    ON users(role_id);


-- 3. MANUFACTURERS
-- Stores equipment manufacturers.

CREATE TABLE manufacturers (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,

    name TEXT NOT NULL,

    website_url TEXT,

    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT manufacturers_name_not_blank
        CHECK (name <> '' AND name = BTRIM(name))
);

-- Prevents duplicate manufacturer names regardless of capitalization.

CREATE UNIQUE INDEX manufacturers_name_lower_idx
    ON manufacturers(LOWER(name));


-- 4. EQUIPMENT TYPES
-- Defines the categories of equipment in MeasureHub.

CREATE TABLE equipment_types (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,

    code TEXT NOT NULL UNIQUE,

    name TEXT NOT NULL,

    description TEXT,

    is_active BOOLEAN NOT NULL DEFAULT TRUE,

    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT equipment_types_code_format
        CHECK (code ~ '^[A-Z0-9_]+$'),

    CONSTRAINT equipment_types_name_not_blank
        CHECK (name <> '' AND name = BTRIM(name))
);

CREATE UNIQUE INDEX equipment_types_name_lower_idx
    ON equipment_types(LOWER(name));


-- =========================================
-- INITIAL REFERENCE DATA
-- =========================================


-- Insert default user roles.

INSERT INTO roles (name, description)
VALUES
    ('USER', 'Can browse equipment and submit new records or edit requests'),
    ('REVIEWER', 'Can review, approve and reject submissions'),
    ('ADMIN', 'Can manage users and application settings')
ON CONFLICT (name) DO NOTHING;


-- Insert fictional manufacturers.

INSERT INTO manufacturers (name)
VALUES
    ('MechaWorks'),
    ('AgroTech'),
    ('IndustrialPro')
ON CONFLICT DO NOTHING;


-- Insert equipment categories.

INSERT INTO equipment_types (code, name, description)
VALUES
    (
        'HYDRAULIC',
        'Hydraulic Equipment',
        'Hydraulic cylinders, pumps and related equipment'
    ),
    (
        'AGRICULTURAL',
        'Agricultural Equipment',
        'Tractors, trailers and agricultural implements'
    ),
    (
        'INDUSTRIAL',
        'Industrial Components',
        'Industrial mechanical parts and components'
    ),
    (
        'LIFTING',
        'Lifting Equipment',
        'Cranes, lifting attachments and related equipment'
    )
ON CONFLICT (code) DO NOTHING;
