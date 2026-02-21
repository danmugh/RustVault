use actix_web::{HttpResponse, ResponseError};
use serde_json::json;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Unauthorized: {0}")]
    Unauthorized(String),

    #[error("Forbidden")]
    Forbidden,

    #[error("Bad request: {0}")]
    BadRequest(String),

    #[error("Conflict: {0}")]
    Conflict(String),

    #[error("Too many requests")]
    TooManyRequests,

    #[error("Internal server error")]
    Internal(String),
}

impl ResponseError for AppError {
    fn error_response(&self) -> HttpResponse {
        let (status, code) = match self {
            AppError::NotFound(_) => (actix_web::http::StatusCode::NOT_FOUND, "NOT_FOUND"),
            AppError::Unauthorized(_) => {
                (actix_web::http::StatusCode::UNAUTHORIZED, "UNAUTHORIZED")
            }
            AppError::Forbidden => (actix_web::http::StatusCode::FORBIDDEN, "FORBIDDEN"),
            AppError::BadRequest(_) => (actix_web::http::StatusCode::BAD_REQUEST, "BAD_REQUEST"),
            AppError::Conflict(_) => (actix_web::http::StatusCode::CONFLICT, "CONFLICT"),
            AppError::TooManyRequests => (
                actix_web::http::StatusCode::TOO_MANY_REQUESTS,
                "TOO_MANY_REQUESTS",
            ),
            AppError::Internal(_) => (
                actix_web::http::StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL_ERROR",
            ),
        };

        HttpResponse::build(status).json(json!({
            "error": {
                "code": code,
                "message": self.to_string()
            }
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn not_found_message() {
        let err = AppError::NotFound("order abc-123".to_string());
        assert_eq!(err.to_string(), "Not found: order abc-123");
    }

    #[test]
    fn unauthorized_message() {
        let err = AppError::Unauthorized("token expired".to_string());
        assert_eq!(err.to_string(), "Unauthorized: token expired");
    }

    #[test]
    fn bad_request_message() {
        let err = AppError::BadRequest("missing `amount` field".to_string());
        assert_eq!(err.to_string(), "Bad request: missing `amount` field");
    }

    #[test]
    fn forbidden_message() {
        let err = AppError::Forbidden;
        assert_eq!(err.to_string(), "Forbidden");
    }

    #[test]
    fn conflict_message() {
        let err = AppError::Conflict("order already exists".to_string());
        assert_eq!(err.to_string(), "Conflict: order already exists");
    }

    #[test]
    fn too_many_requests_message() {
        let err = AppError::TooManyRequests;
        assert_eq!(err.to_string(), "Too many requests");
    }

    #[test]
    fn internal_message() {
        let err = AppError::Internal("db pool exhausted".to_string());
        assert_eq!(err.to_string(), "Internal server error");
    }
}
