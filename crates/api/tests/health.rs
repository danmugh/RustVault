use actix_web::{test, web, App};
use sqlx::postgres::PgPoolOptions;

#[actix_rt::test]
#[ignore = "requires running PostgreSQL (set DATABASE_URL)"]
async fn health_returns_200_when_db_is_up() {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");

    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&database_url)
        .await
        .expect("Failed to connect to test database");

    let pool_data = web::Data::new(pool);

    let app = test::init_service(
        App::new()
            .app_data(pool_data.clone())
            .configure(api::routes::configure),
    )
    .await;

    let req = test::TestRequest::get().uri("/api/v1/health").to_request();

    let resp = test::call_service(&app, req).await;

    assert_eq!(resp.status(), 200);

    let body: serde_json::Value = test::read_body_json(resp).await;
    assert_eq!(body["status"], "ok");
    assert!(body["version"].is_string());
    assert_eq!(body["checks"]["database"], "ok");
}
