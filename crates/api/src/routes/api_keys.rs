use actix_web::{delete, get, post, web, HttpResponse};
use auth::{keys, middleware::AuthUser};
use chrono::{DateTime, Utc};
use common::AppError;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use tracing::instrument;
use uuid::Uuid;

#[derive(Deserialize)]
pub struct CreateKeyBody {
    pub name: String,
    pub scopes: Vec<String>,
}

#[derive(Serialize)]
pub struct CreatedKeyResponse {
    pub id: Uuid,
    pub key: String,
    pub prefix: String,
    pub name: String,
    pub scopes: Vec<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct CreatedRow {
    id: Uuid,
    created_at: DateTime<Utc>,
}

#[post("/api-keys")]
#[instrument(skip(body, pool, user))]
pub async fn create_key(
    body: web::Json<CreateKeyBody>,
    pool: web::Data<PgPool>,
    user: AuthUser,
) -> Result<HttpResponse, AppError> {
    let name = body.name.trim();
    if name.is_empty() || name.len() > 100 {
        return Err(AppError::BadRequest("name must be 1–100 characters".into()));
    }

    let (raw_key, key_hash, prefix) = keys::generate();

    let row = sqlx::query_as::<_, CreatedRow>(
        "INSERT INTO api_keys (user_id, key_hash, prefix, name, scopes)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id, created_at",
    )
    .bind(user.user_id)
    .bind(&key_hash)
    .bind(&prefix)
    .bind(&body.name)
    .bind(&body.scopes[..])
    .fetch_one(pool.get_ref())
    .await
    .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?;

    Ok(HttpResponse::Created().json(CreatedKeyResponse {
        id: row.id,
        key: raw_key,
        prefix,
        name: body.name.clone(),
        scopes: body.scopes.clone(),
        created_at: row.created_at,
    }))
}

#[derive(Serialize)]
pub struct KeySummary {
    pub id: Uuid,
    pub prefix: String,
    pub name: String,
    pub scopes: Vec<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct KeyRow {
    id: Uuid,
    prefix: String,
    name: String,
    scopes: Vec<String>,
    created_at: DateTime<Utc>,
}

#[get("/api-keys")]
#[instrument(skip(pool, user))]
pub async fn list_keys(pool: web::Data<PgPool>, user: AuthUser) -> Result<HttpResponse, AppError> {
    let rows = sqlx::query_as::<_, KeyRow>(
        "SELECT id, prefix, name, scopes, created_at
         FROM   api_keys
         WHERE  user_id    = $1
           AND  revoked_at IS NULL
         ORDER  BY created_at DESC",
    )
    .bind(user.user_id)
    .fetch_all(pool.get_ref())
    .await
    .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?;

    let summary: Vec<KeySummary> = rows
        .into_iter()
        .map(|r| KeySummary {
            id: r.id,
            prefix: r.prefix,
            name: r.name,
            scopes: r.scopes,
            created_at: r.created_at,
        })
        .collect();

    Ok(HttpResponse::Ok().json(summary))
}

#[delete("/api-keys/{id}")]
#[instrument(skip(pool, user))]
pub async fn revoke_key(
    path: web::Path<Uuid>,
    pool: web::Data<PgPool>,
    user: AuthUser,
) -> Result<HttpResponse, AppError> {
    let key_id = path.into_inner();

    let result = sqlx::query(
        "UPDATE api_keys
         SET    revoked_at = now()
         WHERE  id         = $1
           AND  user_id    = $2
           AND  revoked_at IS NULL",
    )
    .bind(key_id)
    .bind(user.user_id)
    .execute(pool.get_ref())
    .await
    .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound(format!("api key {key_id}")));
    }

    Ok(HttpResponse::NoContent().finish())
}
