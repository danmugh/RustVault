use bigdecimal::BigDecimal;
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Serialize, ToSchema)]
pub struct OrderSummary {
    pub total: i64,
    pub pending: i64,
    pub filled: i64,
    pub settled: i64,
    pub cancelled: i64,
    pub total_volume: f64,
    pub by_pair: Vec<PairVolume>,
}

#[derive(Serialize, ToSchema)]
pub struct PairVolume {
    pub asset_pair: String,
    pub count: i64,
    pub volume: f64,
}

#[derive(Serialize, ToSchema)]
pub struct WalletsSummary {
    pub wallets: Vec<CurrencyBalance>,
}

#[derive(Serialize, ToSchema)]
pub struct CurrencyBalance {
    pub currency: String,
    /// Balance as a decimal string
    #[schema(value_type = String, example = "250.00000000")]
    pub balance: BigDecimal,
}
