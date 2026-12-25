// Instantiated once per backend to keep typed SQL pools and transactions.
macro_rules! implementation {
    ($sqlite:meta, $postgres:meta) => {
        // Product reads and filters shared by the SQLite and PostgreSQL adapters.
        #[cfg($sqlite)]
        use crate::v1::products::repository;
        #[cfg($postgres)]
        use crate::v2::products::repository;
        use crate::{
            AppError,
            pagination::{Pagination, escape_like_pattern},
            shared::models::products::{
                ProductListQuery, ProductPage, ProductResponse, ProductTag,
            },
        };
        use sqlx::QueryBuilder;
        use std::collections::HashMap;
        #[cfg($sqlite)]
        type Database = sqlx::Sqlite;
        #[cfg($postgres)]
        type Database = sqlx::Postgres;
        type Pool = sqlx::Pool<Database>;

        pub(crate) async fn list(
            pool: &Pool,
            query: ProductListQuery,
        ) -> Result<ProductPage, AppError> {
            let pagination = Pagination::from_values(query.page, query.per_page)?;
            if query
                .category_id
                .is_some_and(|category_id| category_id <= 0)
            {
                return Err(AppError::InvalidQuery);
            }
            let search = query.q.map(|value| value.trim().to_owned());
            let search = search.filter(|value| !value.is_empty());
            let (rows, total) = repository::list(
                pool,
                &pagination,
                search.as_deref(),
                query.category_id,
                query.status,
            )
            .await
            .map_err(|error| crate::internal_error("list products", error))?;
            let mut data = rows
                .into_iter()
                .map(ProductResponse::from)
                .collect::<Vec<_>>();
            attach_tags(pool, &mut data).await?;
            Ok(ProductPage {
                data,
                pagination: pagination.metadata(total),
            })
        }

        pub(crate) async fn attach_tags(
            pool: &Pool,
            products: &mut [ProductResponse],
        ) -> Result<(), AppError> {
            let ids = products
                .iter()
                .map(|product| product.id)
                .collect::<Vec<_>>();
            let rows = repository::tags_for_products(pool, &ids)
                .await
                .map_err(|error| crate::internal_error("load product tags", error))?;
            let mut grouped = HashMap::<i64, Vec<ProductTag>>::new();
            for row in rows {
                grouped.entry(row.product_id).or_default().push(ProductTag {
                    id: row.id,
                    name: row.name,
                });
            }
            for product in products {
                product.tags = grouped.remove(&product.id).unwrap_or_default();
            }
            Ok(())
        }

        pub(crate) fn add_filters(
            query: &mut QueryBuilder<Database>,
            search: Option<&str>,
            category_id: Option<i64>,
            status: Option<crate::shared::domain::products::ProductStatus>,
        ) {
            if let Some(search) = search {
                let pattern = escape_like_pattern(search);
                query
                    .push(" AND (name LIKE ")
                    .push_bind(pattern.clone())
                    .push(" ESCAPE '!' OR sku LIKE ")
                    .push_bind(pattern)
                    .push(" ESCAPE '!')");
            }
            if let Some(category_id) = category_id {
                query.push(" AND category_id = ").push_bind(category_id);
            }
            if let Some(status) = status {
                query
                    .push(" AND status = ")
                    .push_bind(status.as_str().to_owned());
            }
        }
    };
}
