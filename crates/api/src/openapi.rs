use utoipa::{
    openapi::security::{Http, HttpAuthScheme, SecurityScheme},
    Modify, OpenApi,
};

// Route-local request/response types
use crate::routes::{
    api_keys::{CreateKeyBody, CreatedKeyResponse, KeySummary},
    auth::{LoginBody, RefreshBody, RegisterBody, RegisterResponse, TokenResponse},
    orders::{CreateOrderBody, ListQuery, ListResponse, StatusResponse},
    wallets::{CreateWalletBody, FundBody, FundResponse, TxListResponse, TxQuery},
};

// External crate model types (imported directly to avoid namespace conflict with
// `crate::routes::data` which would shadow the external `data` crate)
use data::{CurrencyBalance, OrderSummary, PairVolume, WalletsSummary};
use orders::models::Order;
use wallet::models::{LedgerEntry, Wallet};

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "bearer_auth",
                SecurityScheme::Http(Http::new(HttpAuthScheme::Bearer)),
            );
        }
    }
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "RustVault API",
        version = "0.1.0",
        description = "Trading vault API — authentication, orders, wallets, and real-time events.",
        license(name = "MIT"),
    ),
    paths(
        // Health
        crate::routes::health::health_check,
        // Auth
        crate::routes::auth::register,
        crate::routes::auth::login,
        crate::routes::auth::refresh,
        // API Keys
        crate::routes::api_keys::create_key,
        crate::routes::api_keys::list_keys,
        crate::routes::api_keys::revoke_key,
        // Orders
        crate::routes::orders::create_order,
        crate::routes::orders::list_orders,
        crate::routes::orders::get_order,
        crate::routes::orders::get_order_status,
        crate::routes::orders::cancel_order,
        // Wallets
        crate::routes::wallets::create_wallet,
        crate::routes::wallets::list_wallets,
        crate::routes::wallets::get_wallet,
        crate::routes::wallets::deposit,
        crate::routes::wallets::withdraw,
        crate::routes::wallets::list_transactions,
        // Data / Analytics
        crate::routes::data::orders_summary,
        crate::routes::data::wallets_summary,
        crate::routes::data::event_stream,
    ),
    components(schemas(
        // Auth
        RegisterBody, RegisterResponse,
        LoginBody, TokenResponse,
        RefreshBody,
        // API Keys
        CreateKeyBody, CreatedKeyResponse, KeySummary,
        // Orders
        CreateOrderBody, ListQuery, ListResponse, StatusResponse,
        Order,
        // Wallets
        CreateWalletBody, FundBody, FundResponse, TxQuery, TxListResponse,
        Wallet, LedgerEntry,
        // Data
        OrderSummary, PairVolume, WalletsSummary, CurrencyBalance,
    )),
    tags(
        (name = "health",   description = "Service health check"),
        (name = "auth",     description = "Register, login, and token refresh"),
        (name = "api-keys", description = "Manage long-lived API keys"),
        (name = "orders",   description = "Create and manage trading orders"),
        (name = "wallets",  description = "Wallet balances and ledger entries"),
        (name = "data",     description = "Analytics summaries and real-time SSE stream"),
    ),
    modifiers(&SecurityAddon),
)]
pub struct ApiDoc;
