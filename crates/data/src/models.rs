use bigdecimal::BigDecimal;
use serde::Serialize;

#[derive(Serialize)]
pub struct OrderSummary {
    pub total: i64,
    pub pending: i64,
    pub filled: i64,
    pub settled: i64,
    pub cancelled: i64,
    pub total_volume: f64,
    pub by_pair: Vec<PairVolume>,
}

#[derive(Serialize)]
pub struct PairVolume {
    pub asset_pair: String,
    pub count: i64,
    pub volume: f64,
}

#[derive(Serialize)]
pub struct WalletsSummary {
    pub wallets: Vec<CurrencyBalance>,
}

#[derive(Serialize)]
pub struct CurrencyBalance {
    pub currency: String,
    pub balance: BigDecimal,
}
