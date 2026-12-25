//! Demonstrates moving ownership and borrowing a value without moving it.

fn main() {
    let first_owner = String::from("Rust ownership");
    let second_owner = first_owner;

    println!("The value moved to the second owner: {second_owner}");

    let borrowed_text = &second_owner;
    println!("A borrow can read the value: {borrowed_text}");
    println!("The owner can still use it: {second_owner}");
}
