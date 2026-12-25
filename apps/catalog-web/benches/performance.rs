//! Benchmarks for pure form transformations used by the web UI.
//! Browser rendering and interaction latency require a browser benchmark tool.

#[path = "../src/forms.rs"]
#[allow(dead_code, unused_imports)]
mod forms;

#[path = "../src/row_index.rs"]
mod row_index;

use std::{
    collections::HashMap,
    hint::black_box,
    time::{Duration, Instant},
};

const SAMPLE_COUNT: usize = 7;

fn main() {
    // Include index construction and clones, rather than timing only a prebuilt map.
    // This measures host CPU lookup work, not browser rendering or HTTP latency.
    for count in [20, 100, 150] {
        let rows: Vec<_> = (1..=count)
            .map(|id| {
                serde_json::json!({
                    "id":id,"name":format!("Product {id}"),"status":"active","price_vnd":125000
                })
            })
            .collect();
        measure(&format!("rows_{count}_scan_per_row"), 1_000, || {
            for id in 1..=count {
                black_box(
                    rows.iter()
                        .find(|row| row["id"].as_i64() == Some(black_box(id)))
                        .cloned(),
                );
            }
        });
        measure(&format!("rows_{count}_build_index_and_read"), 1_000, || {
            let indexed =
                row_index::build(black_box(&rows), |row| row["id"].as_i64());
            for id in 1..=count {
                black_box(
                    indexed
                        .get(&black_box(id))
                        .and_then(|position| rows.get(*position))
                        .cloned(),
                );
            }
        });
    }

    let entities = [
        "categories",
        "products",
        "brands",
        "tags",
        "customers",
        "addresses",
        "warehouses",
    ];
    let form_data = entities
        .iter()
        .map(|entity| {
            let config = forms::config(entity);
            let values = values_for(&config.fields);
            (entity, config, values)
        })
        .collect::<Vec<_>>();

    for (entity, config, values) in &form_data {
        measure(&format!("{entity}_form_body"), 20_000, || {
            black_box(
                forms::make_body(black_box(&config.fields), black_box(values))
                    .unwrap(),
            );
        });
        measure(&format!("{entity}_form_defaults"), 20_000, || {
            black_box(forms::default_values(black_box(&config.fields)));
        });
    }
    measure("entity_form_config_lookup", 50_000, || {
        for entity in black_box(&entities) {
            black_box(forms::config(entity));
        }
    });
    measure("product_list_url", 50_000, || {
        black_box(forms::product_list_path(
            black_box(2),
            black_box(20),
            black_box("rust book"),
            black_box("42"),
            black_box("active"),
        ));
    });
    measure("unicode_query_encoding", 50_000, || {
        black_box(forms::encode_query_value(black_box(
            "áo Rust & phụ kiện / mới",
        )));
    });
    measure("address_detail_path", 50_000, || {
        let address = forms::config("addresses");
        black_box(forms::entity_path(
            black_box(&address),
            black_box("123"),
            black_box("456"),
        ));
    });
    measure("integer_input_normalization", 50_000, || {
        black_box(forms::normalize_integer_input(black_box(
            "  -1,234,567 VND ",
        )));
    });
    measure("integer_display_formatting", 50_000, || {
        black_box(forms::format_integer(black_box("-1234567")));
    });
    measure("integer_parsing", 50_000, || {
        black_box(forms::parse_integer(black_box("1,234,567")).unwrap());
    });
    measure("positive_id_validation", 100_000, || {
        black_box(forms::positive_id(black_box("123456")));
    });
    measure("invalid_id_validation", 100_000, || {
        black_box(forms::positive_id(black_box("not-an-id")));
    });
}

/// Make valid representative browser values for every configured form field.
fn values_for(fields: &[forms::FieldSpec]) -> HashMap<String, String> {
    fields
        .iter()
        .map(|field| {
            let value = match field.kind {
                forms::FieldKind::Integer => "1234567",
                forms::FieldKind::Select(options) => {
                    options.first().copied().unwrap_or("active")
                }
                forms::FieldKind::ReferenceSelect(_, optional) => {
                    if optional {
                        ""
                    } else {
                        "42"
                    }
                }
                forms::FieldKind::Text | forms::FieldKind::OptionalText => {
                    "Benchmark value"
                }
            };
            (field.name.to_owned(), value.to_owned())
        })
        .collect()
}

/// Report the median per-operation time across seven warmed samples.
fn measure(name: &str, iterations: u32, mut operation: impl FnMut()) {
    for _ in 0..5 {
        operation();
    }

    let mut samples = Vec::with_capacity(SAMPLE_COUNT);
    for _ in 0..SAMPLE_COUNT {
        let start = Instant::now();
        for _ in 0..iterations {
            operation();
        }
        samples.push(start.elapsed() / iterations);
    }
    samples.sort_unstable();
    let median: Duration = samples[SAMPLE_COUNT / 2];
    println!("{name}: {:.2} ns/operation", median.as_nanos());
}
