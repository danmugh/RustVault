use actix_web::{post, web, HttpResponse};
use auth::jwt::{self, JwtSecret};
use auth::password;
use common::AppError;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use tracing::instrument;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Deserialize, ToSchema)]
pub struct RegisterBody {
    #[schema(example = "user@example.com")]
    pub email: String,
    #[schema(example = "s3cur3p@ssword")]
    pub password: String,
}

#[derive(Serialize, ToSchema)]
pub struct RegisterResponse {
    pub id: Uuid,
    pub email: String,
    pub role: String,
}

#[derive(sqlx::FromRow)]
struct RegisterRow {
    id: Uuid,
    email: String,
    role: String,
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/register",
    tag = "auth",
    request_body = RegisterBody,
    responses(
        (status = 201, description = "User registered successfully", body = RegisterResponse),
        (status = 400, description = "Invalid email or password too short"),
        (status = 409, description = "Email already registered"),
    )
)]
#[post("/auth/register")]
#[instrument(skip(body, pool))]
pub async fn register(
    body: web::Json<RegisterBody>,
    pool: web::Data<PgPool>,
) -> Result<HttpResponse, AppError> {
    let email = body.email.trim();
    if email.len() > 254 || !email.contains('@') {
        return Err(AppError::BadRequest("invalid email address".into()));
    }
    if body.password.len() < 8 {
        return Err(AppError::BadRequest(
            "password must be at least 8 characters".into(),
        ));
    }

    let hash = password::hash(&body.password).map_err(|e| AppError::Internal(e.to_string()))?;

    let row = sqlx::query_as::<_, RegisterRow>(
        "INSERT INTO users (email, password_hash) VALUES ($1, $2)
         RETURNING id, email, role",
    )
    .bind(email)
    .bind(&hash)
    .fetch_one(pool.get_ref())
    .await
    .map_err(|e| match e {
        sqlx::Error::Database(ref db) if db.constraint() == Some("users_email_key") => {
            AppError::Conflict(format!("email already registered: {}", email))
        }
        _ => AppError::Internal(e.to_string()),
    })?;

    Ok(HttpResponse::Created().json(RegisterResponse {
        id: row.id,
        email: row.email,
        role: row.role,
    }))
}

#[derive(Deserialize, ToSchema)]
pub struct LoginBody {
    #[schema(example = "user@example.com")]
    pub email: String,
    #[schema(example = "s3cur3p@ssword")]
    pub password: String,
}

#[derive(Serialize, ToSchema)]
pub struct TokenResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: String,
    pub expires_in: u64,
}

#[derive(sqlx::FromRow)]
struct LoginRow {
    id: Uuid,
    email: String,
    password_hash: String,
    role: String,
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/login",
    tag = "auth",
    request_body = LoginBody,
    responses(
        (status = 200, description = "Login successful", body = TokenResponse),
        (status = 401, description = "Invalid credentials"),
    )
)]
#[post("/auth/login")]
#[instrument(skip(body, pool, secret))]
pub async fn login(
    body: web::Json<LoginBody>,
    pool: web::Data<PgPool>,
    secret: web::Data<JwtSecret>,
) -> Result<HttpResponse, AppError> {
    let user = sqlx::query_as::<_, LoginRow>(
        "SELECT id, email, password_hash, role FROM users WHERE email = $1",
    )
    .bind(&body.email)
    .fetch_optional(pool.get_ref())
    .await
    .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?
    .ok_or_else(|| AppError::Unauthorized("invalid credentials".into()))?;

    let ok = password::verify(&body.password, &user.password_hash)
        .map_err(|e| AppError::Internal(e.to_string()))?;
    if !ok {
        return Err(AppError::Unauthorized("invalid credentials".into()));
    }

    let access = jwt::issue_access(user.id, &user.email, &user.role, &secret.0)
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let refresh_tok = jwt::issue_refresh(user.id, &user.email, &user.role, &secret.0)
        .map_err(|e| AppError::Internal(e.to_string()))?;

    Ok(HttpResponse::Ok().json(TokenResponse {
        access_token: access,
        refresh_token: refresh_tok,
        token_type: "Bearer".into(),
        expires_in: 900,
    }))
}

#[derive(Deserialize, ToSchema)]
pub struct RefreshBody {
    pub refresh_token: String,
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/refresh",
    tag = "auth",
    request_body = RefreshBody,
    responses(
        (status = 200, description = "Tokens refreshed", body = TokenResponse),
        (status = 401, description = "Invalid or expired refresh token"),
    )
)]
#[post("/auth/refresh")]
#[instrument(skip(body, secret))]
pub async fn refresh(
    body: web::Json<RefreshBody>,
    secret: web::Data<JwtSecret>,
) -> Result<HttpResponse, AppError> {
    let claims = jwt::decode_refresh(&body.refresh_token, &secret.0)
        .map_err(|_| AppError::Unauthorized("invalid refresh token".into()))?;

    let access = jwt::issue_access(claims.sub, &claims.email, &claims.role, &secret.0)
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let new_refresh = jwt::issue_refresh(claims.sub, &claims.email, &claims.role, &secret.0)
        .map_err(|e| AppError::Internal(e.to_string()))?;

    Ok(HttpResponse::Ok().json(TokenResponse {
        access_token: access,
        refresh_token: new_refresh,
        token_type: "Bearer".into(),
        expires_in: 900,
    }))
}
