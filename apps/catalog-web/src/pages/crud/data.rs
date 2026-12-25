//! API requests and related display-name hydration for shared CRUD pages.

use crate::forms::{
    EntityConfig, encode_query_value, positive_id, product_list_path,
};
use crate::i18n::I18n;
use crate::{api, models::Page};
use futures_util::future::join_all;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

pub(crate) struct EntityListQuery {
    pub(crate) parent_id: String,
    pub(crate) page: u32,
    pub(crate) page_size: u32,
    pub(crate) search: String,
    pub(crate) category_id: String,
    pub(crate) status: String,
}

#[derive(Clone)]
pub(crate) struct EntityListState {
    pub(crate) rows: RwSignal<Vec<Value>>,
    pub(crate) total: RwSignal<i64>,
    pub(crate) message: RwSignal<String>,
    pub(crate) busy: RwSignal<bool>,
    pub(crate) i18n: I18n,
    pub(crate) scope: crate::request_scope::RequestScope,
}

/// Build the resource URL, fetch its page, and update the owning list state.
pub(crate) fn request_entity_rows(
    config: EntityConfig,
    query: EntityListQuery,
    state: EntityListState,
) {
    let ticket = state.scope.begin();
    if config.parented && !positive_id(&query.parent_id) {
        state.rows.set(vec![]);
        state.total.set(0);
        state.busy.set(false);
        state
            .message
            .set(state.i18n.text("ui-enter-valid-customer-id"));
        return;
    }

    let path = if config.title == "Products" {
        product_list_path(
            query.page,
            query.page_size,
            &query.search,
            &query.category_id,
            &query.status,
        )
    } else if config.parented {
        format!(
            "{}/{}/addresses?page={}&per_page={}",
            config.path, query.parent_id, query.page, query.page_size
        )
    } else {
        let mut path = format!(
            "{}?page={}&per_page={}",
            config.path, query.page, query.page_size
        );
        if !query.search.trim().is_empty() {
            path.push_str("&q=");
            path.push_str(&encode_query_value(query.search.trim()));
        }
        if matches!(config.title, "Customers" | "Warehouses")
            && !query.status.trim().is_empty()
        {
            path.push_str("&status=");
            path.push_str(&encode_query_value(query.status.trim()));
        }
        path
    };

    state.message.set(String::new());
    state.busy.set(true);
    spawn_local(async move {
        let response = api::get_for_scope::<Page<Value>>(&path, &ticket).await;
        if !ticket.is_current() {
            return;
        }
        match response {
            Ok(response) => {
                let mut rows = response.data;
                let columns = super::helpers::table_columns(&rows);
                let labels =
                    resolve_foreign_key_names(&mut rows, &columns, &ticket)
                        .await;
                if !ticket.is_current() {
                    return;
                }
                if let Err(error) = labels {
                    state.message.set(error);
                }
                state.rows.set(rows);
                state.total.set(response.pagination.total);
            }
            Err(error) => state.message.set(error),
        }
        state.busy.set(false);
    });
}

async fn resolve_foreign_key_names(
    rows: &mut [Value],
    columns: &[String],
    ticket: &crate::request_scope::Ticket,
) -> Result<(), String> {
    let relationships = [
        ("category_id", "/categories"),
        ("brand_id", "/brands"),
        ("customer_id", "/customers"),
        ("warehouse_id", "/warehouses"),
        ("product_id", "/products"),
    ];

    let lookups = relationships
        .into_iter()
        .filter_map(|(foreign_key, endpoint)| {
            if !columns.iter().any(|column| column == foreign_key) {
                return None;
            }
            let referenced_ids = rows
                .iter()
                .filter_map(|row| row[foreign_key].as_i64())
                .collect::<BTreeSet<_>>();
            if referenced_ids.is_empty() {
                return None;
            }
            let ids = referenced_ids
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(",");
            let resource = endpoint.rsplit('/').next().unwrap_or_default();
            let path = format!("/lookups/{resource}?ids={ids}&per_page=150");
            Some(async move {
                let response =
                    api::get_for_scope::<Value>(&path, ticket).await?;
                let labels = response["data"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|record| {
                        Some((
                            record["id"].as_i64()?,
                            record["label"].as_str()?.to_owned(),
                        ))
                    })
                    .collect::<HashMap<_, _>>();
                Ok::<_, String>((foreign_key, labels))
            })
        })
        .collect::<Vec<_>>();

    for (foreign_key, labels) in join_all(lookups)
        .await
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?
    {
        let label_key = format!("{}_name", foreign_key.trim_end_matches("_id"));
        for row in rows.iter_mut() {
            let label = row[foreign_key]
                .as_i64()
                .and_then(|identifier| labels.get(&identifier));
            if let (Some(label), Some(object)) = (label, row.as_object_mut()) {
                object.insert(label_key.clone(), Value::String(label.clone()));
            }
        }
    }
    Ok(())
}
