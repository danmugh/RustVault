use chrono::Utc;
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const ACCESS_TTL_SECS: i64 = 15 * 60;
const REFRESH_TTL_SECS: i64 = 7 * 24 * 60 * 60;

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: Uuid,
    pub email: String,
    pub role: String,
    pub token_type: String,
    pub exp: usize,
    pub iat: usize,
}

pub struct JwtSecret(pub String);

pub fn issue_access(sub: Uuid, email: &str, role: &str, secret: &str) -> anyhow::Result<String> {
    issue(sub, email, role, "access", ACCESS_TTL_SECS, secret)
}

pub fn issue_refresh(sub: Uuid, email: &str, role: &str, secret: &str) -> anyhow::Result<String> {
    issue(sub, email, role, "refresh", REFRESH_TTL_SECS, secret)
}

fn issue(
    sub: Uuid,
    email: &str,
    role: &str,
    token_type: &str,
    ttl: i64,
    secret: &str,
) -> anyhow::Result<String> {
    let now = Utc::now().timestamp() as usize;
    let claims = Claims {
        sub,
        email: email.to_string(),
        role: role.to_string(),
        token_type: token_type.to_string(),
        iat: now,
        exp: (Utc::now().timestamp() + ttl) as usize,
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(Into::into)
}

pub fn decode_access(token: &str, secret: &str) -> anyhow::Result<Claims> {
    let data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )?;
    if data.claims.token_type != "access" {
        anyhow::bail!("not an access token");
    }
    Ok(data.claims)
}

pub fn decode_refresh(token: &str, secret: &str) -> anyhow::Result<Claims> {
    let data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )?;
    if data.claims.token_type != "refresh" {
        anyhow::bail!("not a refresh token");
    }
    Ok(data.claims)
}
