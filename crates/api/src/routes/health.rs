use actix_web::{get, web, HttpResponse};
use serde_json::json;
use sqlx::PgPool;
use tracing::instrument;

#[utoipa::path(
    get,
    path = "/api/v1/health",
    tag = "health",
    responses(
        (status = 200, description = "Service is healthy"),
        (status = 503, description = "Service degraded — database unreachable"),
    )
)]
#[get("/health")]
#[instrument(skip(db))]
pub async fn health_check(db: web::Data<PgPool>) -> HttpResponse {
    let db_ok = sqlx::query("SELECT 1").execute(db.get_ref()).await.is_ok();

    let (http_status, status_str) = if db_ok {
        (actix_web::http::StatusCode::OK, "ok")
    } else {
        (actix_web::http::StatusCode::SERVICE_UNAVAILABLE, "degraded")
    };

    HttpResponse::build(http_status).json(json!({
        "status": status_str,
        "version": env!("CARGO_PKG_VERSION"),
        "checks": {
            "database": if db_ok { "ok" } else { "error" }
        }
    }))
}
