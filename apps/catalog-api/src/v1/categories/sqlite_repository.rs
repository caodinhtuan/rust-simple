//! SQLite adapter for the shared category repository port.

use crate::{
    pagination::{Pagination, PaginationMeta},
    shared::{
        domain::categories::{CategoryRecord, ValidatedCategory},
        ports::categories::{CategoryRepository, RepositoryFuture},
    },
    v1::{
        categories::{model::CategoryRow, repository},
        db_error::{self, DbOperation},
    },
};

/// Category persistence implementation for the v1 SQLite backend.
#[derive(Clone)]
pub struct SqliteCategoryRepository {
    pool: sqlx::SqlitePool,
}

impl SqliteCategoryRepository {
    pub fn new(pool: sqlx::SqlitePool) -> Self {
        Self { pool }
    }
}

impl CategoryRepository for SqliteCategoryRepository {
    fn create(
        &self,
        input: ValidatedCategory,
    ) -> RepositoryFuture<'_, CategoryRecord> {
        Box::pin(async move {
            repository::create(&self.pool, input)
                .await
                .map(to_record)
                .map_err(|error| {
                    db_error::map_sqlx_error(
                        error,
                        DbOperation::Write,
                        "write category",
                    )
                })
        })
    }

    fn find_by_id(
        &self,
        id: i64,
    ) -> RepositoryFuture<'_, Option<CategoryRecord>> {
        Box::pin(async move {
            repository::find_by_id(&self.pool, id)
                .await
                .map(|row| row.map(to_record))
                .map_err(|error| crate::internal_error("load category", error))
        })
    }

    fn list(
        &self,
        pagination: Pagination,
        search: Option<String>,
    ) -> RepositoryFuture<'_, (Vec<CategoryRecord>, PaginationMeta)> {
        Box::pin(async move {
            let (rows, total) =
                repository::list(&self.pool, &pagination, search.as_deref())
                    .await
                    .map_err(|error| {
                        crate::internal_error("list categories", error)
                    })?;
            Ok((
                rows.into_iter().map(to_record).collect(),
                pagination.metadata(total),
            ))
        })
    }

    fn update(
        &self,
        id: i64,
        input: ValidatedCategory,
    ) -> RepositoryFuture<'_, Option<CategoryRecord>> {
        Box::pin(async move {
            repository::update(&self.pool, id, input)
                .await
                .map(|row| row.map(to_record))
                .map_err(|error| {
                    db_error::map_sqlx_error(
                        error,
                        DbOperation::Write,
                        "write category",
                    )
                })
        })
    }

    fn delete(&self, id: i64) -> RepositoryFuture<'_, bool> {
        Box::pin(async move {
            repository::delete(&self.pool, id).await.map_err(|error| {
                db_error::map_sqlx_error(
                    error,
                    DbOperation::Delete,
                    "delete category",
                )
            })
        })
    }
}

fn to_record(row: CategoryRow) -> CategoryRecord {
    CategoryRecord {
        id: row.id,
        name: row.name,
        description: row.description,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}
