use actix_web::{web, App, HttpServer};
use sqlx::postgres::PgPoolOptions;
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

    let pool = web::Data::new(pool);
    let bind = cfg.bind_address();

    info!(%bind, "Listening");

    HttpServer::new(move || {
        App::new()
            .app_data(pool.clone())
            .wrap(TracingLogger::default())
            .configure(api::routes::configure)
    })
    .bind(&bind)?
    .run()
    .await?;

    Ok(())
}
