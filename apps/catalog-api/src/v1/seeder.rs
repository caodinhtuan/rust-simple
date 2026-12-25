//! Idempotent, relational demo data for local API practice; it never deletes user data.

use sqlx::{Sqlite, SqlitePool, Transaction};

/// Number of demo rows generated for each primary entity.
pub const DEMO_RECORDS_PER_OBJECT: usize = 100;

const SEED_MOVEMENT_KEY: &str = "catalog-demo-opening-stock-v1";
const SEED_STOCK: i64 = 25;

#[derive(Debug, PartialEq, Eq)]
pub struct SeedSummary {
    pub category_id: i64,
    pub product_id: i64,
    pub customer_id: i64,
    pub address_id: i64,
    pub warehouse_id: i64,
    pub order_id: i64,
    pub opening_stock: i64,
}

/// Insert 100 related demo rows per main entity without replacing existing data.
///
/// Stable SKU/email/code/address keys make rerunning this seed safe. The first
/// row keeps the original Rust demo values so existing walkthroughs still work.
pub async fn seed_demo_data(
    pool: &SqlitePool,
) -> Result<SeedSummary, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let record_count = DEMO_RECORDS_PER_OBJECT;

    let mut category_ids = Vec::with_capacity(record_count);
    let mut brand_ids = Vec::with_capacity(record_count);
    let mut tag_ids = Vec::with_capacity(record_count);
    let mut product_ids = Vec::with_capacity(record_count);
    let mut product_skus = Vec::with_capacity(record_count);
    let mut product_names = Vec::with_capacity(record_count);
    let mut product_prices = Vec::with_capacity(record_count);
    let mut customer_ids = Vec::with_capacity(record_count);
    let mut customer_names = Vec::with_capacity(record_count);
    let mut address_ids = Vec::with_capacity(record_count);
    let mut address_lines = Vec::with_capacity(record_count);
    let mut address_phones = Vec::with_capacity(record_count);
    let mut warehouses = Vec::with_capacity(record_count);

    for index in 1..=record_count {
        let category_name = if index == 1 {
            "Rust Demo".to_owned()
        } else {
            format!("Rust Demo Category {index:03}")
        };
        category_ids
            .push(seed_named_id(&mut tx, "categories", &category_name).await?);

        let brand_name = if index == 1 {
            "Rust Demo Brand".to_owned()
        } else {
            format!("Rust Demo Brand {index:03}")
        };
        brand_ids.push(seed_named_id(&mut tx, "brands", &brand_name).await?);

        let tag_name = if index == 1 {
            "learning".to_owned()
        } else {
            format!("demo-tag-{index:03}")
        };
        tag_ids.push(seed_named_id(&mut tx, "tags", &tag_name).await?);
    }

    for index in 1..=record_count {
        let sku = format!("RUST-DEMO-{index:03}");
        let name = if index == 1 {
            "Rust Demo Product".to_owned()
        } else {
            format!("Rust Demo Product {index:03}")
        };
        let price =
            if index == 1 { 199_000 } else { 99_000 + index as i64 * 1_000 };
        let category_id = category_ids[index - 1];
        let brand_id = brand_ids[index - 1];
        let status = if index % 5 == 0 { "inactive" } else { "active" };

        sqlx::query(
            "INSERT INTO products(category_id, brand_id, sku, name, price_vnd, status) \
                VALUES (?, ?, ?, ?, ?, ?) \
                ON CONFLICT(sku) \
                DO NOTHING"
        )
            .bind(category_id)
            .bind(brand_id)
            .bind(&sku)
            .bind(&name)
            .bind(price)
            .bind(status)
            .execute(&mut *tx)
            .await?;
        let product_id: i64 =
            sqlx::query_scalar("SELECT id FROM products WHERE sku = ?")
                .bind(&sku)
                .fetch_one(&mut *tx)
                .await?;

        product_ids.push(product_id);
        product_skus.push(sku);
        product_names.push(name);
        product_prices.push(price);

        // Give each product three tags so the join table demonstrates a real
        // many-to-many relation instead of only one-to-one sample data.
        for offset in 0..3 {
            let tag_index = (index - 1 + offset) % record_count;
            sqlx::query("INSERT INTO product_tags(product_id, tag_id) VALUES (?, ?) ON CONFLICT(product_id, tag_id) DO NOTHING")
                .bind(product_id)
                .bind(tag_ids[tag_index])
                .execute(&mut *tx)
                .await?;
        }
    }

    for index in 1..=record_count {
        let email = if index == 1 {
            "rust-demo@example.test".to_owned()
        } else {
            format!("demo.customer.{index:03}@example.test")
        };
        let customer_name = if index == 1 {
            "Rust Demo Customer".to_owned()
        } else {
            format!("Rust Demo Customer {index:03}")
        };
        let status = if index % 4 == 0 { "inactive" } else { "active" };

        sqlx::query(
            "INSERT INTO customers(email, full_name, status) \
                VALUES (?, ?, ?) \
                ON CONFLICT(email) \
                DO NOTHING",
        )
        .bind(&email)
        .bind(&customer_name)
        .bind(status)
        .execute(&mut *tx)
        .await?;
        let customer_id: i64 =
            sqlx::query_scalar("SELECT id FROM customers WHERE email = ?")
                .bind(&email)
                .fetch_one(&mut *tx)
                .await?;

        let address_line = if index == 1 {
            "1 Rust Street".to_owned()
        } else {
            format!("{index} Demo Street")
        };
        let phone = format!("+8400000{index:04}");
        sqlx::query(
            "INSERT INTO customer_addresses(customer_id, recipient_name, phone, address_line, city) \
            SELECT ?, ?, ?, ?, ? \
            WHERE NOT EXISTS ( \
                    SELECT 1 FROM customer_addresses WHERE customer_id = ? AND address_line = ? \
                )"
            )
            .bind(customer_id)
            .bind(&customer_name)
            .bind(&phone)
            .bind(&address_line)
            .bind("Ho Chi Minh City")
            .bind(customer_id)
            .bind(&address_line)
            .execute(&mut *tx)
            .await?;
        let address_id: i64 = sqlx::query_scalar(
            "SELECT id \
            FROM customer_addresses \
            WHERE customer_id = ? AND address_line = ? \
             ORDER BY id \
             LIMIT 1",
        )
        .bind(customer_id)
        .bind(&address_line)
        .fetch_one(&mut *tx)
        .await?;

        customer_ids.push(customer_id);
        customer_names.push(customer_name);
        address_ids.push(address_id);
        address_lines.push(address_line);
        address_phones.push(phone);
    }

    for index in 1..=record_count {
        let code = if index == 1 {
            "RUST-DEMO-WH".to_owned()
        } else {
            format!("RUST-DEMO-WH-{index:03}")
        };
        let name = if index == 1 {
            "Rust Demo Warehouse".to_owned()
        } else {
            format!("Rust Demo Warehouse {index:03}")
        };
        let status = if index % 10 == 0 { "inactive" } else { "active" };

        sqlx::query(
            "INSERT INTO warehouses(code, name, status) \
            VALUES (?, ?, ?) \
            ON CONFLICT(code) \
             DO NOTHING",
        )
        .bind(&code)
        .bind(name)
        .bind(status)
        .execute(&mut *tx)
        .await?;
        let warehouse_id: i64 =
            sqlx::query_scalar("SELECT id FROM warehouses WHERE code = ?")
                .bind(&code)
                .fetch_one(&mut *tx)
                .await?;
        warehouses.push(warehouse_id);
    }

    for index in 1..=record_count {
        let product_id = product_ids[index - 1];
        let warehouse_id = warehouses[index - 1];
        let movement_key = if index == 1 {
            SEED_MOVEMENT_KEY.to_owned()
        } else {
            format!("{SEED_MOVEMENT_KEY}-{index:03}")
        };
        let movement_exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 \
                                FROM inventory_movements \
                                WHERE warehouse_id = ? AND idempotency_key = ?)",
        )
        .bind(warehouse_id)
        .bind(&movement_key)
        .fetch_one(&mut *tx)
        .await?;

        if !movement_exists {
            sqlx::query(
                "INSERT INTO inventory_balances(warehouse_id, product_id, quantity) \
                    VALUES (?, ?, ?) \
                    ON CONFLICT(warehouse_id, product_id) \
                    DO UPDATE SET quantity = inventory_balances.quantity + excluded.quantity, \
                                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')"
            )
                .bind(warehouse_id)
                .bind(product_id)
                .bind(SEED_STOCK)
                .execute(&mut *tx)
                .await?;
            sqlx::query(
                "INSERT INTO inventory_movements(warehouse_id, product_id, kind, delta, idempotency_key) \
                    VALUES (?, ?, 'adjustment', ?, ?)"
            )
                .bind(warehouse_id)
                .bind(product_id)
                .bind(SEED_STOCK)
                .bind(movement_key)
                .execute(&mut *tx)
                .await?;
        }
    }

    let active_order_indices = (1..=record_count)
        .filter(|index| index % 4 != 0 && index % 5 != 0 && index % 10 != 0)
        .map(|index| index - 1)
        .collect::<Vec<_>>();
    let active_customer_indices = (1..=record_count)
        .filter(|index| index % 4 != 0)
        .map(|index| index - 1)
        .collect::<Vec<_>>();

    let mut first_order_id = None;
    for index in 1..=record_count {
        let order_index =
            active_order_indices[(index - 1) % active_order_indices.len()];
        let customer_index = active_customer_indices
            [(index - 1) % active_customer_indices.len()];
        let customer_id = customer_ids[customer_index];
        let warehouse_id = warehouses[order_index];
        let customer_name = &customer_names[customer_index];
        let phone = &address_phones[customer_index];
        let address_line = &address_lines[customer_index];
        let city = "Ho Chi Minh City";
        let product_id = product_ids[order_index];
        let quantity = ((index - 1) % 5 + 1) as i64;
        let total = product_prices[order_index] * quantity;

        let order_id = seed_order(
            &mut tx,
            SeedOrder {
                seed_index: index,
                customer_id,
                warehouse_id,
                total,
                recipient_name: customer_name,
                phone,
                address_line,
                city,
                product_id,
                sku: &product_skus[order_index],
                name: &product_names[order_index],
                unit_price: product_prices[order_index],
                quantity,
            },
        )
        .await?;
        if index == 1 {
            first_order_id = Some(order_id);
        }
    }

    let category_id = category_ids[0];
    let product_id = product_ids[0];
    let customer_id = customer_ids[0];
    let address_id = address_ids[0];
    let warehouse_id = warehouses[0];
    let order_id = first_order_id.ok_or(sqlx::Error::RowNotFound)?;
    let opening_stock: i64 = sqlx::query_scalar(
        "SELECT quantity FROM inventory_balances WHERE warehouse_id = ? AND product_id = ?",
    )
    .bind(warehouse_id)
    .bind(product_id)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(SeedSummary {
        category_id,
        product_id,
        customer_id,
        address_id,
        warehouse_id,
        order_id,
        opening_stock,
    })
}

struct SeedOrder<'a> {
    seed_index: usize,
    customer_id: i64,
    warehouse_id: i64,
    total: i64,
    recipient_name: &'a str,
    phone: &'a str,
    address_line: &'a str,
    city: &'a str,
    product_id: i64,
    sku: &'a str,
    name: &'a str,
    unit_price: i64,
    quantity: i64,
}

async fn seed_order(
    tx: &mut Transaction<'_, Sqlite>,
    order: SeedOrder<'_>,
) -> Result<i64, sqlx::Error> {
    let SeedOrder {
        seed_index,
        customer_id,
        warehouse_id,
        total,
        recipient_name,
        phone,
        address_line,
        city,
        product_id,
        sku,
        name,
        unit_price,
        quantity,
    } = order;
    let seed_key = format!("catalog-demo-order-{seed_index:03}");
    if let Some(order_id) = sqlx::query_scalar::<_, i64>(
        "SELECT order_id FROM demo_seed_orders WHERE seed_key = ?",
    )
    .bind(&seed_key)
    .fetch_optional(&mut **tx)
    .await?
    {
        return Ok(order_id);
    }

    // Adopt a matching order from older seeder versions only if its complete
    // contents already equal the expected sample. This does not alter user data.
    let existing_order_id: Option<i64> = sqlx::query_scalar(
        "SELECT o.id \
        FROM orders o \
        WHERE o.customer_id = ? AND o.warehouse_id = ? AND o.status = 'draft' AND o.total_vnd = ? \
        AND o.recipient_name = ? AND o.phone = ? AND o.address_line = ? AND o.city = ? \
        AND EXISTS ( \
                SELECT 1 \
                FROM order_items i \
                WHERE i.order_id = o.id AND i.product_id = ? AND i.sku_snapshot = ? \
                    AND i.name_snapshot = ? AND i.unit_price_vnd = ? AND i.quantity = ? \
            ) \
        AND NOT EXISTS ( \
                    SELECT 1 \
                    FROM order_items other \
                    WHERE other.order_id = o.id AND other.product_id != ? \
                ) \
        ORDER BY o.id \
        LIMIT 1",
    )
    .bind(customer_id)
    .bind(warehouse_id)
    .bind(total)
    .bind(recipient_name)
    .bind(phone)
    .bind(address_line)
    .bind(city)
    .bind(product_id)
    .bind(sku)
    .bind(name)
    .bind(unit_price)
    .bind(quantity)
    .bind(product_id)
    .fetch_optional(&mut **tx)
    .await?;

    let order_id = match existing_order_id {
        Some(order_id) => order_id,
        None => {
            let order_id: i64 = sqlx::query_scalar(
                "INSERT INTO orders(customer_id, warehouse_id, status, total_vnd, recipient_name, phone, address_line, city, customer_name_snapshot) \
                VALUES (?, ?, 'draft', ?, ?, ?, ?, ?, (SELECT full_name FROM customers WHERE id = ?)) \
                RETURNING id",
            )
            .bind(customer_id)
            .bind(warehouse_id)
            .bind(total)
            .bind(recipient_name)
            .bind(phone)
            .bind(address_line)
            .bind(city)
            .bind(customer_id)
            .fetch_one(&mut **tx)
            .await?;
            sqlx::query(
                "INSERT INTO order_items(order_id, product_id, sku_snapshot, name_snapshot, unit_price_vnd, quantity) \
                VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(order_id)
            .bind(product_id)
            .bind(sku)
            .bind(name)
            .bind(unit_price)
            .bind(quantity)
            .execute(&mut **tx)
            .await?;
            order_id
        }
    };

    sqlx::query(
        "INSERT INTO demo_seed_orders(seed_key, order_id) VALUES (?, ?)",
    )
    .bind(seed_key)
    .bind(order_id)
    .execute(&mut **tx)
    .await?;
    Ok(order_id)
}

async fn seed_named_id(
    tx: &mut Transaction<'_, Sqlite>,
    table: &'static str,
    name: &str,
) -> Result<i64, sqlx::Error> {
    let (insert, select) = match table {
        "categories" => (
            "INSERT INTO categories(name) VALUES (?) ON CONFLICT(name) DO NOTHING",
            "SELECT id FROM categories WHERE name = ?",
        ),
        "brands" => (
            "INSERT INTO brands(name) VALUES (?) ON CONFLICT(name) DO NOTHING",
            "SELECT id FROM brands WHERE name = ?",
        ),
        "tags" => (
            "INSERT INTO tags(name) VALUES (?) ON CONFLICT(name) DO NOTHING",
            "SELECT id FROM tags WHERE name = ?",
        ),
        _ => unreachable!("only fixed demo tables are supported"),
    };
    sqlx::query(insert).bind(name).execute(&mut **tx).await?;
    sqlx::query_scalar(select)
        .bind(name)
        .fetch_one(&mut **tx)
        .await
}
