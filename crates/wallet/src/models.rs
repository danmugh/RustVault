use bigdecimal::BigDecimal;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct Wallet {
    pub id: Uuid,
    pub user_id: Uuid,
    pub currency: String,
    /// Current balance as a decimal string (e.g. "100.00000000")
    #[schema(value_type = String, example = "100.00000000")]
    pub balance: BigDecimal,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct LedgerEntry {
    pub id: Uuid,
    pub wallet_id: Uuid,
    /// Transaction amount as a decimal string
    #[schema(value_type = String, example = "50.00000000")]
    pub amount: BigDecimal,
    /// "credit" or "debit"
    pub direction: String,
    pub description: String,
    pub created_at: DateTime<Utc>,
}
