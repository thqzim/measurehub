use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};

use axum::{
    Json,
    extract::State,
    http::{
        HeaderMap, HeaderValue, StatusCode,
        header::{COOKIE, SET_COOKIE},
    },
    response::{IntoResponse, Response},
};

use serde::{Deserialize, Serialize};
use serde_json::json;

use sha2::{Digest, Sha256};

use sqlx::{FromRow, PgPool, types::Json as SqlxJson};

use crate::AppState;

const SESSION_COOKIE: &str = "measurehub_session";
const SESSION_DURATION_DAYS: i64 = 7;

use std::sync::OnceLock;

const MIN_PASSWORD_CHARACTERS: usize = 12;
const MAX_PASSWORD_BYTES: usize = 1024;
const REVIEWER_ACCESS_CODE: &str = "MEASUREHUB-REVIEWER-DEMO-2026";

static DUMMY_PASSWORD_HASH: OnceLock<Result<String, StatusCode>> = OnceLock::new();

// ==========================================
// REQUEST STRUCTURES
// ==========================================

#[derive(Deserialize)]
pub struct RegisterRequest {
    name: String,
    email: String,
    password: String,
}

#[derive(Deserialize)]
pub struct LoginRequest {
    email: String,
    password: String,
}

#[derive(Deserialize)]
pub struct ReviewerAccessRequest {
    code: String,
}

// ==========================================
// RESPONSE STRUCTURES
// ==========================================

#[derive(Serialize, FromRow)]
pub struct AuthUserResponse {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub role: String,
}

#[derive(FromRow)]
struct NewUser {
    id: i64,
    name: String,
    email: String,
}

#[derive(FromRow)]
struct LoginUser {
    id: i64,
    name: String,
    email: String,
    password_hash: String,
    is_active: bool,
    role: String,
}

// ==========================================
// PASSWORD HASHING
// ==========================================

fn hash_password(password: &str) -> Result<String, StatusCode> {
    Argon2::default()
        .hash_password(password.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(|error| {
            tracing::error!("Password hashing failed: {error}");
            StatusCode::INTERNAL_SERVER_ERROR
        })
}

fn verify_password(password: &str, stored_hash: &str) -> Result<bool, StatusCode> {
    let parsed_hash = PasswordHash::new(stored_hash).map_err(|error| {
        tracing::error!("Stored password hash is invalid: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed_hash)
        .is_ok())
}

fn dummy_password_hash() -> Result<&'static str, StatusCode> {
    match DUMMY_PASSWORD_HASH.get_or_init(|| hash_password("measurehub-internal-dummy-password")) {
        Ok(hash) => Ok(hash.as_str()),
        Err(status) => Err(*status),
    }
}

// ==========================================
// SESSION TOKEN FUNCTIONS
// ==========================================

fn generate_session_token() -> Result<String, StatusCode> {
    let mut random_bytes = [0u8; 32];

    getrandom::fill(&mut random_bytes).map_err(|error| {
        tracing::error!("Session token generation failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(hex::encode(random_bytes))
}

fn hash_session_token(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());

    hex::encode(digest)
}

// Retrieve the authenticated user from the session cookie
pub async fn require_authenticated_user(
    db: &PgPool,
    headers: &HeaderMap,
) -> Result<AuthUserResponse, StatusCode> {
    let token = get_session_token(headers).ok_or(StatusCode::UNAUTHORIZED)?;

    let token_hash = hash_session_token(token);

    let user = sqlx::query_as::<_, AuthUserResponse>(
        "
        SELECT
            u.id,
            u.name,
            u.email,
            r.name AS role
        FROM auth_sessions s
        JOIN users u ON u.id = s.user_id
        JOIN roles r ON r.id = u.role_id
        WHERE s.token_hash = $1
          AND s.expires_at > CURRENT_TIMESTAMP
          AND s.revoked_at IS NULL
          AND u.is_active = TRUE
        ",
    )
    .bind(token_hash)
    .fetch_optional(db)
    .await
    .map_err(|error| {
        tracing::error!("User authentication failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?
    .ok_or(StatusCode::UNAUTHORIZED)?;

    Ok(user)
}

async fn create_session(db: &PgPool, user_id: i64) -> Result<String, StatusCode> {
    let token = generate_session_token()?;

    let token_hash = hash_session_token(&token);

    sqlx::query(
        "
        INSERT INTO auth_sessions (
            user_id,
            token_hash,
            expires_at
        )
        VALUES (
            $1,
            $2,
            CURRENT_TIMESTAMP + ($3 * INTERVAL '1 day')
        )
        ",
    )
    .bind(user_id)
    .bind(token_hash)
    .bind(SESSION_DURATION_DAYS)
    .execute(db)
    .await
    .map_err(|error| {
        tracing::error!("Session creation failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(token)
}

// ==========================================
// COOKIE FUNCTIONS
// ==========================================

fn get_session_token(headers: &HeaderMap) -> Option<&str> {
    let token = headers
        .get(COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .find_map(|part| {
            let (name, value) = part.trim().split_once('=')?;

            if name == SESSION_COOKIE {
                Some(value)
            } else {
                None
            }
        })?;

    if token.len() != 64 || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }

    Some(token)
}

fn cookie_secure_attribute() -> Result<&'static str, StatusCode> {
    let secure = match std::env::var("COOKIE_SECURE") {
        Ok(value) if value.trim().eq_ignore_ascii_case("true") => true,
        Ok(value) if value.trim().eq_ignore_ascii_case("false") => false,

        Ok(_) => {
            tracing::error!("Invalid COOKIE_SECURE setting");
            return Err(StatusCode::INTERNAL_SERVER_ERROR);
        }

        Err(std::env::VarError::NotPresent) => false,

        Err(error) => {
            tracing::error!("Unable to read COOKIE_SECURE: {error}");
            return Err(StatusCode::INTERNAL_SERVER_ERROR);
        }
    };

    let production = crate::is_production_environment()?;

    if production && !secure {
        tracing::error!("COOKIE_SECURE=true is required in production");

        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    }

    Ok(if secure { "; Secure" } else { "" })
}

fn set_session_cookie(response: &mut Response, token: &str) -> Result<(), StatusCode> {
    let secure_attribute = cookie_secure_attribute()?;

    let cookie = format!(
        "{}={}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}{}",
        SESSION_COOKIE,
        token,
        SESSION_DURATION_DAYS * 86400,
        secure_attribute
    );

    let value = HeaderValue::from_str(&cookie).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    response.headers_mut().insert(SET_COOKIE, value);

    Ok(())
}

fn clear_session_cookie(response: &mut Response) -> Result<(), StatusCode> {
    let secure_attribute = cookie_secure_attribute()?;

    let cookie = format!(
        "{}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{}",
        SESSION_COOKIE, secure_attribute
    );

    let value = HeaderValue::from_str(&cookie).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    response.headers_mut().insert(SET_COOKIE, value);

    Ok(())
}

// ==========================================
// REGISTER
// POST /api/auth/register
// ==========================================

pub async fn register(
    State(state): State<AppState>,
    Json(payload): Json<RegisterRequest>,
) -> Result<Response, StatusCode> {
    let name = payload.name.trim().to_string();

    let email = payload.email.trim().to_lowercase();

    let password = payload.password;

    // Basic input validation
    if name.is_empty()
        || name.chars().count() > 100
        || email.len() > 254
        || !email.contains('@')
        || email.chars().any(char::is_whitespace)
        || password.chars().count() < MIN_PASSWORD_CHARACTERS
        || password.len() > MAX_PASSWORD_BYTES
    {
        return Err(StatusCode::BAD_REQUEST);
    }

    // Hash the password before storing it
    let password_hash = hash_password(&password)?;

    // Find the default USER role
    let role_id = sqlx::query_scalar::<_, i64>("SELECT id FROM roles WHERE name = 'USER'")
        .fetch_one(&state.db)
        .await
        .map_err(|error| {
            tracing::error!("Default USER role not found: {error}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    // Create account
    let user = sqlx::query_as::<_, NewUser>(
        "
            INSERT INTO users (
                name,
                email,
                password_hash,
                role_id
            )
            VALUES ($1, $2, $3, $4)

            ON CONFLICT (email) DO NOTHING

            RETURNING id, name, email
            ",
    )
    .bind(name)
    .bind(email)
    .bind(password_hash)
    .bind(role_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|error| {
        tracing::error!("User registration failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?
    .ok_or(StatusCode::CONFLICT)?;

    // Create login session
    let token = create_session(&state.db, user.id).await?;

    // Return user information
    let mut response = (
        StatusCode::CREATED,
        Json(AuthUserResponse {
            id: user.id,
            name: user.name,
            email: user.email,
            role: "USER".to_string(),
        }),
    )
        .into_response();

    set_session_cookie(&mut response, &token)?;

    Ok(response)
}

// ==========================================
// LOGIN
// POST /api/auth/login
// ==========================================

pub async fn login(
    State(state): State<AppState>,
    Json(payload): Json<LoginRequest>,
) -> Result<Response, StatusCode> {
    let email = payload.email.trim().to_lowercase();

    if email.is_empty()
        || payload.password.is_empty()
        || payload.password.len() > MAX_PASSWORD_BYTES
    {
        return Err(StatusCode::BAD_REQUEST);
    }

    let user = sqlx::query_as::<_, LoginUser>(
        r#"
        SELECT
            u.id,
            u.name,
            u.email,
            u.password_hash,
            u.is_active,
            r.name AS role
        FROM users u
        JOIN roles r ON r.id = u.role_id
        WHERE u.email = $1
        "#,
    )
    .bind(email)
    .fetch_optional(&state.db)
    .await
    .map_err(|error| {
        tracing::error!("User login query failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let Some(user) = user else {
        // Perform a password verification even when the account does not exist.
        let dummy_hash = dummy_password_hash()?;

        let _ = verify_password(&payload.password, dummy_hash)?;

        return Err(StatusCode::UNAUTHORIZED);
    };

    // Verify the password before checking the account's active status.
    let password_valid = verify_password(&payload.password, &user.password_hash)?;

    if !password_valid || !user.is_active {
        // Use the same response for invalid credentials and inactive accounts.
        return Err(StatusCode::UNAUTHORIZED);
    }

    let token = create_session(&state.db, user.id).await?;

    let mut response = Json(AuthUserResponse {
        id: user.id,
        name: user.name,
        email: user.email,
        role: user.role,
    })
    .into_response();

    set_session_cookie(&mut response, &token)?;

    Ok(response)
}

// ==========================================
// CURRENT USER
// GET /api/auth/me
// ==========================================

pub async fn me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<AuthUserResponse>, StatusCode> {
    let user = require_authenticated_user(&state.db, &headers).await?;

    Ok(Json(user))
}

// ==========================================
// LOGOUT
// POST /api/auth/logout
// ==========================================

pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    // Revoke the current session if one exists
    if let Some(token) = get_session_token(&headers) {
        let token_hash = hash_session_token(token);

        sqlx::query(
            "
            UPDATE auth_sessions
            SET revoked_at = CURRENT_TIMESTAMP

            WHERE token_hash = $1
              AND revoked_at IS NULL
            ",
        )
        .bind(token_hash)
        .execute(&state.db)
        .await
        .map_err(|error| {
            tracing::error!("Session revocation failed: {error}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;
    }

    let mut response = StatusCode::NO_CONTENT.into_response();

    clear_session_cookie(&mut response)?;

    Ok(response)
}

// ==========================================
// ACTIVATE REVIEWER ACCESS
// POST /api/auth/reviewer-access
// ==========================================

pub async fn activate_reviewer(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<ReviewerAccessRequest>,
) -> Result<Json<AuthUserResponse>, StatusCode> {
    // 1. Require an authenticated and active user.
    let user = require_authenticated_user(&state.db, &headers).await?;

    // 2. Existing reviewers and administrators do not need activation.
    if user.role.eq_ignore_ascii_case("REVIEWER") || user.role.eq_ignore_ascii_case("ADMIN") {
        return Ok(Json(user));
    }

    // 3. Only ordinary USER accounts can be promoted.
    if !user.role.eq_ignore_ascii_case("USER") {
        return Err(StatusCode::FORBIDDEN);
    }

    // 4. Check the public demonstration code.
    if payload.code.trim() != REVIEWER_ACCESS_CODE {
        return Err(StatusCode::FORBIDDEN);
    }

    // 5. Start a database transaction.
    let mut tx = state.db.begin().await.map_err(|error| {
        tracing::error!("Reviewer activation transaction failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    // 6. Lock the user record and verify the current role again.
    let current_role = sqlx::query_scalar::<_, String>(
        r#"
        SELECT r.name
        FROM users u
        JOIN roles r ON r.id = u.role_id
        WHERE u.id = $1
          AND u.is_active = TRUE
        FOR UPDATE OF u
        "#,
    )
    .bind(user.id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!("Unable to verify reviewer account: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?
    .ok_or(StatusCode::UNAUTHORIZED)?;

    if !current_role.eq_ignore_ascii_case("USER") {
        return Err(StatusCode::CONFLICT);
    }

    // 7. Find the REVIEWER role.
    let reviewer_role_id =
        sqlx::query_scalar::<_, i64>("SELECT id FROM roles WHERE name = 'REVIEWER'")
            .fetch_optional(&mut *tx)
            .await
            .map_err(|error| {
                tracing::error!("Unable to find REVIEWER role: {error}");
                StatusCode::INTERNAL_SERVER_ERROR
            })?
            .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;

    // 8. Update the user's role.
    let update_result = sqlx::query(
        r#"
        UPDATE users
        SET role_id = $1
        WHERE id = $2
          AND is_active = TRUE
        "#,
    )
    .bind(reviewer_role_id)
    .bind(user.id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!("Reviewer role update failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    if update_result.rows_affected() != 1 {
        return Err(StatusCode::CONFLICT);
    }

    // 9. Record the promotion in the Audit Log.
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
    .bind("USER_ROLE_CHANGED")
    .bind("USER")
    .bind(user.id)
    .bind(SqlxJson(json!({
        "previous_role": "USER",
        "new_role": "REVIEWER",
        "method": "public_demo_access_code"
    })))
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!("Reviewer activation audit failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    // 10. Commit the role change and audit event together.
    tx.commit().await.map_err(|error| {
        tracing::error!("Reviewer activation commit failed: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    // 11. Return the updated user information.
    Ok(Json(AuthUserResponse {
        id: user.id,
        name: user.name,
        email: user.email,
        role: "REVIEWER".to_string(),
    }))
}
