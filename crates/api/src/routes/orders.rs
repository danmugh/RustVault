use actix_web::{get, post, put, web, HttpResponse};
use auth::middleware::AuthUser;
use chrono::{DateTime, Utc};
use common::AppError;
use orders::{models::Order, state::OrderStatus};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::str::FromStr;
use tracing::instrument;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::routes::data::EventBus;

fn publish(tx: &EventBus, user_id: Uuid, event: &str, order: &Order) {
    if let Ok(json) = serde_json::to_string(&serde_json::json!({
        "event": event,
        "data": order,
    })) {
        let _ = tx.send((user_id, json));
    }
}

#[derive(Deserialize, ToSchema)]
pub struct CreateOrderBody {
    #[schema(example = "BTC/USD")]
    pub asset_pair: String,
    #[schema(example = "buy")]
    pub side: String,
    #[schema(example = 0.5)]
    pub quantity: f64,
    #[schema(example = 45000.0)]
    pub price: f64,
}

#[utoipa::path(
    post,
    path = "/api/v1/orders",
    tag = "orders",
    request_body = CreateOrderBody,
    responses(
        (status = 201, description = "Order created", body = Order),
        (status = 400, description = "Invalid input"),
        (status = 401, description = "Unauthorized"),
    ),
    security(("bearer_auth" = []))
)]
#[post("/orders")]
#[instrument(skip(body, pool, user, tx))]
pub async fn create_order(
    body: web::Json<CreateOrderBody>,
    pool: web::Data<PgPool>,
    user: AuthUser,
    tx: web::Data<EventBus>,
) -> Result<HttpResponse, AppError> {
    let asset_pair = body.asset_pair.trim().to_string();
    if asset_pair.is_empty() || asset_pair.len() > 20 {
        return Err(AppError::BadRequest(
            "asset_pair must be 1–20 characters".into(),
        ));
    }
    if !asset_pair
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '/' || c == '-')
    {
        return Err(AppError::BadRequest(
            "asset_pair may only contain letters, digits, '/' and '-'".into(),
        ));
    }
    if !matches!(body.side.as_str(), "buy" | "sell") {
        return Err(AppError::BadRequest("side must be 'buy' or 'sell'".into()));
    }
    if body.quantity <= 0.0 {
        return Err(AppError::BadRequest("quantity must be positive".into()));
    }
    if body.price <= 0.0 {
        return Err(AppError::BadRequest("price must be positive".into()));
    }

    let order = sqlx::query_as::<_, Order>(
        "INSERT INTO orders (user_id, asset_pair, side, quantity, price)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING *",
    )
    .bind(user.user_id)
    .bind(&asset_pair)
    .bind(&body.side)
    .bind(body.quantity)
    .bind(body.price)
    .fetch_one(pool.get_ref())
    .await
    .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?;

    publish(&tx, user.user_id, "order.created", &order);

    Ok(HttpResponse::Created().json(order))
}

#[derive(Deserialize, ToSchema)]
pub struct ListQuery {
    pub status: Option<String>,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    #[schema(example = 20)]
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct ListResponse {
    pub data: Vec<Order>,
    pub next_cursor: Option<String>,
}

fn parse_cursor(cursor: &str) -> Option<(DateTime<Utc>, Uuid)> {
    let (ts, id) = cursor.split_once(':')?;
    let ms: i64 = ts.parse().ok()?;
    let created_at = DateTime::from_timestamp_millis(ms)?;
    let id = Uuid::parse_str(id).ok()?;
    Some((created_at, id))
}

fn make_cursor(order: &Order) -> String {
    format!("{}:{}", order.created_at.timestamp_millis(), order.id)
}

#[utoipa::path(
    get,
    path = "/api/v1/orders",
    tag = "orders",
    params(
        ("status" = Option<String>, Query, description = "Filter by status: pending | filled | settled | cancelled"),
        ("from"   = Option<String>, Query, description = "Filter from timestamp (RFC3339)"),
        ("to"     = Option<String>, Query, description = "Filter to timestamp (RFC3339)"),
        ("limit"  = Option<i64>,   Query, description = "Page size (1–100, default 20)"),
        ("cursor" = Option<String>, Query, description = "Pagination cursor from previous response"),
    ),
    responses(
        (status = 200, description = "Paginated order list", body = ListResponse),
        (status = 401, description = "Unauthorized"),
    ),
    security(("bearer_auth" = []))
)]
#[get("/orders")]
#[instrument(skip(query, pool, user))]
pub async fn list_orders(
    query: web::Query<ListQuery>,
    pool: web::Data<PgPool>,
    user: AuthUser,
) -> Result<HttpResponse, AppError> {
    let limit = query.limit.unwrap_or(20).clamp(1, 100);

    if let Some(ref s) = query.status {
        OrderStatus::from_str(s)?;
    }

    let (cursor_ts, cursor_id) = match &query.cursor {
        Some(c) => {
            let parsed =
                parse_cursor(c).ok_or_else(|| AppError::BadRequest("invalid cursor".into()))?;
            (Some(parsed.0), Some(parsed.1))
        }
        None => (None, None),
    };

    let rows = sqlx::query_as::<_, Order>(
        r#"
        SELECT *
        FROM   orders
        WHERE  user_id = $1
          AND  (status = $2       OR $2 IS NULL)
          AND  (created_at >= $3  OR $3 IS NULL)
          AND  (created_at <= $4  OR $4 IS NULL)
          AND  (
               $5 IS NULL
               OR created_at < $5
               OR (created_at = $5 AND id < $6)
          )
        ORDER  BY created_at DESC, id DESC
        LIMIT  $7
        "#,
    )
    .bind(user.user_id)
    .bind(&query.status)
    .bind(query.from)
    .bind(query.to)
    .bind(cursor_ts)
    .bind(cursor_id)
    .bind(limit + 1)
    .fetch_all(pool.get_ref())
    .await
    .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?;

    let has_more = rows.len() as i64 > limit;
    let mut data: Vec<Order> = rows.into_iter().take(limit as usize).collect();
    let next_cursor = if has_more {
        data.last().map(make_cursor)
    } else {
        None
    };

    // reverse so oldest-first within page
    data.reverse();

    Ok(HttpResponse::Ok().json(ListResponse { data, next_cursor }))
}

#[utoipa::path(
    get,
    path = "/api/v1/orders/{id}",
    tag = "orders",
    params(("id" = Uuid, Path, description = "Order ID")),
    responses(
        (status = 200, description = "Order detail", body = Order),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "Order not found"),
    ),
    security(("bearer_auth" = []))
)]
#[get("/orders/{id}")]
#[instrument(skip(pool, user))]
pub async fn get_order(
    path: web::Path<Uuid>,
    pool: web::Data<PgPool>,
    user: AuthUser,
) -> Result<HttpResponse, AppError> {
    let order_id = path.into_inner();

    let order = sqlx::query_as::<_, Order>("SELECT * FROM orders WHERE id = $1 AND user_id = $2")
        .bind(order_id)
        .bind(user.user_id)
        .fetch_optional(pool.get_ref())
        .await
        .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?
        .ok_or_else(|| AppError::NotFound(format!("order {order_id}")))?;

    Ok(HttpResponse::Ok().json(order))
}

#[derive(Serialize, ToSchema)]
pub struct StatusResponse {
    pub id: Uuid,
    pub status: String,
}

#[utoipa::path(
    get,
    path = "/api/v1/orders/{id}/status",
    tag = "orders",
    params(("id" = Uuid, Path, description = "Order ID")),
    responses(
        (status = 200, description = "Order status", body = StatusResponse),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "Order not found"),
    ),
    security(("bearer_auth" = []))
)]
#[get("/orders/{id}/status")]
#[instrument(skip(pool, user))]
pub async fn get_order_status(
    path: web::Path<Uuid>,
    pool: web::Data<PgPool>,
    user: AuthUser,
) -> Result<HttpResponse, AppError> {
    let order_id = path.into_inner();

    #[derive(sqlx::FromRow)]
    struct Row {
        id: Uuid,
        status: String,
    }

    let row =
        sqlx::query_as::<_, Row>("SELECT id, status FROM orders WHERE id = $1 AND user_id = $2")
            .bind(order_id)
            .bind(user.user_id)
            .fetch_optional(pool.get_ref())
            .await
            .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?
            .ok_or_else(|| AppError::NotFound(format!("order {order_id}")))?;

    Ok(HttpResponse::Ok().json(StatusResponse {
        id: row.id,
        status: row.status,
    }))
}

#[utoipa::path(
    put,
    path = "/api/v1/orders/{id}/cancel",
    tag = "orders",
    params(("id" = Uuid, Path, description = "Order ID")),
    responses(
        (status = 200, description = "Order cancelled", body = Order),
        (status = 400, description = "Invalid state transition"),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "Order not found"),
    ),
    security(("bearer_auth" = []))
)]
#[put("/orders/{id}/cancel")]
#[instrument(skip(pool, user, tx))]
pub async fn cancel_order(
    path: web::Path<Uuid>,
    pool: web::Data<PgPool>,
    user: AuthUser,
    tx: web::Data<EventBus>,
) -> Result<HttpResponse, AppError> {
    let order_id = path.into_inner();

    #[derive(sqlx::FromRow)]
    struct StatusRow {
        status: String,
    }

    let row =
        sqlx::query_as::<_, StatusRow>("SELECT status FROM orders WHERE id = $1 AND user_id = $2")
            .bind(order_id)
            .bind(user.user_id)
            .fetch_optional(pool.get_ref())
            .await
            .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?
            .ok_or_else(|| AppError::NotFound(format!("order {order_id}")))?;

    let current: OrderStatus = row.status.parse()?;
    current.transition_to(OrderStatus::Cancelled)?;

    let order = sqlx::query_as::<_, Order>(
        "UPDATE orders
         SET    status = 'cancelled', updated_at = now()
         WHERE  id      = $1
           AND  user_id = $2
         RETURNING *",
    )
    .bind(order_id)
    .bind(user.user_id)
    .fetch_one(pool.get_ref())
    .await
    .map_err(|e: sqlx::Error| AppError::Internal(e.to_string()))?;

    publish(&tx, user.user_id, "order.cancelled", &order);

    Ok(HttpResponse::Ok().json(order))
}
