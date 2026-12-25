//! Demonstrates returning Result from parsing instead of panicking on bad input.

fn parse_quantity(input: &str) -> Result<u32, std::num::ParseIntError> {
    input.trim().parse()
}

fn main() {
    for input in ["42", "not-a-number"] {
        match parse_quantity(input) {
            Ok(quantity) => println!("Parsed quantity: {quantity}"),
            Err(error) => println!("Could not parse {input:?}: {error}"),
        }
    }
}
