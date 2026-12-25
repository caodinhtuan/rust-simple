// Instantiated once per backend to keep typed SQL pools and transactions.
macro_rules! implementation {
    ($sqlite:meta, $postgres:meta) => {
// Bounded read models for the admin UI, implemented with the same SQL on both backends.
#[cfg($sqlite)]
use crate::v1::{
    app::AppState,
    inventory::model::{Balance, BalancePage, Movement, MovementPage, MovementQuery},
    orders::model::{OrderListItem, OrderListRow, OrderQuery, OrderRow},
};
#[cfg($postgres)]
use crate::v2::{
    app::AppState,
    inventory::model::{Balance, BalancePage, Movement, MovementPage, MovementQuery},
    orders::model::{OrderListItem, OrderListRow, OrderQuery, OrderRow},
};
use crate::{
    AppError, internal_error,
    pagination::{Pagination, escape_like_pattern},
};
use axum::{
    Json,
    extract::{Path, Query, State, rejection::QueryRejection},
};
use serde::{Deserialize, Serialize};
use sqlx::QueryBuilder;
#[cfg($sqlite)]
type Database = sqlx::Sqlite;
#[cfg($postgres)]
type Database = sqlx::Postgres;
type Pool = sqlx::Pool<Database>;

/// Count, aggregate and page share one snapshot, including empty/out-of-range pages.
pub async fn inventory_balances(
    pool: &Pool,
    warehouse_id: i64,
    page: &Pagination,
    product_id: Option<i64>,
) -> Result<BalancePage, AppError> {
    if product_id.is_some_and(|id| id <= 0) {
        return Err(AppError::InvalidQuery);
    }
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| internal_error("begin balances", e))?;
    #[cfg($postgres)]
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error("balances snapshot", e))?;
    let mut totals = QueryBuilder::<Database>::new(
        "SELECT COUNT(*), CAST(COALESCE(SUM(quantity),0) AS BIGINT) \
        FROM inventory_balances \
        WHERE warehouse_id = ",
    );
    totals.push_bind(warehouse_id);
    if let Some(product_id) = product_id {
        totals.push(" AND product_id = ").push_bind(product_id);
    }
    let (total, total_quantity) = totals
        .build_query_as::<(i64, i64)>()
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| internal_error("aggregate balances", e))?;
    let mut rows = QueryBuilder::<Database>::new(
        "SELECT warehouse_id, product_id, quantity, updated_at \
        FROM inventory_balances \
        WHERE warehouse_id = ",
    );
    rows.push_bind(warehouse_id);
    if let Some(product_id) = product_id {
        rows.push(" AND product_id = ").push_bind(product_id);
    }
    let data = rows
        .push(" ORDER BY product_id ASC LIMIT ")
        .push_bind(i64::from(page.per_page))
        .push(" OFFSET ")
        .push_bind(page.offset())
        .build_query_as::<Balance>()
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| internal_error("list balances", e))?;
    tx.commit()
        .await
        .map_err(|e| internal_error("finish balances", e))?;
    Ok(BalancePage {
        data,
        pagination: page.metadata(total),
        total_quantity,
    })
}

pub async fn inventory_movements(
    pool: &Pool,
    warehouse_id: i64,
    query: &MovementQuery,
    page: &Pagination,
) -> Result<MovementPage, AppError> {
    let mut count = QueryBuilder::<Database>::new(
        "SELECT COUNT(*) FROM inventory_movements WHERE warehouse_id = ",
    );
    count.push_bind(warehouse_id);
    if let Some(id) = query.product_id {
        count.push(" AND product_id = ").push_bind(id);
    }
    let total = count
        .build_query_scalar::<i64>()
        .fetch_one(pool)
        .await
        .map_err(|e| internal_error("count movements", e))?;
    let mut rows = QueryBuilder::<Database>::new(
        "SELECT id, warehouse_id, product_id, order_id, kind, delta, idempotency_key, created_at \
        FROM inventory_movements \
        WHERE warehouse_id = ",
    );
    rows.push_bind(warehouse_id);
    if let Some(id) = query.product_id {
        rows.push(" AND product_id = ").push_bind(id);
    }
    let data = rows
        .push(if query.newest_first {
            " ORDER BY id DESC LIMIT "
        } else {
            " ORDER BY id ASC LIMIT "
        })
        .push_bind(i64::from(page.per_page))
        .push(" OFFSET ")
        .push_bind(page.offset())
        .build_query_as::<Movement>()
        .fetch_all(pool)
        .await
        .map_err(|e| internal_error("list movements", e))?;
    Ok(MovementPage {
        data,
        pagination: page.metadata(total),
    })
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LookupQuery {
    /// False uses limit+1/has_more without an exact COUNT. Default: true.
    pub count: Option<bool>,
    pub q: Option<String>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub ids: Option<String>,
    pub customer_id: Option<i64>,
    pub status: Option<String>,
}
#[derive(Debug, Serialize, sqlx::FromRow, utoipa::ToSchema)]
pub struct LookupRow {
    pub id: i64,
    pub label: String,
}
#[derive(Serialize, utoipa::ToSchema)]
pub struct LookupPage {
    pub data: Vec<LookupRow>,
    pub pagination: LookupPagination,
}
#[derive(Serialize, utoipa::ToSchema)]
pub struct LookupPagination {
    pub page: u32,
    pub per_page: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<i64>,
    pub has_more: bool,
}

fn lookup_source(
    resource: &str,
) -> Result<(&'static str, &'static str, &'static str, bool), AppError> {
    Ok(match resource {
        "categories" => ("categories", "name", "name", false),
        "brands" => ("brands", "name", "name", false),
        "tags" => ("tags", "name", "name", false),
        "products" => ("products", "name", "sku", true),
        "customers" => ("customers", "full_name", "email", true),
        "warehouses" => ("warehouses", "name", "code", true),
        "addresses" => (
            "customer_addresses",
            "address_line",
            "recipient_name",
            false,
        ),
        _ => return Err(AppError::RouteNotFound),
    })
}
fn lookup_filter(
    builder: &mut QueryBuilder<Database>,
    table: &str,
    label: &str,
    secondary: &str,
    query: &LookupQuery,
    ids: &[i64],
) {
    if let Some(q) = query.q.as_deref().filter(|q| !q.trim().is_empty()) {
        builder
            .push(" AND (LOWER(")
            .push(label)
            .push(") LIKE LOWER(")
            .push_bind(escape_like_pattern(q.trim()))
            .push(") ESCAPE '!' OR LOWER(")
            .push(secondary)
            .push(") LIKE LOWER(")
            .push_bind(escape_like_pattern(q.trim()))
            .push(") ESCAPE '!')");
    }
    if !ids.is_empty() {
        builder.push(" AND id IN (");
        let mut separated = builder.separated(",");
        for id in ids {
            separated.push_bind(*id);
        }
        separated.push_unseparated(")");
    }
    if let Some(parent) = query.customer_id.filter(|_| table == "customer_addresses") {
        builder.push(" AND customer_id = ").push_bind(parent);
    }
    if let Some(status) = &query.status {
        builder.push(" AND status = ").push_bind(status.clone());
    }
}
#[utoipa::path(
    get,
    path="/api/v1/lookups/{resource}",
    params(("resource"=String, Path), LookupQuery),
    responses((status=200, body=LookupPage)),
    tag="admin-read-models"
)]
pub async fn lookup(
    State(state): State<AppState>,
    Path(resource): Path<String>,
    query: Result<Query<LookupQuery>, QueryRejection>,
) -> Result<Json<LookupPage>, AppError> {
    let Query(query) = query.map_err(AppError::from)?;
    let (table, label, secondary, has_status) = lookup_source(&resource)?;
    let page = Pagination::from_values(query.page, query.per_page)?;
    if query.q.as_ref().is_some_and(|q| q.chars().count() > 200)
        || query.customer_id.is_some_and(|id| id <= 0)
        || (table == "customer_addresses" && query.customer_id.is_none())
        || query
            .status
            .as_deref()
            .is_some_and(|s| !has_status || !matches!(s, "active" | "inactive"))
    {
        return Err(AppError::InvalidQuery);
    }
    let ids = query
        .ids
        .as_deref()
        .map(|s| {
            s.split(',')
                .map(str::parse::<i64>)
                .collect::<Result<Vec<_>, _>>()
        })
        .transpose()
        .map_err(|_| AppError::InvalidQuery)?
        .unwrap_or_default();
    if ids.len() > 150 || ids.iter().any(|id| *id <= 0) {
        return Err(AppError::InvalidQuery);
    }
    // ID hydration is bounded to 150 IDs. Fetch all matching IDs once, then slice
    // the bounded result so even paged hydration preserves the exact-count API.
    let hydrate = !ids.is_empty();
    let total = if !hydrate && query.count.unwrap_or(true) {
        let mut count =
            QueryBuilder::<Database>::new(format!("SELECT COUNT(*) FROM {table} WHERE TRUE"));
        lookup_filter(&mut count, table, label, secondary, &query, &ids);
        Some(
            count
                .build_query_scalar::<i64>()
                .fetch_one(&state.pool)
                .await
                .map_err(|e| internal_error("count lookup", e))?,
        )
    } else {
        None
    };
    // Identifiers come exclusively from the whitelist above; all input values are bound.
    let mut rows = QueryBuilder::<Database>::new(format!(
        "SELECT id, {label} AS label FROM {table} WHERE TRUE"
    ));
    lookup_filter(&mut rows, table, label, secondary, &query, &ids);
    let mut data = rows
        .push(" ORDER BY id ASC LIMIT ")
        .push_bind(if hydrate {
            150
        } else {
            i64::from(page.per_page) + 1
        })
        .push(" OFFSET ")
        .push_bind(if hydrate { 0 } else { page.offset() })
        .build_query_as::<LookupRow>()
        .fetch_all(&state.pool)
        .await
        .map_err(|e| internal_error("lookup rows", e))?;
    let total = if hydrate && query.count.unwrap_or(true) {
        Some(data.len() as i64)
    } else {
        total
    };
    if hydrate {
        data = data.into_iter().skip(page.offset() as usize).collect();
    }
    let has_more = data.len() > page.per_page as usize;
    data.truncate(page.per_page as usize);
    Ok(Json(LookupPage {
        data,
        pagination: LookupPagination {
            page: page.page,
            per_page: page.per_page,
            total,
            has_more,
        },
    }))
}

fn order_filter(b: &mut QueryBuilder<Database>, q: &OrderQuery) {
    if let Some(id) = q.customer_id {
        b.push(" AND o.customer_id = ").push_bind(id);
    }
    if let Some(s) = &q.status {
        b.push(" AND o.status = ").push_bind(s.clone());
    }
    if let Some(text) = q.q.as_deref().filter(|s| !s.trim().is_empty()) {
        let pattern = escape_like_pattern(text.trim());
        b.push(" AND (CAST(o.id AS TEXT) LIKE ")
            .push_bind(pattern.clone())
            .push(" ESCAPE '!' OR LOWER(c.full_name) LIKE LOWER(")
            .push_bind(pattern.clone())
            .push(") ESCAPE '!' OR LOWER(w.name) LIKE LOWER(")
            .push_bind(pattern)
            .push(") ESCAPE '!')");
    }
}
pub async fn orders(
    pool: &Pool,
    q: OrderQuery,
    page: &Pagination,
) -> Result<(Vec<OrderListRow>, i64), AppError> {
    if q.customer_id.is_some_and(|id| id <= 0)
        || q.status
            .as_deref()
            .is_some_and(|s| !matches!(s, "draft" | "confirmed" | "cancelled"))
        || q.q.as_ref().is_some_and(|s| s.chars().count() > 200)
    {
        return Err(AppError::InvalidQuery);
    }
    let from = " FROM orders o \
        JOIN customers c ON c.id=o.customer_id \
        JOIN warehouses w ON w.id=o.warehouse_id \
        WHERE TRUE";
    let count_from = if q.q.as_deref().is_some_and(|s| !s.trim().is_empty()) {
        from
    } else {
        " FROM orders o WHERE TRUE"
    };
    let mut count = QueryBuilder::<Database>::new(format!("SELECT COUNT(*){count_from}"));
    order_filter(&mut count, &q);
    let total = count
        .build_query_scalar::<i64>()
        .fetch_one(pool)
        .await
        .map_err(|e| internal_error("count orders", e))?;
    let mut rows = QueryBuilder::<Database>::new(format!(
        "SELECT o.*, c.full_name AS customer_name, w.name AS warehouse_name{from}"
    ));
    order_filter(&mut rows, &q);
    let order_rows = rows
        .push(" ORDER BY o.created_at DESC, o.id DESC LIMIT ")
        .push_bind(i64::from(page.per_page))
        .push(" OFFSET ")
        .push_bind(page.offset())
        .build_query_as::<OrderRow>()
        .fetch_all(pool)
        .await
        .map_err(|e| internal_error("list orders", e))?;

    let mut item_rows = Vec::new();
    if !order_rows.is_empty() {
        let mut items = QueryBuilder::<Database>::new(
            "SELECT oi.order_id, oi.product_id, oi.sku_snapshot, oi.name_snapshot, oi.quantity, \
                COALESCE(ib.quantity, 0) AS available_quantity FROM order_items oi \
             JOIN orders o ON o.id = oi.order_id \
             LEFT JOIN inventory_balances ib ON ib.warehouse_id = o.warehouse_id AND ib.product_id = oi.product_id \
             WHERE oi.order_id IN (",
        );
        let mut separated = items.separated(", ");
        for order in &order_rows {
            separated.push_bind(order.id);
        }
        separated.push_unseparated(") ORDER BY oi.order_id ASC, oi.product_id ASC");
        item_rows = items
            .build_query_as::<OrderListItem>()
            .fetch_all(pool)
            .await
            .map_err(|e| internal_error("list order item stock", e))?;
    }
    let mut items_by_order = std::collections::HashMap::<i64, Vec<OrderListItem>>::new();
    for item in item_rows {
        items_by_order.entry(item.order_id).or_default().push(item);
    }
    let data = order_rows
        .into_iter()
        .map(|row| OrderListRow {
            stock_status: {
                let items = items_by_order.remove(&row.id).unwrap_or_default();
                if items.is_empty() {
                    "unknown".to_owned()
                } else if items
                    .iter()
                    .any(|item| item.available_quantity < item.quantity)
                {
                    "insufficient".to_owned()
                } else if items
                    .iter()
                    .any(|item| item.available_quantity < item.quantity.saturating_mul(2))
                {
                    "low".to_owned()
                } else {
                    "sufficient".to_owned()
                }
            },
            id: row.id,
            status: row.status,
            total_vnd: row.total_vnd,
            created_at: row.created_at,
            customer_name: row.customer_name,
            warehouse_name: row.warehouse_name,
        })
        .collect();
    Ok((data, total))
}

#[derive(Debug, Serialize, sqlx::FromRow, utoipa::ToSchema)]
pub struct Metric {
    pub label: String,
    pub value: i64,
}
#[derive(Serialize, utoipa::ToSchema)]
pub struct DashboardSummary {
    pub orders: Vec<Metric>,
    pub products: Vec<Metric>,
    pub warehouses: Vec<Metric>,
    pub stock: Vec<Metric>,
}
#[utoipa::path(
    get,
    path="/api/v1/dashboard/summary",
    responses((status=200,body=DashboardSummary)),
    tag="admin-read-models"
)]
pub async fn dashboard(State(state): State<AppState>) -> Result<Json<DashboardSummary>, AppError> {
    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|e| internal_error("begin dashboard", e))?;
    #[cfg($postgres)]
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error("dashboard snapshot", e))?;
    let orders = sqlx::query_as::<_, Metric>(
        "SELECT status AS label, COUNT(*) AS value FROM orders GROUP BY status ORDER BY status",
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|e| internal_error("order metrics", e))?;
    let products = sqlx::query_as::<_, Metric>(
        "SELECT status AS label, COUNT(*) AS value FROM products GROUP BY status ORDER BY status",
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|e| internal_error("product metrics", e))?;
    let warehouses = sqlx::query_as::<_, Metric>(
        "SELECT status AS label, COUNT(*) AS value FROM warehouses GROUP BY status ORDER BY status",
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|e| internal_error("warehouse metrics", e))?;
    // Top 10 warehouses by on-hand quantity across ALL warehouses; IDs break ties.
    // Bound the aggregate to i64; PostgreSQL SUM(bigint) returns numeric by default.
    let stock=sqlx::query_as::<_,Metric>(
        "SELECT w.name AS label, CAST(COALESCE(SUM(b.quantity),0) AS BIGINT) AS value \
        FROM warehouses w \
        LEFT JOIN inventory_balances b ON b.warehouse_id=w.id \
        GROUP BY w.id,w.name \
        ORDER BY value DESC,w.id ASC \
        LIMIT 10"
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|e|internal_error("stock metrics",e))?;
    tx.commit()
        .await
        .map_err(|e| internal_error("finish dashboard", e))?;
    Ok(Json(DashboardSummary {
        orders,
        products,
        warehouses,
        stock,
    }))
}

    };
}
