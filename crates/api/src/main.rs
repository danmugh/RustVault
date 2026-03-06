use actix_web::{web, App, HttpServer};
use api::routes::data::EventBus;
use auth::jwt::JwtSecret;
use sqlx::postgres::PgPoolOptions;
use tokio::sync::broadcast;
use tracing::info;
use tracing_actix_web::TracingLogger;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    let cfg = api::config::Config::from_env()?;

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(&cfg.rust_log)),
        )
        .json()
        .init();

    info!(version = env!("CARGO_PKG_VERSION"), "Starting RustVault");

    let pool = PgPoolOptions::new()
        .max_connections(cfg.db_max_connections)
        .connect(&cfg.database_url)
        .await?;

    sqlx::migrate!("../../migrations").run(&pool).await?;
    info!("Database migrations applied");

    let redis_client = redis::Client::open(cfg.redis_url.as_str())?;
    let redis_conn = redis_client
        .get_multiplexed_tokio_connection()
        .await
        .map_err(|e| anyhow::anyhow!("Redis connection failed: {e}"))?;

    let (event_tx, _) = broadcast::channel::<(uuid::Uuid, String)>(1024);

    let pool = web::Data::new(pool);
    let redis = web::Data::new(redis_conn);
    let jwt_secret = web::Data::new(JwtSecret(cfg.jwt_secret.clone()));
    let event_tx: web::Data<EventBus> = web::Data::new(event_tx);
    let bind = cfg.bind_address();

    info!(%bind, "Listening");

    HttpServer::new(move || {
        App::new()
            .app_data(pool.clone())
            .app_data(redis.clone())
            .app_data(jwt_secret.clone())
            .app_data(event_tx.clone())
            .wrap(TracingLogger::default())
            .configure(api::routes::configure)
    })
    .bind(&bind)?
    .run()
    .await?;

    Ok(())
}
