use crate::{
    pagination::PaginationMeta,
    shared::domain::customers::{AddressInput, CustomerInput},
};
use serde::{Deserialize, Serialize};

pub use crate::shared::domain::customers::{
    AddressInput as AddressInputDto, CustomerInput as CustomerInputDto,
};

#[derive(Debug, Serialize, sqlx::FromRow, utoipa::ToSchema)]
pub struct CustomerRow {
    pub id: i64,
    pub email: String,
    pub full_name: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize, utoipa::ToSchema, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CustomerQuery {
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub status: Option<String>,
    pub q: Option<String>,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct CustomerPage {
    pub data: Vec<CustomerRow>,
    pub pagination: PaginationMeta,
}

#[derive(Debug, Serialize, sqlx::FromRow, utoipa::ToSchema)]
pub struct AddressRow {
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
    pub data: Vec<AddressRow>,
    pub pagination: PaginationMeta,
}

pub type ValidCustomerInput = CustomerInput;
pub type ValidAddressInput = AddressInput;
