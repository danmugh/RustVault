use actix_web::{get, post, web, HttpResponse};
use auth::middleware::AuthUser;
use bigdecimal::BigDecimal;
use chrono::{DateTime, Utc};
use common::AppError;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::str::FromStr;
use tracing::instrument;
use utoipa::ToSchema;
use uuid::Uuid;
use wallet::models::{LedgerEntry, Wallet};

#[derive(Deserialize, ToSchema)]
pub struct CreateWalletBody {
    #[schema(example = "USD")]
    pub currency: String,
}

#[utoipa::path(
    post,
    path = "/api/v1/wallets",
    tag = "wallets",
    request_body = CreateWalletBody,
    responses(
        (status = 201, description = "Wallet created", body = Wallet),
        (status = 400, description = "Invalid currency code"),
        (status = 401, description = "Unauthorized"),
        (status = 409, description = "Wallet for this currency already exists"),
    ),
    security(("bearer_auth" = []))
)]
#[post("/wallets")]
#[instrument(skip(body, pool, user))]
pub async fn create_wallet(
    body: web::Json<CreateWalletBody>,
    pool: web::Data<PgPool>,
    user: AuthUser,
) -> Result<HttpResponse, AppError> {
    let currency = body.currency.trim().to_uppercase();
    if currency.len() < 2 || currency.len() > 10 {
        return Err(AppError::BadRequest(
            "currency must be 2–10 characters".into(),
        ));
    }
    if !currency.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err(AppError::BadRequest(
            "currency must contain only letters".into(),
        ));
    }

    let wallet = sqlx::query_as::<_, Wallet>(
        "INSERT INTO wallets (user_id, currency) VALUES ($1, $2) RETURNING *",
    )
    .bind(user.user_id)
    .bind(&currency)
    .fetch_one(pool.get_ref())
    .await
    .map_err(|e: sqlx::Error| match e {
        sqlx::Error::Database(ref db)
            if db.constraint() == Some("wallets_user_id_currency_key") =>
        {
            AppError::Conflict(format!("{currency} wallet already exists"))
        }
        _ => AppError::Internal(e.to_string()),
    })?;

    Ok(HttpResponse::Created().json(wallet))
}

#[utoipa::path(
    get,
    path = "/api/v1/wallets",
    tag = "wallets",
    responses(
        (status = 200, description = "All wallets for the authenticated user", body = Vec<Wallet>),
        (status = 401, description = "Unauthorized"),
    ),
    security(("bearer_auth" = []))
)]
#[get("/wallets")]
#[instrument(skip(pool, user))]
pub async fn list_wallets(
    pool: web::Data<PgPool>,
    user: AuthUser,
) -> Result<HttpResponse, AppError> {
    let wallets = sqlx::query_as::<_, Wallet>(
        "SELECT * FROM wallets WHERE user_id = $1 ORDER BY created_at ASC",
    )
    .bind(user.user_id)
    .fetch_all(pool.get_ref())
    .await
    .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?;

    Ok(HttpResponse::Ok().json(wallets))
}

#[utoipa::path(
    get,
    path = "/api/v1/wallets/{id}",
    tag = "wallets",
    params(("id" = Uuid, Path, description = "Wallet ID")),
    responses(
        (status = 200, description = "Wallet detail", body = Wallet),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "Wallet not found"),
    ),
    security(("bearer_auth" = []))
)]
#[get("/wallets/{id}")]
#[instrument(skip(pool, user))]
pub async fn get_wallet(
    path: web::Path<Uuid>,
    pool: web::Data<PgPool>,
    user: AuthUser,
) -> Result<HttpResponse, AppError> {
    let wallet_id = path.into_inner();

    let wallet =
        sqlx::query_as::<_, Wallet>("SELECT * FROM wallets WHERE id = $1 AND user_id = $2")
            .bind(wallet_id)
            .bind(user.user_id)
            .fetch_optional(pool.get_ref())
            .await
            .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?
            .ok_or_else(|| AppError::NotFound(format!("wallet {wallet_id}")))?;

    Ok(HttpResponse::Ok().json(wallet))
}

#[derive(Deserialize, ToSchema)]
pub struct FundBody {
    /// Decimal amount as a string, e.g. "100.50"
    #[schema(example = "100.50")]
    pub amount: String,
    pub description: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct FundResponse {
    pub wallet: Wallet,
    pub entry: LedgerEntry,
}

#[utoipa::path(
    post,
    path = "/api/v1/wallets/{id}/deposit",
    tag = "wallets",
    params(("id" = Uuid, Path, description = "Wallet ID")),
    request_body = FundBody,
    responses(
        (status = 200, description = "Deposit successful", body = FundResponse),
        (status = 400, description = "Invalid amount"),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "Wallet not found"),
    ),
    security(("bearer_auth" = []))
)]
#[post("/wallets/{id}/deposit")]
#[instrument(skip(body, pool, user))]
pub async fn deposit(
    path: web::Path<Uuid>,
    body: web::Json<FundBody>,
    pool: web::Data<PgPool>,
    user: AuthUser,
) -> Result<HttpResponse, AppError> {
    let wallet_id = path.into_inner();
    let amount = BigDecimal::from_str(&body.amount)
        .map_err(|_| AppError::BadRequest("invalid amount".into()))?;
    if amount <= BigDecimal::from(0) {
        return Err(AppError::BadRequest("amount must be positive".into()));
    }
    let description = body.description.as_deref().unwrap_or("deposit").to_string();

    let mut tx = pool
        .begin()
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

    let wallet = sqlx::query_as::<_, Wallet>(
        "UPDATE wallets
         SET    balance    = balance + $1,
                updated_at = now()
         WHERE  id      = $2
           AND  user_id = $3
         RETURNING *",
    )
    .bind(&amount)
    .bind(wallet_id)
    .bind(user.user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?
    .ok_or_else(|| AppError::NotFound(format!("wallet {wallet_id}")))?;

    let entry = sqlx::query_as::<_, LedgerEntry>(
        "INSERT INTO ledger_entries (wallet_id, amount, direction, description)
         VALUES ($1, $2, 'credit', $3)
         RETURNING *",
    )
    .bind(wallet_id)
    .bind(&amount)
    .bind(&description)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?;

    tx.commit()
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

    Ok(HttpResponse::Ok().json(FundResponse { wallet, entry }))
}

#[utoipa::path(
    post,
    path = "/api/v1/wallets/{id}/withdraw",
    tag = "wallets",
    params(("id" = Uuid, Path, description = "Wallet ID")),
    request_body = FundBody,
    responses(
        (status = 200, description = "Withdrawal successful", body = FundResponse),
        (status = 400, description = "Invalid amount or insufficient balance"),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "Wallet not found"),
    ),
    security(("bearer_auth" = []))
)]
#[post("/wallets/{id}/withdraw")]
#[instrument(skip(body, pool, user))]
pub async fn withdraw(
    path: web::Path<Uuid>,
    body: web::Json<FundBody>,
    pool: web::Data<PgPool>,
    user: AuthUser,
) -> Result<HttpResponse, AppError> {
    let wallet_id = path.into_inner();
    let amount = BigDecimal::from_str(&body.amount)
        .map_err(|_| AppError::BadRequest("invalid amount".into()))?;
    if amount <= BigDecimal::from(0) {
        return Err(AppError::BadRequest("amount must be positive".into()));
    }
    let description = body
        .description
        .as_deref()
        .unwrap_or("withdrawal")
        .to_string();

    let mut tx = pool
        .begin()
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

    #[derive(sqlx::FromRow)]
    struct BalanceRow {
        balance: BigDecimal,
    }

    let row = sqlx::query_as::<_, BalanceRow>(
        "SELECT balance FROM wallets WHERE id = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(wallet_id)
    .bind(user.user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?
    .ok_or_else(|| AppError::NotFound(format!("wallet {wallet_id}")))?;

    if row.balance < amount {
        return Err(AppError::BadRequest("insufficient balance".into()));
    }

    let wallet = sqlx::query_as::<_, Wallet>(
        "UPDATE wallets
         SET    balance    = balance - $1,
                updated_at = now()
         WHERE  id = $2
         RETURNING *",
    )
    .bind(&amount)
    .bind(wallet_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?;

    let entry = sqlx::query_as::<_, LedgerEntry>(
        "INSERT INTO ledger_entries (wallet_id, amount, direction, description)
         VALUES ($1, $2, 'debit', $3)
         RETURNING *",
    )
    .bind(wallet_id)
    .bind(&amount)
    .bind(&description)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?;

    tx.commit()
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

    Ok(HttpResponse::Ok().json(FundResponse { wallet, entry }))
}

#[derive(Deserialize, ToSchema)]
pub struct TxQuery {
    #[schema(example = 20)]
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct TxListResponse {
    pub data: Vec<LedgerEntry>,
    pub next_cursor: Option<String>,
}

fn parse_cursor(cursor: &str) -> Option<(DateTime<Utc>, Uuid)> {
    let (ts, id) = cursor.split_once(':')?;
    let ms: i64 = ts.parse().ok()?;
    let created_at = DateTime::from_timestamp_millis(ms)?;
    let id = Uuid::parse_str(id).ok()?;
    Some((created_at, id))
}

fn make_cursor(entry: &LedgerEntry) -> String {
    format!("{}:{}", entry.created_at.timestamp_millis(), entry.id)
}

#[utoipa::path(
    get,
    path = "/api/v1/wallets/{id}/transactions",
    tag = "wallets",
    params(
        ("id"     = Uuid,          Path,  description = "Wallet ID"),
        ("limit"  = Option<i64>,   Query, description = "Page size (1–100, default 20)"),
        ("cursor" = Option<String>, Query, description = "Pagination cursor"),
    ),
    responses(
        (status = 200, description = "Paginated ledger entries", body = TxListResponse),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "Wallet not found"),
    ),
    security(("bearer_auth" = []))
)]
#[get("/wallets/{id}/transactions")]
#[instrument(skip(query, pool, user))]
pub async fn list_transactions(
    path: web::Path<Uuid>,
    query: web::Query<TxQuery>,
    pool: web::Data<PgPool>,
    user: AuthUser,
) -> Result<HttpResponse, AppError> {
    let wallet_id = path.into_inner();
    let limit = query.limit.unwrap_or(20).clamp(1, 100);

    sqlx::query("SELECT id FROM wallets WHERE id = $1 AND user_id = $2")
        .bind(wallet_id)
        .bind(user.user_id)
        .fetch_optional(pool.get_ref())
        .await
        .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?
        .ok_or_else(|| AppError::NotFound(format!("wallet {wallet_id}")))?;

    let (cursor_ts, cursor_id) = match &query.cursor {
        Some(c) => {
            let parsed =
                parse_cursor(c).ok_or_else(|| AppError::BadRequest("invalid cursor".into()))?;
            (Some(parsed.0), Some(parsed.1))
        }
        None => (None, None),
    };

    let rows = sqlx::query_as::<_, LedgerEntry>(
        r#"
        SELECT *
        FROM   ledger_entries
        WHERE  wallet_id = $1
          AND  (
               $2 IS NULL
               OR created_at < $2
               OR (created_at = $2 AND id < $3)
          )
        ORDER  BY created_at DESC, id DESC
        LIMIT  $4
        "#,
    )
    .bind(wallet_id)
    .bind(cursor_ts)
    .bind(cursor_id)
    .bind(limit + 1)
    .fetch_all(pool.get_ref())
    .await
    .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?;

    let has_more = rows.len() as i64 > limit;
    let mut data: Vec<LedgerEntry> = rows.into_iter().take(limit as usize).collect();
    let next_cursor = if has_more {
        data.last().map(make_cursor)
    } else {
        None
    };

    data.reverse();

    Ok(HttpResponse::Ok().json(TxListResponse { data, next_cursor }))
}
