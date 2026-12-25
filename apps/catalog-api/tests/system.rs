//! Integration tests for application configuration, HTTP contracts, and runtime.

mod common;

#[path = "system/config.rs"]
mod config;
#[path = "system/cors.rs"]
mod cors;
#[path = "system/error_contract.rs"]
mod error_contract;
#[path = "system/errors.rs"]
mod errors;
#[path = "system/health.rs"]
mod health;
#[path = "system/openapi.rs"]
mod openapi;
#[path = "system/server_lifecycle.rs"]
mod server_lifecycle;
