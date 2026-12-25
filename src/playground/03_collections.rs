//! Demonstrates a growable vector and a hash map with borrowed lookups.

use std::collections::HashMap;

fn main() {
    let products = vec!["Keyboard", "Mouse", "Monitor"];
    println!("Products: {products:?}");

    let mut stock_by_name = HashMap::new();
    stock_by_name.insert("Keyboard", 12);
    stock_by_name.insert("Mouse", 25);

    match stock_by_name.get("Keyboard") {
        Some(stock) => println!("Keyboard stock: {stock}"),
        None => println!("Keyboard is not in the stock map"),
    }
}
