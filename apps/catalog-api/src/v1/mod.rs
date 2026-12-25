//! SQLite-backed implementation retained as the current stable API build.

pub(crate) mod api_docs;
pub mod app;
pub mod categories;
pub(crate) mod common;
pub mod config;
pub mod customers;
pub mod db;
pub(crate) mod db_error;
pub mod inventory;
pub mod named_entities;
pub mod orders;
pub mod products;
pub mod routes;
pub mod seeder;
pub mod warehouses;

pub mod product_reads;

pub mod order_edit;

pub mod read_models;

pub mod reset;
