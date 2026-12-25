//! Demonstrates a struct, its constructor, and methods that borrow its data.

struct Product {
    name: String,
    price_vnd: u32,
}

impl Product {
    fn new(name: impl Into<String>, price_vnd: u32) -> Self {
        Self {
            name: name.into(),
            price_vnd,
        }
    }

    fn discounted_price(&self, percent: u32) -> u32 {
        self.price_vnd * (100 - percent.min(100)) / 100
    }
}

fn main() {
    let product = Product::new("Rust notebook", 120_000);

    println!("Product: {}", product.name);
    println!("Original price: {} VND", product.price_vnd);
    println!(
        "Price after 10% discount: {} VND",
        product.discounted_price(10)
    );
}
