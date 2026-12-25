//! PostgreSQL-backed Brand/Tag CRUD and Product–Tag associations.

use crate::{
    AppError,
    shared::{
        domain::named_entities::NamedInput,
        pagination::{Pagination, PaginationMeta},
        validation::positive_id,
    },
    v2::{
        app::AppState,
        db_error::{self, DbOperation},
    },
};
use axum::{
    Json,
    extract::{
        Path, Query, State,
        rejection::{JsonRejection, PathRejection, QueryRejection},
    },
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, QueryBuilder};

#[derive(Debug, Serialize, sqlx::FromRow, utoipa::ToSchema)]
pub struct NamedRow {
    pub id: i64,
    pub name: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize, utoipa::ToSchema, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct NamedQuery {
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub q: Option<String>,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct NamedPage {
    pub data: Vec<NamedRow>,
    pub pagination: PaginationMeta,
}

async fn create(
    pool: &PgPool,
    table: &'static str,
    input: NamedInput,
    max: usize,
) -> Result<NamedRow, AppError> {
    let name = input.validate(max)?;
    let sql = format!(
        "INSERT INTO {table}(name) \
        VALUES ($1) \
        RETURNING id, name, created_at, updated_at"
    );
    sqlx::query_as::<_, NamedRow>(sqlx::AssertSqlSafe(sql))
        .bind(name)
        .fetch_one(pool)
        .await
        .map_err(|error| {
            db_error::map_sqlx_error(
                error,
                DbOperation::Write,
                "create named resource",
            )
        })
}

async fn detail(
    pool: &PgPool,
    table: &'static str,
    id: i64,
) -> Result<NamedRow, AppError> {
    let sql = format!(
        "SELECT id, name, created_at, updated_at FROM {table} WHERE id = $1"
    );
    sqlx::query_as::<_, NamedRow>(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(|error| crate::internal_error("load named resource", error))?
        .ok_or(AppError::NotFound)
}

async fn list(
    pool: &PgPool,
    table: &'static str,
    pagination: Pagination,
    search: Option<&str>,
) -> Result<NamedPage, AppError> {
    let mut count = QueryBuilder::<Postgres>::new(format!(
        "SELECT COUNT(*) FROM {table} WHERE TRUE"
    ));
    add_name_search(&mut count, search);
    let total = count
        .build_query_scalar::<i64>()
        .fetch_one(pool)
        .await
        .map_err(|error| {
            crate::internal_error("count named resources", error)
        })?;
    let mut rows = QueryBuilder::<Postgres>::new(format!(
        "SELECT id, name, created_at, updated_at FROM {table} WHERE TRUE"
    ));
    add_name_search(&mut rows, search);
    let data = rows
        .push(" ORDER BY id ASC LIMIT ")
        .push_bind(i64::from(pagination.per_page))
        .push(" OFFSET ")
        .push_bind(pagination.offset())
        .build_query_as::<NamedRow>()
        .fetch_all(pool)
        .await
        .map_err(|error| {
            crate::internal_error("list named resources", error)
        })?;
    Ok(NamedPage { data, pagination: pagination.metadata(total) })
}

fn add_name_search(query: &mut QueryBuilder<Postgres>, search: Option<&str>) {
    if let Some(search) = search.filter(|value| !value.trim().is_empty()) {
        query
            .push(" AND name ILIKE ")
            .push_bind(crate::shared::pagination::escape_like_pattern(
                search.trim(),
            ))
            .push(" ESCAPE '!' ");
    }
}

async fn update(
    pool: &PgPool,
    table: &'static str,
    id: i64,
    input: NamedInput,
    max: usize,
) -> Result<NamedRow, AppError> {
    positive_id(id)?;
    let name = input.validate(max)?;
    let sql = format!(
        "UPDATE {table} \
        SET name = $1, \
            updated_at = to_char(CURRENT_TIMESTAMP AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"') \
        WHERE id = $2 \
        RETURNING id, name, created_at, updated_at"
    );
    sqlx::query_as::<_, NamedRow>(sqlx::AssertSqlSafe(sql))
        .bind(name)
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(|error| {
            db_error::map_sqlx_error(
                error,
                DbOperation::Write,
                "update named resource",
            )
        })?
        .ok_or(AppError::NotFound)
}

async fn delete(
    pool: &PgPool,
    table: &'static str,
    id: i64,
) -> Result<StatusCode, AppError> {
    positive_id(id)?;
    let sql = format!("DELETE FROM {table} WHERE id = $1");
    let result = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .execute(pool)
        .await
        .map_err(|error| {
            db_error::map_sqlx_error(
                error,
                DbOperation::Delete,
                "delete named resource",
            )
        })?;
    if result.rows_affected() == 1 {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound)
    }
}

macro_rules! named_entity_routes {
    ($module:ident, $table:literal, $limit:literal, $collection:literal, $detail:literal) => {
        pub mod $module {
            use super::*;

            #[utoipa::path(
                post,
                path = $collection,
                request_body = NamedInput,
                responses(
                    (status = 201, body = NamedRow),
                    (status = 409, body = crate::error::ApiErrorResponse),
                    (status = 422, body = crate::error::ApiErrorResponse)
                ),
                tag = "named-entities"
            )]
            pub async fn create(
                State(state): State<AppState>,
                body: Result<Json<NamedInput>, JsonRejection>,
            ) -> Result<(StatusCode, Json<NamedRow>), AppError> {
                let Json(input) = body.map_err(AppError::from)?;
                Ok((
                    StatusCode::CREATED,
                    Json(super::create(&state.pool, $table, input, $limit).await?),
                ))
            }

            #[utoipa::path(
                get,
                path = $collection,
                params(NamedQuery),
                responses((status = 200, body = NamedPage)),
                tag = "named-entities"
            )]
            pub async fn list(
                State(state): State<AppState>,
                query: Result<Query<NamedQuery>, QueryRejection>,
            ) -> Result<Json<NamedPage>, AppError> {
                let Query(query) = query.map_err(AppError::from)?;
                let pagination = Pagination::from_values(query.page, query.per_page)?;
                Ok(Json(super::list(&state.pool, $table, pagination, query.q.as_deref()).await?))
            }

            #[utoipa::path(
                get,
                path = $detail,
                params(("id" = i64, Path)),
                responses(
                    (status = 200, body = NamedRow),
                    (status = 404, body = crate::error::ApiErrorResponse)
                ),
                tag = "named-entities"
            )]
            pub async fn detail(
                State(state): State<AppState>,
                path: Result<Path<i64>, PathRejection>,
            ) -> Result<Json<NamedRow>, AppError> {
                let Path(id) = path.map_err(AppError::from)?;
                positive_id(id)?;
                Ok(Json(super::detail(&state.pool, $table, id).await?))
            }

            #[utoipa::path(
                put,
                path = $detail,
                params( ("id" = i64, Path) ),
                request_body = NamedInput,
                responses(
                    (status = 200, body = NamedRow),
                    (status = 404, body = crate::error::ApiErrorResponse),
                    (status = 409, body = crate::error::ApiErrorResponse),
                    (status = 422, body = crate::error::ApiErrorResponse)
                ),
                tag = "named-entities"
            )]
            pub async fn update(
                State(state): State<AppState>,
                path: Result<Path<i64>, PathRejection>,
                body: Result<Json<NamedInput>, JsonRejection>,
            ) -> Result<Json<NamedRow>, AppError> {
                let Path(id) = path.map_err(AppError::from)?;
                let Json(input) = body.map_err(AppError::from)?;
                Ok(Json(
                    super::update(&state.pool, $table, id, input, $limit).await?,
                ))
            }

            #[utoipa::path(
                delete,
                path = $detail,
                params(("id" = i64, Path)),
                responses(
                    (status = 204),
                    (status = 404, body = crate::error::ApiErrorResponse),
                    (status = 409, body= crate::error::ApiErrorResponse)
                ),
                tag = "named-entities"
            )]
            pub async fn delete(
                State(state): State<AppState>,
                path: Result<Path<i64>, PathRejection>,
            ) -> Result<StatusCode, AppError> {
                let Path(id) = path.map_err(AppError::from)?;
                super::delete(&state.pool, $table, id).await
            }
        }
    };
}

named_entity_routes!(
    brands,
    "brands",
    100,
    "/api/v2/brands",
    "/api/v2/brands/{id}"
);
named_entity_routes!(tags, "tags", 50, "/api/v2/tags", "/api/v2/tags/{id}");

pub mod product_tags {
    use super::*;

    pub use crate::shared::domain::named_entities::{ReplaceTags, TagView};

    #[utoipa::path(
        get,
        path = "/api/v2/products/{id}/tags",
        params(("id" = i64, Path)),
        responses(
            (status = 200, body = [TagView]),
            (status = 404, body = crate::error::ApiErrorResponse)
        ),
        tag = "product-tags"
    )]
    pub async fn list(
        State(state): State<AppState>,
        path: Result<Path<i64>, PathRejection>,
    ) -> Result<Json<Vec<TagView>>, AppError> {
        let Path(product_id) = path.map_err(AppError::from)?;
        positive_id(product_id)?;
        ensure_product(&state.pool, product_id).await?;
        let tags = sqlx::query_as::<_, TagView>(
            "SELECT tags.id, tags.name \
                FROM tags \
                JOIN product_tags ON tags.id=product_tags.tag_id \
                WHERE product_tags.product_id=$1 \
                ORDER BY tags.id ASC",
        )
        .bind(product_id)
        .fetch_all(&state.pool)
        .await
        .map_err(|error| crate::internal_error("list product tags", error))?;
        Ok(Json(tags))
    }

    #[utoipa::path(
            put,
            path = "/api/v2/products/{id}/tags",
            params( ("id" = i64, Path) ),
            request_body = ReplaceTags,
            responses(
            (status = 200, body = [TagView]),
            (status = 404, body = crate::error::ApiErrorResponse),
            (status = 422, body = crate::error::ApiErrorResponse)
            ),
            tag = "product-tags"
    )]
    pub async fn replace(
        State(state): State<AppState>,
        path: Result<Path<i64>, PathRejection>,
        body: Result<Json<ReplaceTags>, JsonRejection>,
    ) -> Result<Json<Vec<TagView>>, AppError> {
        let (product_id, input) =
            crate::shared::tag_writes::parse_replacement(path, body)?;
        let mut tx = state.pool.begin().await.map_err(|error| {
            crate::internal_error("begin product tag replacement", error)
        })?;
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM products WHERE id=$1)",
        )
        .bind(product_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|error| crate::internal_error("check product", error))?;
        if !exists {
            return Err(AppError::NotFound);
        }
        if !input.tag_ids.is_empty() {
            let mut query = QueryBuilder::<Postgres>::new(
                "SELECT COUNT(*) FROM tags WHERE id IN (",
            );
            let mut separated = query.separated(", ");
            for tag_id in &input.tag_ids {
                separated.push_bind(tag_id);
            }
            separated.push_unseparated(")");
            let found = query
                .build_query_scalar::<i64>()
                .fetch_one(&mut *tx)
                .await
                .map_err(|error| {
                    crate::internal_error("check product tags", error)
                })?;
            if found != input.tag_ids.len() as i64 {
                return Err(AppError::validation_field(
                    "tag_ids",
                    "one or more tags do not exist",
                ));
            }
        }
        sqlx::query("DELETE FROM product_tags WHERE product_id=$1")
            .bind(product_id)
            .execute(&mut *tx)
            .await
            .map_err(|error| {
                crate::internal_error("clear product tags", error)
            })?;
        for tag_id in input.tag_ids {
            sqlx::query(
                "INSERT INTO product_tags(product_id, tag_id) VALUES ($1, $2)",
            )
            .bind(product_id)
            .bind(tag_id)
            .execute(&mut *tx)
            .await
            .map_err(|error| {
                db_error::map_sqlx_error(
                    error,
                    DbOperation::Write,
                    "replace product tags",
                )
            })?;
        }
        let tags = sqlx::query_as::<_, TagView>(
            "SELECT tags.id, tags.name \
            FROM tags \
            JOIN product_tags ON tags.id=product_tags.tag_id \
            WHERE product_tags.product_id=$1 \
            ORDER BY tags.id ASC",
        )
        .bind(product_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(|error| {
            crate::internal_error("read replaced product tags", error)
        })?;
        tx.commit().await.map_err(|error| {
            crate::internal_error("commit product tags", error)
        })?;
        Ok(Json(tags))
    }

    async fn ensure_product(pool: &PgPool, id: i64) -> Result<(), AppError> {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM products WHERE id=$1)",
        )
        .bind(id)
        .fetch_one(pool)
        .await
        .map_err(|error| crate::internal_error("check product", error))?;
        if exists { Ok(()) } else { Err(AppError::NotFound) }
    }
}
