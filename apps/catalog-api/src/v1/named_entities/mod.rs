//! CRUD chung cho Brand và Tag: hai bảng cùng có name và timestamps.

use crate::{
    AppError, AppState,
    common::positive_id,
    db_error::{self, DbOperation},
    internal_error,
    pagination::{Pagination, PaginationMeta, escape_like_pattern},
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
use sqlx::{QueryBuilder, Sqlite};

pub use crate::shared::domain::named_entities::NamedInput;

#[derive(Debug, sqlx::FromRow, Serialize, utoipa::ToSchema)]
pub struct NamedRow {
    pub id: i64,
    pub name: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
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
    pool: &sqlx::SqlitePool,
    table: &'static str,
    input: NamedInput,
    max: usize,
) -> Result<NamedRow, AppError> {
    let name = input.validate(max)?;
    let sql = format!(
        "INSERT INTO {table}(name) VALUES (?) RETURNING id, name, created_at, updated_at"
    );
    sqlx::query_as::<_, NamedRow>(sqlx::AssertSqlSafe(sql))
        .bind(name)
        .fetch_one(pool)
        .await
        .map_err(|error| {
            db_error::map_sqlx_error(
                error,
                DbOperation::Write,
                "write named resource",
            )
        })
}

async fn get(
    pool: &sqlx::SqlitePool,
    table: &'static str,
    id: i64,
) -> Result<NamedRow, AppError> {
    let sql = format!(
        "SELECT id, name, created_at, updated_at FROM {table} WHERE id = ?"
    );
    sqlx::query_as::<_, NamedRow>(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(|error| internal_error("load named resource", error))?
        .ok_or(AppError::NotFound)
}

async fn list(
    pool: &sqlx::SqlitePool,
    table: &'static str,
    pagination: &Pagination,
    search: Option<&str>,
) -> Result<NamedPage, AppError> {
    let mut count = QueryBuilder::<Sqlite>::new(format!(
        "SELECT COUNT(*) FROM {table} WHERE TRUE"
    ));
    add_name_search(&mut count, search);
    let total = count
        .build_query_scalar::<i64>()
        .fetch_one(pool)
        .await
        .map_err(|error| internal_error("count named resources", error))?;
    let mut rows = QueryBuilder::<Sqlite>::new(format!(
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
        .map_err(|error| internal_error("list named resources", error))?;
    Ok(NamedPage { data, pagination: pagination.metadata(total) })
}

fn add_name_search(query: &mut QueryBuilder<Sqlite>, search: Option<&str>) {
    if let Some(search) = search.filter(|value| !value.trim().is_empty()) {
        query
            .push(" AND name LIKE ")
            .push_bind(escape_like_pattern(search.trim()))
            .push(" ESCAPE '!'");
    }
}

async fn update(
    pool: &sqlx::SqlitePool,
    table: &'static str,
    id: i64,
    input: NamedInput,
    max: usize,
) -> Result<NamedRow, AppError> {
    positive_id(id)?;
    let name = input.validate(max)?;
    let sql = format!(
        "UPDATE {table} SET name = ?, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
        WHERE id = ? \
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
                "write named resource",
            )
        })?
        .ok_or(AppError::NotFound)
}

async fn delete(
    pool: &sqlx::SqlitePool,
    table: &'static str,
    id: i64,
) -> Result<StatusCode, AppError> {
    positive_id(id)?;
    let sql = format!("DELETE FROM {table} WHERE id = ?");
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

macro_rules! entity_handlers {
    ($module:ident, $table:literal, $max:literal, $collection:literal, $detail:literal, $tag_name:literal) => {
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
                operation_id = concat!("create_", stringify!($module)),
                tag = $tag_name
            )]
            pub async fn create(
                State(state): State<AppState>,
                body: Result<Json<NamedInput>, JsonRejection>,
            ) -> Result<(StatusCode, Json<NamedRow>), AppError> {
                let Json(input) = body.map_err(AppError::from)?;
                Ok((
                    StatusCode::CREATED,
                    Json(super::create(&state.pool, $table, input, $max).await?),
                ))
            }
            #[utoipa::path(
                get,
                path = $collection,
                params(
                    ("page" = Option<u32>, Query),
                    ("per_page" = Option<u32>, Query),
                    ("q" = Option<String>, Query)
                ),
                responses(
                    (status = 200, body = NamedPage),
                    (status = 400, body = crate::error::ApiErrorResponse)
                ),
                operation_id = concat!("list_", stringify!($module)),
                tag = $tag_name
            )]
            pub async fn list(
                State(state): State<AppState>,
                query: Result<Query<NamedQuery>, QueryRejection>,
            ) -> Result<Json<NamedPage>, AppError> {
                let Query(query) = query.map_err(AppError::from)?;
                let pagination = Pagination::from_values(query.page, query.per_page)?;
                Ok(Json(super::list(&state.pool, $table, &pagination, query.q.as_deref()).await?))
            }
            #[utoipa::path(
                get,
                path = $detail,
                params( ("id" = i64, Path) ),
                responses(
                    (status = 200, body = NamedRow),
                    (status = 404, body = crate::error::ApiErrorResponse)
                ),
                operation_id = concat!("get_", stringify!($module)),
                tag = $tag_name
            )]
            pub async fn detail(
                State(state): State<AppState>,
                path: Result<Path<i64>, PathRejection>,
            ) -> Result<Json<NamedRow>, AppError> {
                let Path(id) = path.map_err(AppError::from)?;
                positive_id(id)?;
                Ok(Json(super::get(&state.pool, $table, id).await?))
            }
            #[utoipa::path(
                put,
                path = $detail,
                params( ("id" = i64, Path) ),
                request_body = NamedInput,
                responses(
                    (status = 200, body = NamedRow),
                    (status = 409, body = crate::error::ApiErrorResponse),
                    (status = 422, body = crate::error::ApiErrorResponse)
                ),
                operation_id = concat!("update_", stringify!($module)),
                tag = $tag_name
            )]
            pub async fn update(
                State(state): State<AppState>,
                path: Result<Path<i64>, PathRejection>,
                body: Result<Json<NamedInput>, JsonRejection>,
            ) -> Result<Json<NamedRow>, AppError> {
                let Path(id) = path.map_err(AppError::from)?;
                let Json(input) = body.map_err(AppError::from)?;
                Ok(Json(
                    super::update(&state.pool, $table, id, input, $max).await?,
                ))
            }
            #[utoipa::path(
                delete,
                path = $detail,
                params( ("id" = i64, Path) ),
                responses(
                    (status = 204),
                    (status = 404, body = crate::error::ApiErrorResponse),
                    (status = 409, body = crate::error::ApiErrorResponse)
                ),
                operation_id = concat!("delete_", stringify!($module)),
                tag = $tag_name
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

entity_handlers!(
    brands,
    "brands",
    100,
    "/api/v1/brands",
    "/api/v1/brands/{id}",
    "brands"
);
entity_handlers!(
    tags,
    "tags",
    50,
    "/api/v1/tags",
    "/api/v1/tags/{id}",
    "tags"
);

pub mod product_tags {
    use super::*;
    use axum::extract::Path;

    pub use crate::shared::domain::named_entities::{ReplaceTags, TagView};

    #[utoipa::path(
        get,
        path = "/api/v1/products/{id}/tags",
        params( ("id" = i64, Path)),
        responses(
            (status = 200, body = [TagView]),
            (status = 404, body =crate::error::ApiErrorResponse)
        ),
        operation_id = "listProductTags",
        tag = "products"
    )]
    pub async fn list(
        State(state): State<AppState>,
        path: Result<Path<i64>, PathRejection>,
    ) -> Result<Json<Vec<TagView>>, AppError> {
        let Path(product_id) = path.map_err(AppError::from)?;
        positive_id(product_id)?;
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM products WHERE id = ?)",
        )
        .bind(product_id)
        .fetch_one(&state.pool)
        .await
        .map_err(|error| internal_error("check product", error))?;
        if !exists {
            return Err(AppError::NotFound);
        }
        let tags = sqlx::query_as::<_, TagView>(
            "SELECT tags.id, tags.name FROM tags \
            JOIN product_tags ON tags.id = product_tags.tag_id \
            WHERE product_tags.product_id = ? \
            ORDER BY tags.id ASC",
        )
        .bind(product_id)
        .fetch_all(&state.pool)
        .await
        .map_err(|error| internal_error("list product tags", error))?;
        Ok(Json(tags))
    }

    #[utoipa::path(
        put,
        path = "/api/v1/products/{id}/tags",
        params( ("id" = i64, Path) ),
        request_body = ReplaceTags,
        responses(
            (status = 200, body = [TagView]),
            (status = 422,body = crate::error::ApiErrorResponse)
        ),
        operation_id = "replaceProductTags",
        tag = "products"
    )]
    pub async fn replace(
        State(state): State<AppState>,
        path: Result<Path<i64>, PathRejection>,
        body: Result<Json<ReplaceTags>, JsonRejection>,
    ) -> Result<Json<Vec<TagView>>, AppError> {
        let (product_id, input) =
            crate::shared::tag_writes::parse_replacement(path, body)?;
        let mut transaction =
            state.pool.begin().await.map_err(|error| {
                internal_error("begin tag replacement", error)
            })?;
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM products WHERE id = ?)",
        )
        .bind(product_id)
        .fetch_one(&mut *transaction)
        .await
        .map_err(|error| internal_error("check product", error))?;
        if !exists {
            return Err(AppError::NotFound);
        }
        if !input.tag_ids.is_empty() {
            let found: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM tags WHERE id IN (SELECT value FROM json_each(?))",
            )
                .bind(serde_json::to_string(&input.tag_ids).expect("integer IDs serialize"))
                .fetch_one(&mut *transaction)
                .await
                .map_err(|error| internal_error("check tags", error))?;
            if found != input.tag_ids.len() as i64 {
                return Err(AppError::validation_field(
                    "tag_ids",
                    "one or more tags do not exist",
                ));
            }
        }
        sqlx::query("DELETE FROM product_tags WHERE product_id = ?")
            .bind(product_id)
            .execute(&mut *transaction)
            .await
            .map_err(|error| internal_error("clear product tags", error))?;
        for tag_id in input.tag_ids {
            sqlx::query(
                "INSERT INTO product_tags(product_id, tag_id) VALUES (?, ?)",
            )
            .bind(product_id)
            .bind(tag_id)
            .execute(&mut *transaction)
            .await
            .map_err(|error| internal_error("replace product tags", error))?;
        }
        let tags = sqlx::query_as::<_, TagView>(
            "SELECT tags.id, tags.name \
            FROM tags \
            JOIN product_tags ON tags.id = product_tags.tag_id \
            WHERE product_tags.product_id = ? \
            ORDER BY tags.id ASC",
        )
        .bind(product_id)
        .fetch_all(&mut *transaction)
        .await
        .map_err(|error| internal_error("read replaced tags", error))?;
        transaction
            .commit()
            .await
            .map_err(|error| internal_error("commit tag replacement", error))?;
        Ok(Json(tags))
    }
}
