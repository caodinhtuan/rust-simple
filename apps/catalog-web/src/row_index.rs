//! One lightweight ID-to-position index per response; rows are cloned only on read.
use std::collections::HashMap;

pub fn build<T>(
    rows: &[T],
    key: impl Fn(&T) -> Option<i64>,
) -> HashMap<i64, usize> {
    let mut index = HashMap::with_capacity(rows.len());
    for (position, row) in rows.iter().enumerate() {
        if let Some(id) = key(row) {
            index.insert(id, position);
        }
    }
    index
}
