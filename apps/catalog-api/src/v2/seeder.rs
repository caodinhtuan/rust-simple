//! Seed relational PostgreSQL demo data without deleting or overwriting rows.

use sqlx::{PgPool, Postgres, Transaction};

pub const DEMO_RECORDS_PER_OBJECT: usize = 100;
const SEED_MOVEMENT_KEY: &str = "catalog-demo-opening-stock-v1";
const OPENING_STOCK: i64 = 25;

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

pub async fn seed_demo_data(pool: &PgPool) -> Result<SeedSummary, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    // Serialize seed runs so concurrent invocations cannot create duplicate
    // sample orders while checking the stable seed keys.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('catalog-demo-seeder', 0))")
        .fetch_one(&mut *transaction)
        .await?;
    let mut category_ids = Vec::with_capacity(DEMO_RECORDS_PER_OBJECT);
    let mut brand_ids = Vec::with_capacity(DEMO_RECORDS_PER_OBJECT);
    let mut tag_ids = Vec::with_capacity(DEMO_RECORDS_PER_OBJECT);

    for index in 1..=DEMO_RECORDS_PER_OBJECT {
        let category_name = if index == 1 {
            "Rust Demo".to_owned()
        } else {
            format!("Rust Demo Category {index:03}")
        };
        category_ids.push(
            named_id(&mut transaction, "categories", &category_name).await?,
        );
        let brand_name = if index == 1 {
            "Rust Demo Brand".to_owned()
        } else {
            format!("Rust Demo Brand {index:03}")
        };
        brand_ids
            .push(named_id(&mut transaction, "brands", &brand_name).await?);
        let tag_name = if index == 1 {
            "learning".to_owned()
        } else {
            format!("demo-tag-{index:03}")
        };
        tag_ids.push(named_id(&mut transaction, "tags", &tag_name).await?);
    }

    let mut products = Vec::with_capacity(DEMO_RECORDS_PER_OBJECT);
    for index in 1..=DEMO_RECORDS_PER_OBJECT {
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
            VALUES ($1, $2, $3, $4, $5, $6) \
            ON CONFLICT (sku) \
            DO NOTHING"
            )
            .bind(category_id)
            .bind(brand_id)
            .bind(&sku)
            .bind(&name)
            .bind(price)
            .bind(status)
            .execute(&mut *transaction)
            .await?;
        let product_id: i64 =
            sqlx::query_scalar("SELECT id FROM products WHERE sku = $1")
                .bind(&sku)
                .fetch_one(&mut *transaction)
                .await?;
        products.push((product_id, sku, name, price, status == "active"));
        for offset in 0..3 {
            let tag_id =
                tag_ids[(index - 1 + offset) % DEMO_RECORDS_PER_OBJECT];
            sqlx::query(
                "INSERT INTO product_tags(product_id, tag_id) \
                    VALUES ($1, $2) \
                    ON CONFLICT (product_id, tag_id) \
                    DO NOTHING",
            )
            .bind(product_id)
            .bind(tag_id)
            .execute(&mut *transaction)
            .await?;
        }
    }

    let mut customers = Vec::with_capacity(DEMO_RECORDS_PER_OBJECT);
    for index in 1..=DEMO_RECORDS_PER_OBJECT {
        let email = if index == 1 {
            "rust-demo@example.test".to_owned()
        } else {
            format!("demo.customer.{index:03}@example.test")
        };
        let name = if index == 1 {
            "Rust Demo Customer".to_owned()
        } else {
            format!("Rust Demo Customer {index:03}")
        };
        let status = if index % 4 == 0 { "inactive" } else { "active" };
        sqlx::query(
            "INSERT INTO customers(email, full_name, status) \
                 VALUES ($1, $2, $3) \
                 ON CONFLICT \
                 DO NOTHING",
        )
        .bind(&email)
        .bind(&name)
        .bind(status)
        .execute(&mut *transaction)
        .await?;
        let customer_id: i64 = sqlx::query_scalar(
            "SELECT id FROM customers WHERE lower(email) = lower($1)",
        )
        .bind(&email)
        .fetch_one(&mut *transaction)
        .await?;
        let address = if index == 1 {
            "1 Rust Street".to_owned()
        } else {
            format!("{index} Demo Street")
        };
        let phone = format!("+8400000{index:04}");
        sqlx::query(
            "INSERT INTO customer_addresses(customer_id, recipient_name, phone, address_line, city) \
            SELECT $1, $2, $3, $4, $5 \
            WHERE NOT EXISTS ( \
                        SELECT 1 \
                        FROM customer_addresses \
                        WHERE customer_id = $1 AND address_line = $4 \
                    )"
        )
        .bind(customer_id)
        .bind(&name)
        .bind(&phone)
        .bind(&address)
        .bind("Ho Chi Minh City")
        .execute(&mut *transaction)
        .await?;
        let address_id: i64 = sqlx::query_scalar(
            "SELECT id \
                    FROM customer_addresses \
                    WHERE customer_id = $1 AND address_line = $2 \
                    ORDER BY id \
                    LIMIT 1",
        )
        .bind(customer_id)
        .bind(&address)
        .fetch_one(&mut *transaction)
        .await?;
        customers.push((
            customer_id,
            name,
            phone,
            address,
            address_id,
            status == "active",
        ));
    }

    let mut warehouses = Vec::with_capacity(DEMO_RECORDS_PER_OBJECT);
    for index in 1..=DEMO_RECORDS_PER_OBJECT {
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
             VALUES ($1, $2, $3) \
             ON CONFLICT (code) \
             DO NOTHING",
        )
        .bind(&code)
        .bind(&name)
        .bind(status)
        .execute(&mut *transaction)
        .await?;
        let id: i64 =
            sqlx::query_scalar("SELECT id FROM warehouses WHERE code = $1")
                .bind(&code)
                .fetch_one(&mut *transaction)
                .await?;
        warehouses.push((id, status == "active"));
    }

    for index in 0..DEMO_RECORDS_PER_OBJECT {
        let (product_id, _, _, _, _) = &products[index];
        let (warehouse_id, _) = warehouses[index];
        let key = if index == 0 {
            SEED_MOVEMENT_KEY.to_owned()
        } else {
            format!("{SEED_MOVEMENT_KEY}-{:03}", index + 1)
        };
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 \
                                    FROM inventory_movements \
                                    WHERE warehouse_id = $1 AND idempotency_key = $2 \
                                )"
            )
            .bind(warehouse_id)
            .bind(&key)
            .fetch_one(&mut *transaction)
            .await?;
        if !exists {
            sqlx::query(
                "INSERT INTO inventory_balances(warehouse_id, product_id, quantity) \
                VALUES ($1, $2, $3) \
                ON CONFLICT (warehouse_id, product_id) \
                DO UPDATE \
                        SET quantity = inventory_balances.quantity + EXCLUDED.quantity, \
                            updated_at = to_char(CURRENT_TIMESTAMP AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"')"
            )
            .bind(warehouse_id)
            .bind(product_id)
            .bind(OPENING_STOCK)
            .execute(&mut *transaction)
            .await?;
            sqlx::query(
                "INSERT INTO inventory_movements(warehouse_id, product_id, kind, delta, idempotency_key) \
                    VALUES ($1, $2, 'adjustment', $3, $4)"
            )
            .bind(warehouse_id)
            .bind(product_id)
            .bind(OPENING_STOCK)
            .bind(key)
            .execute(&mut *transaction)
            .await?;
        }
    }

    let active_order_indices = (0..DEMO_RECORDS_PER_OBJECT)
        .filter(|index| warehouses[*index].1 && products[*index].4)
        .collect::<Vec<_>>();
    let active_customer_indices = (0..DEMO_RECORDS_PER_OBJECT)
        .filter(|index| customers[*index].5)
        .collect::<Vec<_>>();
    let mut first_order_id = None;
    for index in 0..DEMO_RECORDS_PER_OBJECT {
        let source_index =
            active_order_indices[index % active_order_indices.len()];
        let customer_index =
            active_customer_indices[index % active_customer_indices.len()];
        let (customer_id, customer_name, phone, address, _, _) =
            &customers[customer_index];
        let (warehouse_id, _) = warehouses[source_index];
        let (product_id, sku, product_name, price, _) = &products[source_index];
        let quantity = (index % 5 + 1) as i64;
        let city = "Ho Chi Minh City";
        let order_id = seed_order(
            &mut transaction,
            SeedOrder {
                seed_index: index,
                customer_id: *customer_id,
                warehouse_id,
                total: *price * quantity,
                recipient_name: customer_name,
                phone,
                address_line: address,
                city,
                product_id: *product_id,
                sku,
                name: product_name,
                unit_price: *price,
                quantity,
            },
        )
        .await?;
        if index == 0 {
            first_order_id = Some(order_id);
        }
    }

    let (customer_id, _, _, _, address_id, _) = &customers[0];
    let (warehouse_id, _) = warehouses[0];
    let (product_id, _, _, _, _) = &products[0];
    let order_id = first_order_id.ok_or(sqlx::Error::RowNotFound)?;
    let opening_stock: i64 = sqlx::query_scalar(
        "SELECT quantity \
            FROM inventory_balances \
            WHERE warehouse_id = $1 AND product_id = $2",
    )
    .bind(warehouse_id)
    .bind(product_id)
    .fetch_one(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(SeedSummary {
        category_id: category_ids[0],
        product_id: *product_id,
        customer_id: *customer_id,
        address_id: *address_id,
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
    transaction: &mut Transaction<'_, Postgres>,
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
    let seed_key = format!("catalog-demo-order-{:03}", seed_index + 1);
    if let Some(order_id) = sqlx::query_scalar::<_, i64>(
        "SELECT order_id FROM demo_seed_orders WHERE seed_key = $1",
    )
    .bind(&seed_key)
    .fetch_optional(&mut **transaction)
    .await?
    {
        return Ok(order_id);
    }

    // Adopt a matching order from older seeder versions only if its complete
    // contents already equal the expected sample. This does not alter user data.
    let existing_order_id: Option<i64> = sqlx::query_scalar(
        "SELECT o.id \
            FROM orders o \
            WHERE o.customer_id = $1 AND o.warehouse_id = $2 AND o.status = 'draft' \
            AND o.total_vnd = $3 AND o.recipient_name = $4 AND o.phone = $5 \
            AND o.address_line = $6 AND o.city = $7 \
            AND EXISTS ( \
                        SELECT 1 \
                        FROM order_items i \
                        WHERE i.order_id = o.id AND i.product_id = $8 AND i.sku_snapshot = $9 \
                            AND i.name_snapshot = $10 AND i.unit_price_vnd = $11 AND i.quantity = $12 \
                ) \
            AND NOT EXISTS ( \
                        SELECT 1 \
                        FROM order_items other \
                        WHERE other.order_id = o.id AND other.product_id != $8 \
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
    .fetch_optional(&mut **transaction)
    .await?;

    let order_id = match existing_order_id {
        Some(order_id) => order_id,
        None => {
            let order_id: i64 = sqlx::query_scalar(
                "INSERT INTO orders(customer_id, warehouse_id, status, total_vnd, recipient_name, phone, address_line, city, customer_name_snapshot) \
                    VALUES ($1, $2, 'draft', $3, $4, $5, $6, $7, (SELECT full_name FROM customers WHERE id = $1)) \
                    RETURNING id",
            )
            .bind(customer_id)
            .bind(warehouse_id)
            .bind(total)
            .bind(recipient_name)
            .bind(phone)
            .bind(address_line)
            .bind(city)
            .fetch_one(&mut **transaction)
            .await?;
            sqlx::query(
                "INSERT INTO order_items(order_id, product_id, sku_snapshot, name_snapshot, unit_price_vnd, quantity) \
                    VALUES ($1, $2, $3, $4, $5, $6)"
            )
            .bind(order_id)
            .bind(product_id)
            .bind(sku)
            .bind(name)
            .bind(unit_price)
            .bind(quantity)
            .execute(&mut **transaction)
            .await?;
            order_id
        }
    };

    sqlx::query(
        "INSERT INTO demo_seed_orders(seed_key, order_id) VALUES ($1, $2)",
    )
    .bind(seed_key)
    .bind(order_id)
    .execute(&mut **transaction)
    .await?;
    Ok(order_id)
}

async fn named_id(
    transaction: &mut Transaction<'_, Postgres>,
    table: &'static str,
    name: &str,
) -> Result<i64, sqlx::Error> {
    let (insert, select) = match table {
        "categories" => (
            "INSERT INTO categories(name) VALUES ($1) ON CONFLICT (name) DO NOTHING",
            "SELECT id FROM categories WHERE name = $1",
        ),
        "brands" => (
            "INSERT INTO brands(name) VALUES ($1) ON CONFLICT DO NOTHING",
            "SELECT id FROM brands WHERE name = $1",
        ),
        "tags" => (
            "INSERT INTO tags(name) VALUES ($1) ON CONFLICT DO NOTHING",
            "SELECT id FROM tags WHERE name = $1",
        ),
        _ => unreachable!("only fixed demo tables are supported"),
    };
    sqlx::query(insert)
        .bind(name)
        .execute(&mut **transaction)
        .await?;
    sqlx::query_scalar(select)
        .bind(name)
        .fetch_one(&mut **transaction)
        .await
}
