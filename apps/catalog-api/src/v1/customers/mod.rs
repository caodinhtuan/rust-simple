//! Customer and customer-owned address features.

pub mod handlers;
pub mod model;

pub use handlers::{
    address_create, address_delete, address_detail, address_list,
    address_update, create, delete, detail, list, update,
};
pub use model::{
    Address, AddressInput, AddressPage, Customer, CustomerInput, CustomerPage,
    CustomerQuery,
};
