use actix_web::web;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

pub mod api_keys;
pub mod auth;
pub mod data;
pub mod health;
pub mod orders;
pub mod wallets;

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(
        SwaggerUi::new("/docs/{_:.*}")
            .url("/api-docs/openapi.json", crate::openapi::ApiDoc::openapi()),
    )
    .service(
        web::scope("/api/v1")
            .service(health::health_check)
            .service(auth::register)
            .service(auth::login)
            .service(auth::refresh)
            .service(api_keys::create_key)
            .service(api_keys::list_keys)
            .service(api_keys::revoke_key)
            .service(orders::create_order)
            .service(orders::list_orders)
            .service(orders::get_order)
            .service(orders::get_order_status)
            .service(orders::cancel_order)
            .service(wallets::create_wallet)
            .service(wallets::list_wallets)
            .service(wallets::get_wallet)
            .service(wallets::deposit)
            .service(wallets::withdraw)
            .service(wallets::list_transactions)
            .service(data::orders_summary)
            .service(data::wallets_summary)
            .service(data::event_stream),
    );
}
