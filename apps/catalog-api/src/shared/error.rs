//! Phân loại lỗi và chuyển chúng thành HTTP response thống nhất.

use std::collections::BTreeMap;
use std::error::Error;

use axum::{
    Json,
    extract::rejection::{JsonRejection, PathRejection, QueryRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
};

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct ApiErrorResponse {
    pub error: ApiErrorDetail,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct ApiErrorDetail {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fields: Option<BTreeMap<String, String>>,
}

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Invalid JSON")]
    InvalidJson,
    #[error("Invalid input")]
    Validation { fields: BTreeMap<String, String> },
    #[error("Invalid path")]
    InvalidPath,
    #[error("Invalid query")]
    InvalidQuery,
    #[error("Route not found")]
    RouteNotFound,
    #[error("Record not found")]
    NotFound,
    #[error("Method not allowed")]
    MethodNotAllowed,
    #[error("Unsupported media type")]
    UnsupportedMediaType,
    #[error("Payload too large")]
    PayloadTooLarge,
    #[error("Conflict")]
    Conflict,
    #[error("Resource is inactive")]
    ResourceInactive,
    #[error("Insufficient stock")]
    InsufficientStock,
    #[error("Insufficient stock")]
    InsufficientStockDetails { fields: BTreeMap<String, String> },
    #[error("Idempotency key conflicts with a different request")]
    IdempotencyConflict,
    #[error("Invalid order state")]
    InvalidOrderState,
    #[error("Inventory capacity exceeded")]
    InventoryCapacityExceeded,
    #[error("Database is busy")]
    DatabaseBusy,
    #[error("Internal server error")]
    Internal(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// Log an internal failure and convert it to the non-sensitive API error type.
pub fn internal_error(
    context: &'static str,
    error: impl Error + Send + Sync + 'static,
) -> AppError {
    tracing::error!(context, error = %error, "internal request error");
    AppError::Internal(Box::new(error))
}

impl AppError {
    pub fn validation_field(field: &str, message: &str) -> Self {
        Self::Validation {
            fields: BTreeMap::from([(field.to_owned(), message.to_owned())]),
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        // Message public là cố định, không lấy từ lỗi SQL hoặc đường dẫn nội bộ.
        let (status, code, message, fields, retry_after) = match self {
            Self::InvalidJson => (
                StatusCode::BAD_REQUEST,
                "invalid_json",
                "Invalid JSON",
                None,
                false,
            ),
            Self::Validation { fields } => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "validation_error",
                "Invalid input",
                (!fields.is_empty()).then_some(fields),
                false,
            ),
            Self::InvalidPath => (
                StatusCode::BAD_REQUEST,
                "invalid_path",
                "Invalid path",
                None,
                false,
            ),
            Self::InvalidQuery => (
                StatusCode::BAD_REQUEST,
                "invalid_query",
                "Invalid query",
                None,
                false,
            ),
            Self::RouteNotFound => (
                StatusCode::NOT_FOUND,
                "route_not_found",
                "Route not found",
                None,
                false,
            ),
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                "not_found",
                "Record not found",
                None,
                false,
            ),
            Self::MethodNotAllowed => (
                StatusCode::METHOD_NOT_ALLOWED,
                "method_not_allowed",
                "Method not allowed",
                None,
                false,
            ),
            Self::UnsupportedMediaType => (
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "unsupported_media_type",
                "Unsupported media type",
                None,
                false,
            ),
            Self::PayloadTooLarge => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "payload_too_large",
                "Payload too large",
                None,
                false,
            ),
            Self::Conflict => {
                (StatusCode::CONFLICT, "conflict", "Conflict", None, false)
            }
            Self::ResourceInactive => (
                StatusCode::CONFLICT,
                "resource_inactive",
                "Resource is inactive",
                None,
                false,
            ),
            Self::InsufficientStock => (
                StatusCode::CONFLICT,
                "insufficient_stock",
                "Insufficient stock",
                None,
                false,
            ),
            Self::InsufficientStockDetails { fields } => (
                StatusCode::CONFLICT,
                "insufficient_stock",
                "Insufficient stock",
                Some(fields),
                false,
            ),
            Self::IdempotencyConflict => (
                StatusCode::CONFLICT,
                "idempotency_conflict",
                "Idempotency key conflict",
                None,
                false,
            ),
            Self::InvalidOrderState => (
                StatusCode::CONFLICT,
                "invalid_order_state",
                "Invalid order state",
                None,
                false,
            ),
            Self::InventoryCapacityExceeded => (
                StatusCode::CONFLICT,
                "inventory_capacity_exceeded",
                "Inventory capacity exceeded",
                None,
                false,
            ),
            Self::DatabaseBusy => (
                StatusCode::SERVICE_UNAVAILABLE,
                "database_busy",
                "Database is busy",
                None,
                true,
            ),
            Self::Internal(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "Internal server error",
                None,
                false,
            ),
        };

        let body = ApiErrorResponse {
            error: ApiErrorDetail {
                code: code.to_owned(),
                message: message.to_owned(),
                fields,
            },
        };
        let mut response = (status, Json(body)).into_response();
        if retry_after {
            response.headers_mut().insert(
                axum::http::header::RETRY_AFTER,
                "1".parse().expect("static header"),
            );
        }
        response
    }
}

impl From<JsonRejection> for AppError {
    fn from(rejection: JsonRejection) -> Self {
        match rejection {
            JsonRejection::JsonSyntaxError(_) => Self::InvalidJson,
            JsonRejection::JsonDataError(_) => {
                Self::Validation { fields: BTreeMap::new() }
            }
            JsonRejection::MissingJsonContentType(_) => {
                Self::UnsupportedMediaType
            }
            // Không biến mọi lỗi đọc body thành 413.
            JsonRejection::BytesRejection(error)
                if error.status() == StatusCode::PAYLOAD_TOO_LARGE =>
            {
                Self::PayloadTooLarge
            }
            other => Self::Internal(Box::new(other)),
        }
    }
}

impl From<PathRejection> for AppError {
    fn from(rejection: PathRejection) -> Self {
        // Sai số lượng params/kiểu extractor là lỗi lập trình server, không phải input.
        if rejection.status().is_server_error() {
            Self::Internal(Box::new(rejection))
        } else {
            Self::InvalidPath
        }
    }
}

impl From<QueryRejection> for AppError {
    fn from(_: QueryRejection) -> Self {
        Self::InvalidQuery
    }
}
