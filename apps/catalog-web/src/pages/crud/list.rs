use crate::components::{
    async_state::AsyncState,
    data_table::DataTable,
    filter_toolbar::EntityFilterToolbar,
    filter_toolbar::FilterToolbar,
    page_header::PageHeader,
    pagination::{PAGE_SIZE_OPTIONS, Pagination},
};
use crate::forms::{EntityConfig, positive_id};
use crate::i18n::I18n;
use crate::pages::crud::data::{
    EntityListQuery, EntityListState, request_entity_rows,
};
use crate::pages::crud::helpers::{
    create_action_key, resource_description, resource_title_key, table_columns,
};
use crate::pages::crud::routes::{
    collection_route, create_route, detail_route, list_query,
};
use leptos::prelude::*;
use leptos_router::hooks::{use_navigate, use_params_map, use_query_map};
use lucide_leptos::{ArrowLeft, Plus};
use serde_json::Value;

/// Server-paginated list view, with product filters synchronized to its URL.
#[component]
pub(crate) fn page(config: EntityConfig) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let params = use_params_map();
    let query = use_query_map();
    let navigate = use_navigate();
    let config = StoredValue::new(config);
    let rows = RwSignal::new(Vec::<Value>::new());
    let total = RwSignal::new(0_i64);
    let page_number = RwSignal::new(1_u32);
    let page_size = RwSignal::new(crate::pages::crud::routes::PAGE_SIZE);
    let search = RwSignal::new(String::new());
    let category = RwSignal::new(String::new());
    let status = RwSignal::new(String::new());
    let message = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let scope = crate::request_scope::RequestScope::new();

    let reload = RwSignal::new(0u64);
    Effect::new(move |_| {
        reload.track();
        let query_values = query.get();
        let requested_page = query_values
            .get("page")
            .and_then(|value| value.parse::<u32>().ok())
            .filter(|page| *page > 0)
            .unwrap_or(1);
        let requested_page_size = query_values
            .get("per_page")
            .and_then(|value| value.parse::<u32>().ok())
            .filter(|size| PAGE_SIZE_OPTIONS.contains(size))
            .unwrap_or(crate::pages::crud::routes::PAGE_SIZE);
        let current_search = query_values.get("q").unwrap_or_default();
        let current_category =
            query_values.get("category_id").unwrap_or_default();
        let current_status = query_values.get("status").unwrap_or_default();
        page_number.set(requested_page);
        page_size.set(requested_page_size);
        search.set(current_search.clone());
        category.set(current_category.clone());
        status.set(current_status.clone());

        let parent_id = params.get().get("customer_id").unwrap_or_default();
        if config.get_value().parented && !positive_id(&parent_id) {
            scope.begin();
            busy.set(false);
            message.set(i18n.text("ui-enter-valid-customer-id"));
            rows.set(Vec::new());
            total.set(0);
            return;
        }

        request_entity_rows(
            config.get_value(),
            EntityListQuery {
                parent_id,
                page: requested_page,
                page_size: requested_page_size,
                search: current_search,
                category_id: current_category,
                status: current_status,
            },
            EntityListState {
                rows,
                total,
                message,
                busy,
                i18n,
                scope: scope.clone(),
            },
        );
    });

    let route_parent =
        move || params.get().get("customer_id").unwrap_or_default();
    let collection =
        move || collection_route(&config.get_value(), &route_parent());
    let on_create = {
        let navigate = navigate.clone();
        Callback::new(move |_| {
            navigate(
                &create_route(&config.get_value(), &route_parent()),
                Default::default(),
            )
        })
    };
    let on_view = {
        let navigate = navigate.clone();
        Callback::new(move |id: i64| {
            let parent_id = route_parent();
            navigate(
                &detail_route(&config.get_value(), &parent_id, &id.to_string()),
                Default::default(),
            );
        })
    };
    let on_page = {
        let navigate = navigate.clone();
        Callback::new(move |requested_page: u32| {
            let query = list_query(
                requested_page,
                page_size.get(),
                &search.get(),
                &category.get(),
                &status.get(),
            );
            navigate(&format!("{}?{query}", collection()), Default::default());
        })
    };
    let on_filter = {
        let navigate = navigate.clone();
        Callback::new(move |_| {
            let query = list_query(
                1,
                page_size.get(),
                &search.get(),
                &category.get(),
                &status.get(),
            );
            navigate(&format!("{}?{query}", collection()), Default::default());
        })
    };
    let on_page_size = {
        let navigate = navigate.clone();
        Callback::new(move |requested_size: u32| {
            let query = list_query(
                1,
                requested_size,
                &search.get(),
                &category.get(),
                &status.get(),
            );
            navigate(&format!("{}?{query}", collection()), Default::default());
        })
    };
    let back_to_customer = {
        let navigate = navigate.clone();
        Callback::new(move |_| {
            navigate(
                &format!("/customers/{}", route_parent()),
                Default::default(),
            );
        })
    };
    let header_action = view! {
      <div class="flex flex-wrap gap-2">
        <Show when=move || config.get_value().parented>
          <button
            type="button"
            class=concat!(
              "inline-flex gap-2 items-center py-2.5 px-3 text-sm font-semibold rounded-lg border transition ",
              "border-line bg-surface text-secondary hover:border-accent/40 hover:bg-accent-soft hover:text-accent",
            )
            on:click=move |_| back_to_customer.run(())
          >
            <ArrowLeft size=16 />
            {move || i18n.text("ui-back-to-customer")}
          </button>
        </Show>
        <button
          type="button"
          class=concat!(
            "inline-flex gap-2 items-center py-2.5 px-4 text-sm font-bold text-white rounded-lg border ",
            "border-catalog-500 bg-catalog-500 hover:bg-catalog-600",
          )
          on:click=move |_| on_create.run(())
        >
          <Plus size=16 />
          {move || i18n.text(create_action_key(config.get_value().title))}
        </button>
      </div>
    }
    .into_any();
    let title = Signal::derive(move || {
        i18n.text(resource_title_key(config.get_value().title))
    });
    let description = Signal::derive(move || {
        i18n.text(resource_description(config.get_value().title))
    });
    let resource_title = config.get_value().title;
    let product_list = resource_title == "Products";
    let entity_filter = match resource_title {
        "Customers" => Some(("ui-search-customer-fields", true)),
        "Warehouses" => Some(("ui-search-warehouse-fields", true)),
        "Brands" => Some(("ui-search-brand-fields", false)),
        "Tags" => Some(("ui-search-tag-fields", false)),
        "Categories" => Some(("ui-search-category-fields", false)),
        _ => None,
    };

    view! {
      <section class=concat!(
        "flex overflow-hidden flex-col p-3 mx-auto h-full min-h-0 rounded-2xl border border-line bg-surface ",
        "shadow-[0_12px_35px_#0000000a] max-[760px]:overflow-y-auto max-[760px]:p-3",
      )>
        <PageHeader title description action=header_action />
        <AsyncState
          loading=busy.read_only()
          message=message.into()
          error=true
          on_retry=Callback::new(move |_| reload.update(|v| *v += 1))
        />
        <Show when=move || product_list>
          <FilterToolbar search category status busy on_apply=on_filter />
        </Show>
        {entity_filter
          .map(|(search_label, show_status)| {
            view! { <EntityFilterToolbar search status busy on_apply=on_filter search_label show_status /> }
          })}
        <div class="flex-1 pb-3 min-h-0 max-[760px]:min-h-64">
          <Show when=move || busy.get() && rows.with(Vec::is_empty)>
            <div class="overflow-hidden rounded-xl border border-line" aria-hidden="true">
              <div class="grid grid-cols-4 gap-4 py-3 px-4 border-b border-line bg-table-header">
                <span class="w-12 h-3 rounded animate-pulse bg-line"></span>
                <span class="w-24 h-3 rounded animate-pulse bg-line"></span>
                <span class="w-20 h-3 rounded animate-pulse bg-line"></span>
                <span class="w-16 h-3 rounded animate-pulse bg-line"></span>
              </div>
              <For
                each=move || vec![0, 1, 2, 3, 4, 5]
                key=|index| *index
                children=move |_| {
                  view! {
                    <div class="grid grid-cols-4 gap-4 items-center p-4 border-b last:border-b-0 border-line-soft">
                      <span class="w-10 h-3 rounded animate-pulse bg-surface-muted"></span>
                      <span class="w-3/4 h-3 rounded animate-pulse bg-surface-muted"></span>
                      <span class="w-2/3 h-3 rounded animate-pulse bg-surface-muted"></span>
                      <span class="justify-self-end w-16 h-7 rounded-md animate-pulse bg-surface-muted"></span>
                    </div>
                  }
                }
              />
            </div>
          </Show>
          <Show when=move || { !busy.get() && message.with(String::is_empty) && rows.get().is_empty() }>
            <div class=concat!(
              "grid gap-2 justify-items-center py-11 px-5 ",
              "text-center rounded-xl border border-dashed border-line",
            )>
              <strong class="text-secondary">
                {move || {
                  if total.get() == 0 { i18n.text("ui-no-records") } else { i18n.text("ui-no-records-page") }
                }}
              </strong>
              <p class="mb-0 text-xs text-muted">{move || i18n.text("ui-adjust-filters")}</p>
            </div>
          </Show>
          <Show when=move || !rows.get().is_empty()>
            <DataTable rows=rows.read_only() columns=table_columns(&rows.get()) busy=busy.read_only() on_view />
          </Show>
        </div>
        <Pagination
          page=page_number.read_only()
          page_size=page_size.read_only()
          total=total.read_only()
          visible_count=Signal::derive(move || rows.with(Vec::len))
          busy=busy.read_only()
          on_page
          on_page_size
        />
      </section>
    }
}
