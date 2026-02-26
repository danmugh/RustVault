use common::AppError;
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq)]
pub enum OrderStatus {
    Pending,
    Filled,
    Settled,
    Cancelled,
}

impl OrderStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            OrderStatus::Pending => "pending",
            OrderStatus::Filled => "filled",
            OrderStatus::Settled => "settled",
            OrderStatus::Cancelled => "cancelled",
        }
    }

    pub fn can_transition_to(&self, next: &OrderStatus) -> bool {
        matches!(
            (self, next),
            (OrderStatus::Pending, OrderStatus::Filled)
                | (OrderStatus::Pending, OrderStatus::Cancelled)
                | (OrderStatus::Filled, OrderStatus::Settled)
        )
    }

    pub fn transition_to(&self, next: OrderStatus) -> Result<OrderStatus, AppError> {
        if self.can_transition_to(&next) {
            Ok(next)
        } else {
            Err(AppError::BadRequest(format!(
                "cannot transition from '{}' to '{}'",
                self.as_str(),
                next.as_str()
            )))
        }
    }
}

impl FromStr for OrderStatus {
    type Err = AppError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "pending" => Ok(OrderStatus::Pending),
            "filled" => Ok(OrderStatus::Filled),
            "settled" => Ok(OrderStatus::Settled),
            "cancelled" => Ok(OrderStatus::Cancelled),
            other => Err(AppError::BadRequest(format!("unknown status: {other}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_can_fill() {
        assert!(OrderStatus::Pending.can_transition_to(&OrderStatus::Filled));
    }

    #[test]
    fn pending_can_cancel() {
        assert!(OrderStatus::Pending.can_transition_to(&OrderStatus::Cancelled));
    }

    #[test]
    fn filled_can_settle() {
        assert!(OrderStatus::Filled.can_transition_to(&OrderStatus::Settled));
    }

    #[test]
    fn filled_cannot_cancel() {
        assert!(!OrderStatus::Filled.can_transition_to(&OrderStatus::Cancelled));
    }

    #[test]
    fn settled_has_no_transitions() {
        assert!(!OrderStatus::Settled.can_transition_to(&OrderStatus::Pending));
        assert!(!OrderStatus::Settled.can_transition_to(&OrderStatus::Filled));
        assert!(!OrderStatus::Settled.can_transition_to(&OrderStatus::Cancelled));
    }

    #[test]
    fn cancelled_has_no_transitions() {
        assert!(!OrderStatus::Cancelled.can_transition_to(&OrderStatus::Pending));
        assert!(!OrderStatus::Cancelled.can_transition_to(&OrderStatus::Filled));
        assert!(!OrderStatus::Cancelled.can_transition_to(&OrderStatus::Settled));
    }

    #[test]
    fn invalid_status_string_errors() {
        assert!("unknown".parse::<OrderStatus>().is_err());
    }
}
