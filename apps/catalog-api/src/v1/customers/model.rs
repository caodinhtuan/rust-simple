//! Customer and Address request/response types with boundary validation.

use crate::pagination::PaginationMeta;
use serde::{Deserialize, Serialize};

pub use crate::shared::domain::customers::{AddressInput, CustomerInput};

#[derive(Debug, Serialize, sqlx::FromRow, utoipa::ToSchema)]
pub struct Customer {
    pub id: i64,
    pub email: String,
    pub full_name: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct CustomerQuery {
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub status: Option<String>,
    pub q: Option<String>,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct CustomerPage {
    pub data: Vec<Customer>,
    pub pagination: PaginationMeta,
}

#[derive(Debug, Serialize, sqlx::FromRow, utoipa::ToSchema)]
pub struct Address {
    pub id: i64,
    pub customer_id: i64,
    pub recipient_name: String,
    pub phone: String,
    pub address_line: String,
    pub city: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct AddressPage {
    pub data: Vec<Address>,
    pub pagination: PaginationMeta,
}
