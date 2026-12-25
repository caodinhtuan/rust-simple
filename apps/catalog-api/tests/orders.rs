//! Integration tests for order creation and state transitions.

mod common;

#[path = "orders/crud.rs"]
mod crud;
#[path = "orders/flow.rs"]
mod flow;
