use actix_web::{get, web, HttpResponse};
use auth::middleware::AuthUser;
use bigdecimal::BigDecimal;
use common::AppError;
use data::{CurrencyBalance, OrderSummary, PairVolume, WalletsSummary};
use sqlx::PgPool;
use tokio::sync::broadcast;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::StreamExt;
use tracing::instrument;
use uuid::Uuid;

/// Broadcast channel type: (user_id, JSON event string)
pub type EventBus = broadcast::Sender<(Uuid, String)>;

#[utoipa::path(
    get,
    path = "/api/v1/data/orders/summary",
    tag = "data",
    responses(
        (status = 200, description = "Aggregated order statistics for the authenticated user", body = OrderSummary),
        (status = 401, description = "Unauthorized"),
    ),
    security(("bearer_auth" = []))
)]
#[get("/data/orders/summary")]
#[instrument(skip(pool, user))]
pub async fn orders_summary(
    pool: web::Data<PgPool>,
    user: AuthUser,
) -> Result<HttpResponse, AppError> {
    #[derive(sqlx::FromRow)]
    struct CountsRow {
        total: i64,
        pending: i64,
        filled: i64,
        settled: i64,
        cancelled: i64,
        total_volume: f64,
    }

    let counts = sqlx::query_as::<_, CountsRow>(
        r#"
        SELECT
            COUNT(*)                                       AS total,
            COUNT(*) FILTER (WHERE status = 'pending')    AS pending,
            COUNT(*) FILTER (WHERE status = 'filled')     AS filled,
            COUNT(*) FILTER (WHERE status = 'settled')    AS settled,
            COUNT(*) FILTER (WHERE status = 'cancelled')  AS cancelled,
            COALESCE(SUM(quantity * price), 0)            AS total_volume
        FROM   orders
        WHERE  user_id = $1
        "#,
    )
    .bind(user.user_id)
    .fetch_one(pool.get_ref())
    .await
    .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?;

    #[derive(sqlx::FromRow)]
    struct PairRow {
        asset_pair: String,
        count: i64,
        volume: f64,
    }

    let pairs = sqlx::query_as::<_, PairRow>(
        r#"
        SELECT
            asset_pair,
            COUNT(*)              AS count,
            SUM(quantity * price) AS volume
        FROM   orders
        WHERE  user_id = $1
        GROUP  BY asset_pair
        ORDER  BY volume DESC
        "#,
    )
    .bind(user.user_id)
    .fetch_all(pool.get_ref())
    .await
    .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?;

    let summary = OrderSummary {
        total: counts.total,
        pending: counts.pending,
        filled: counts.filled,
        settled: counts.settled,
        cancelled: counts.cancelled,
        total_volume: counts.total_volume,
        by_pair: pairs
            .into_iter()
            .map(|r| PairVolume {
                asset_pair: r.asset_pair,
                count: r.count,
                volume: r.volume,
            })
            .collect(),
    };

    Ok(HttpResponse::Ok().json(summary))
}

#[utoipa::path(
    get,
    path = "/api/v1/data/wallets/summary",
    tag = "data",
    responses(
        (status = 200, description = "Wallet balances summary for the authenticated user", body = WalletsSummary),
        (status = 401, description = "Unauthorized"),
    ),
    security(("bearer_auth" = []))
)]
#[get("/data/wallets/summary")]
#[instrument(skip(pool, user))]
pub async fn wallets_summary(
    pool: web::Data<PgPool>,
    user: AuthUser,
) -> Result<HttpResponse, AppError> {
    #[derive(sqlx::FromRow)]
    struct BalRow {
        currency: String,
        balance: BigDecimal,
    }

    let rows = sqlx::query_as::<_, BalRow>(
        "SELECT currency, balance FROM wallets WHERE user_id = $1 ORDER BY currency ASC",
    )
    .bind(user.user_id)
    .fetch_all(pool.get_ref())
    .await
    .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?;

    let summary = WalletsSummary {
        wallets: rows
            .into_iter()
            .map(|r| CurrencyBalance {
                currency: r.currency,
                balance: r.balance,
            })
            .collect(),
    };

    Ok(HttpResponse::Ok().json(summary))
}

#[utoipa::path(
    get,
    path = "/api/v1/data/stream",
    tag = "data",
    responses(
        (status = 200, description = "Server-Sent Events stream of real-time order events (text/event-stream)"),
        (status = 401, description = "Unauthorized"),
    ),
    security(("bearer_auth" = []))
)]
#[get("/data/stream")]
#[instrument(skip(tx, user))]
pub async fn event_stream(tx: web::Data<EventBus>, user: AuthUser) -> HttpResponse {
    let my_id = user.user_id;
    let rx = tx.subscribe();

    let stream = BroadcastStream::new(rx).filter_map(move |msg| match msg {
        Ok((uid, json)) if uid == my_id => Some(Ok::<_, actix_web::Error>(web::Bytes::from(
            format!("data: {json}\n\n"),
        ))),
        _ => None,
    });

    HttpResponse::Ok()
        .content_type("text/event-stream")
        .insert_header(("Cache-Control", "no-cache"))
        .insert_header(("X-Accel-Buffering", "no"))
        .streaming(stream)
}
