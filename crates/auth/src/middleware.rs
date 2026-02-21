use actix_web::{web, FromRequest, HttpRequest};
use common::AppError;
use sqlx::PgPool;
use std::{future::Future, pin::Pin};
use uuid::Uuid;

use crate::{jwt, keys, rate_limit};

pub struct AuthUser {
    pub user_id: Uuid,
    pub email: String,
    pub role: String,
    pub scopes: Option<Vec<String>>,
}

#[derive(sqlx::FromRow)]
struct ApiKeyRow {
    id: Uuid,
    user_id: Uuid,
    scopes: Vec<String>,
    email: String,
    role: String,
}

impl FromRequest for AuthUser {
    type Error = AppError;
    type Future = Pin<Box<dyn Future<Output = Result<Self, Self::Error>>>>;

    fn from_request(req: &HttpRequest, _: &mut actix_web::dev::Payload) -> Self::Future {
        let req = req.clone();
        Box::pin(async move {
            if let Some(v) = req.headers().get("Authorization") {
                let header = v
                    .to_str()
                    .map_err(|_| AppError::Unauthorized("invalid header".into()))?;
                if let Some(token) = header.strip_prefix("Bearer ") {
                    let secret = req
                        .app_data::<web::Data<jwt::JwtSecret>>()
                        .ok_or_else(|| AppError::Internal("jwt secret missing".into()))?;
                    let claims = jwt::decode_access(token, &secret.0)
                        .map_err(|_| AppError::Unauthorized("invalid token".into()))?;
                    return Ok(AuthUser {
                        user_id: claims.sub,
                        email: claims.email,
                        role: claims.role,
                        scopes: None,
                    });
                }
            }

            if let Some(v) = req.headers().get("X-API-Key") {
                let raw_key = v
                    .to_str()
                    .map_err(|_| AppError::Unauthorized("invalid key".into()))?;

                let pool = req
                    .app_data::<web::Data<PgPool>>()
                    .ok_or_else(|| AppError::Internal("db pool missing".into()))?;

                let redis = req
                    .app_data::<web::Data<redis::aio::MultiplexedConnection>>()
                    .ok_or_else(|| AppError::Internal("redis missing".into()))?;

                let key_hash = keys::hash_key(raw_key);

                let row = sqlx::query_as::<_, ApiKeyRow>(
                    r#"
                    SELECT ak.id, ak.user_id, ak.scopes, u.email, u.role
                    FROM   api_keys ak
                    JOIN   users    u  ON u.id = ak.user_id
                    WHERE  ak.key_hash  = $1
                      AND  ak.revoked_at IS NULL
                    "#,
                )
                .bind(&key_hash)
                .fetch_optional(pool.get_ref())
                .await
                .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?
                .ok_or_else(|| AppError::Unauthorized("invalid API key".into()))?;

                let mut conn = redis.get_ref().clone();
                let allowed = rate_limit::check(&mut conn, &row.id.to_string(), 100)
                    .await
                    .map_err(|_| AppError::Internal("rate limit check failed".into()))?;
                if !allowed {
                    return Err(AppError::TooManyRequests);
                }

                return Ok(AuthUser {
                    user_id: row.user_id,
                    email: row.email,
                    role: row.role,
                    scopes: Some(row.scopes),
                });
            }

            Err(AppError::Unauthorized("missing credentials".into()))
        })
    }
}
