//! Persistence boundary for category CRUD operations.

use crate::{
    AppError,
    pagination::{Pagination, PaginationMeta},
};
use std::{future::Future, pin::Pin};

use super::super::domain::categories::{CategoryRecord, ValidatedCategory};

/// Boxed future keeps this interface usable as `dyn CategoryRepository`
/// without requiring an async-trait macro dependency.
pub type RepositoryFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, AppError>> + Send + 'a>>;

/// Operations required by category HTTP handlers, independent of SQL dialect.
pub trait CategoryRepository: Send + Sync {
    fn create(
        &self,
        input: ValidatedCategory,
    ) -> RepositoryFuture<'_, CategoryRecord>;

    fn find_by_id(
        &self,
        id: i64,
    ) -> RepositoryFuture<'_, Option<CategoryRecord>>;

    fn list(
        &self,
        pagination: Pagination,
        search: Option<String>,
    ) -> RepositoryFuture<'_, (Vec<CategoryRecord>, PaginationMeta)>;

    fn update(
        &self,
        id: i64,
        input: ValidatedCategory,
    ) -> RepositoryFuture<'_, Option<CategoryRecord>>;

    fn delete(&self, id: i64) -> RepositoryFuture<'_, bool>;
}
