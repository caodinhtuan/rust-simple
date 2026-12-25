//! PostgreSQL-backed API implementation selected by the `v2` Cargo feature.

pub mod api_docs;
pub mod app;
pub mod categories;
pub mod config;
pub mod customers;
pub mod db;
pub mod db_error;
pub mod inventory;
pub mod named_entities;
pub mod orders;
pub mod products;
pub mod seeder;
pub mod warehouses;

pub mod product_reads;

pub mod order_edit;

pub mod read_models;

pub mod reset;
