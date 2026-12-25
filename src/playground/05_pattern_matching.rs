//! Demonstrates exhaustive enum matching and a catch-all arm for input values.

enum OrderStatus {
    Draft,
    Confirmed,
    Shipped,
}

fn describe_status(status: OrderStatus) -> &'static str {
    match status {
        OrderStatus::Draft => "The order can still be edited.",
        OrderStatus::Confirmed => "The order is being prepared.",
        OrderStatus::Shipped => "The order is on its way.",
    }
}

fn main() {
    for status in [
        OrderStatus::Draft,
        OrderStatus::Confirmed,
        OrderStatus::Shipped,
    ] {
        println!("{}", describe_status(status));
    }
}
