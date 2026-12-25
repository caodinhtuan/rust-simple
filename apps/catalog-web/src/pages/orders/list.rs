//! Order collection page.

use super::data::{OrderListState, load_orders};
use crate::components::autocomplete_select::AutocompleteSelect;
use crate::formatting::DisplayFormat;
use crate::i18n::I18n;
use crate::pages::orders::status_presentation;
use crate::{
    components::pagination::Pagination, models::OrderSummary,
    pages::crud::routes::list_query,
};
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::{use_navigate, use_query_map};
use lucide_leptos::{
    BadgeCheck, BadgeX, Eye, FilePenLine, FileText, PackageCheck, PackageMinus,
    PackageSearch, PackageX, Plus, RefreshCw, RotateCw,
};

const ORDER_PAGE_SIZE_OPTIONS: [u32; 5] = [12, 24, 48, 96, 150];

fn order_card_status(order: &OrderSummary) -> &'static str {
    // Only drafts depend on current warehouse availability.
    match order.status.as_str() {
        "cancelled" => return "cancelled",
        "confirmed" => return "confirmed",
        "draft" => {}
        _ => return "unknown",
    }
    if matches!(
        order.stock_status.as_str(),
        "insufficient" | "low" | "sufficient"
    ) {
        return match order.stock_status.as_str() {
            "insufficient" => "insufficient",
            "low" => "low",
            _ => "sufficient",
        };
    }
    if order.items.is_empty() {
        return "unknown";
    }
    if order
        .items
        .iter()
        .any(|item| item.available_quantity < item.quantity)
    {
        "insufficient"
    } else if order
        .items
        .iter()
        .any(|item| item.available_quantity < item.quantity.saturating_mul(2))
    {
        "low"
    } else {
        "sufficient"
    }
}

fn card_presentation(
    order: &OrderSummary,
) -> (&'static str, &'static str, &'static str) {
    let surface = super::card_surface_class(order_card_status(order));
    match order_card_status(order) {
        "confirmed" => (
            surface,
            "border-order-confirmed-border bg-order-confirmed-bg text-order-confirmed-text",
            "ui-confirmed",
        ),
        "cancelled" => (
            surface,
            "border-order-cancelled-border bg-order-cancelled-bg text-order-cancelled-text",
            "ui-cancelled",
        ),
        "insufficient" => (
            surface,
            "border-stock-danger-border bg-stock-danger-bg text-stock-danger-text",
            "ui-stock-insufficient",
        ),
        "low" => (
            surface,
            "border-stock-warning-border bg-stock-warning-bg text-stock-warning-text",
            "ui-stock-low-buffer",
        ),
        "sufficient" => (
            surface,
            "border-stock-success-border bg-stock-success-bg text-stock-success-text",
            "ui-stock-sufficient",
        ),
        _ => (
            surface,
            "border-line bg-surface-muted text-secondary",
            "ui-stock-status-unknown",
        ),
    }
}

#[component]
pub(crate) fn page() -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let navigate = use_navigate();
    let invoice_id = RwSignal::new(None);
    let orders = RwSignal::new(Vec::<OrderSummary>::new());
    let indexed_orders = Memo::new(move |_| {
        orders.with(|rows| crate::row_index::build(rows, |row| Some(row.id)))
    });
    let busy = RwSignal::new(false);
    let search = RwSignal::new(String::new());
    let status_filter = RwSignal::new(String::new());
    let status_options = Signal::derive(move || {
        vec![
            (String::new(), i18n.text("ui-all-statuses")),
            ("draft".to_owned(), i18n.text("ui-draft")),
            ("confirmed".to_owned(), i18n.text("ui-confirmed")),
            ("cancelled".to_owned(), i18n.text("ui-cancelled")),
        ]
    });
    let query = use_query_map();
    let page = RwSignal::new(1u32);
    let page_size = RwSignal::new(24u32);
    let total = RwSignal::new(0i64);
    let error = RwSignal::new(String::new());
    let refresh_version = RwSignal::new(0u64);
    let scope = StoredValue::new(crate::request_scope::RequestScope::new());
    let state = OrderListState { orders, total, busy, error, scope };
    Effect::new(move |_| {
        let query = query.get();
        refresh_version.track();
        let current_page = query
            .get("page")
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|v| *v > 0)
            .unwrap_or(1);
        let size = query
            .get("per_page")
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|v| ORDER_PAGE_SIZE_OPTIONS.contains(v))
            .unwrap_or(24);
        let q = query.get("q").unwrap_or_default();
        let status = query.get("status").unwrap_or_default();
        page.set(current_page);
        page_size.set(size);
        search.set(q.clone());
        status_filter.set(status.clone());
        load_orders(list_query(current_page, size, &q, "", &status), state);
    });
    let refresh = move |_| refresh_version.update(|v| *v += 1);
    let navigate_query = {
        let navigate = navigate.clone();
        Callback::new(
            move |(p, size, q, status): (u32, u32, String, String)| {
                navigate(
                    &format!(
                        "/orders?{}",
                        list_query(p, size, &q, "", &status)
                    ),
                    Default::default(),
                )
            },
        )
    };
    let debounce = StoredValue::new(crate::request_scope::RequestScope::new());
    let on_search = move |event| {
        let text = event_target_value(&event);
        search.set(text.clone());
        let ticket = debounce.get_value().begin();
        set_timeout(
            move || {
                if ticket.is_current() {
                    navigate_query.run((
                        1,
                        page_size.get_untracked(),
                        text,
                        status_filter.get_untracked(),
                    ));
                }
            },
            std::time::Duration::from_millis(300),
        );
    };
    let open_create = move |_| navigate("/orders/new", Default::default());
    view! {
      <section class="flex overflow-hidden flex-col gap-4 mx-auto h-full min-h-0">
        <header class=concat!(
          "flex flex-wrap gap-4 justify-between items-center ",
          "p-5 rounded-2xl border shadow-sm border-line bg-surface",
        )>
          <div>
            <h1 class="mb-1 text-2xl font-bold text-ink">{move || i18n.text("ui-orders")}</h1>
            <p class="m-0 text-sm text-muted">{move || i18n.text("ui-order-page-description")}</p>
          </div>
          <div class="flex gap-2">
            <button
              type="button"
              class=concat!(
                "inline-flex gap-2 items-center py-2 px-4 text-sm font-semibold rounded-lg border cursor-pointer ",
                "disabled:opacity-50 border-line text-ink hover:bg-surface-muted",
              )
              on:click=refresh
              disabled=busy
            >
              <RefreshCw size=16 />
              {move || i18n.text("ui-refresh")}
            </button>
            <button
              type="button"
              class=concat!(
                "inline-flex gap-2 items-center py-2 px-4 text-sm font-bold text-white rounded-lg border ",
                "cursor-pointer border-catalog-500 bg-catalog-500 hover:bg-catalog-600",
              )
              on:click=open_create
            >
              <Plus size=16 />
              {move || i18n.text("ui-create-draft-order")}
            </button>
          </div>
        </header>
        <Show when=move || !error.get().is_empty()>
          <div
            role="alert"
            aria-live="polite"
            class=concat!(
              "flex flex-wrap gap-3 items-center py-2 px-3 text-sm rounded-lg border border-line bg-surface-muted ",
              "text-secondary",
            )
          >
            {move || i18n.error_text(&error.get())}
            <button
              type="button"
              class=concat!(
                "inline-flex gap-1.5 items-center py-1.5 px-2.5 font-semibold rounded-md border shrink-0 border-line ",
                "bg-surface text-accent hover:bg-accent-soft",
              )
              on:click=refresh
            >
              <RotateCw size=14 />
              {move || i18n.text("ui-retry")}
            </button>
          </div>
        </Show>
        <div class="grid gap-3 p-3 rounded-xl border border-line bg-surface sm:grid-cols-[minmax(0,1fr)_220px]">
          <label class="flex flex-col gap-1.5 text-xs font-semibold text-secondary">
            <span>{move || i18n.text("ui-search-orders")}</span>
            <input
              type="search"
              class="py-2.5 px-3 text-sm rounded-lg border border-input-border bg-input text-ink placeholder:text-muted"
              placeholder=move || i18n.text("ui-search-order-placeholder")
              prop:value=move || search.get()
              on:input=on_search
            />
          </label>
          <label class="flex flex-col gap-1.5 text-xs font-semibold text-secondary">
            <span>{move || i18n.text("ui-order-status-filter")}</span>
            <AutocompleteSelect
              label=Signal::derive(move || i18n.text("ui-order-status-filter"))
              options=status_options
              selected=Signal::derive(move || status_filter.get())
              on_change=Callback::new(move |value| {
                debounce.get_value().begin();
                navigate_query.run((1, page_size.get(), search.get(), value));
              })
              placeholder=Signal::derive(move || i18n.text("ui-all-statuses"))
              required=false
              disabled=busy.read_only().into()
            />
          </label>
        </div>
        <Show when=move || busy.get()>
          <div class="flex gap-2 items-center text-sm text-muted" role="status" aria-live="polite">
            <span
              class="rounded-full border-2 animate-spin size-4 border-accent/25 border-t-accent"
              aria-hidden="true"
            ></span>
            <span>{move || i18n.text("ui-loading")}</span>
          </div>
        </Show>
        <Show when=move || { !busy.get() && error.with(String::is_empty) && orders.with(|items| items.is_empty()) }>
          <p class="p-10 text-sm text-center rounded-xl border border-dashed border-line text-muted">
            {move || i18n.text("ui-no-orders")}
          </p>
        </Show>
        <super::invoice::InvoiceDialog selected=invoice_id />
        <div class="overflow-y-auto flex-1 pt-1 min-h-0">
          <div class="grid gap-2 md:grid-cols-2 xl:grid-cols-3">
            <Show when=move || busy.get() && orders.with(Vec::is_empty)>
              <div class="grid col-span-full gap-2 md:grid-cols-2 xl:grid-cols-3" aria-hidden="true">
                <For
                  each=move || vec![0, 1, 2, 3, 4, 5]
                  key=|index| *index
                  children=move |_| {
                    view! {
                      <article class="p-4 rounded-xl border animate-pulse border-line bg-surface">
                        <div class="flex justify-between items-center">
                          <span class="w-28 h-4 rounded bg-surface-muted"></span>
                          <span class="w-20 h-6 rounded-full bg-surface-muted"></span>
                        </div>
                        <div class="grid grid-cols-2 gap-3 my-4">
                          <span class="h-10 rounded bg-surface-muted"></span>
                          <span class="h-10 rounded bg-surface-muted"></span>
                          <span class="h-10 rounded bg-surface-muted"></span>
                          <span class="h-10 rounded bg-surface-muted"></span>
                        </div>
                        <span class="block w-20 h-9 rounded-lg bg-surface-muted"></span>
                      </article>
                    }
                  }
                />
              </div>
            </Show>
            <For
              each=move || { orders.with(|items| items.iter().map(|r| r.id).collect::<Vec<_>>()) }
              key=|id| *id
              children=move |id| {
                let row = Memo::new(move |_| {
                  indexed_orders
                    .with(|index| {
                      orders
                        .with(|rows| {
                          index.get(&id).and_then(|position| rows.get(*position)).cloned().unwrap_or_default()
                        })
                    })
                });
                view! {
                  <article
                    class=move || {
                      let (background, _, _) = card_presentation(&row.get());
                      format!(
                        "flex relative flex-col rounded-xl border shadow-sm transition \
                         duration-200 hover:shadow-md {background}",
                      )
                    }
                    class:animate-pulse=move || busy.get()
                    class:opacity-50=move || busy.get()
                  >
                    <div
                      data-testid="order-status-flag"
                      class=move || {
                        let (_, surface, text) = status_presentation(&row.get().status);
                        format!(
                          "flex w-full flex-wrap items-center gap-x-2 gap-y-1.5 rounded-t-xl \
                            border-b px-3 py-2 text-xs font-bold shadow-sm {surface} {text}",
                        )
                      }
                    >
                      <span class="flex items-center shrink-0" aria-hidden="true">
                        {move || match row.get().status.as_str() {
                          "draft" => view! { <FilePenLine size=15 /> }.into_any(),
                          "confirmed" => view! { <BadgeCheck size=15 /> }.into_any(),
                          "cancelled" => view! { <BadgeX size=15 /> }.into_any(),
                          _ => view! { <span>"?"</span> }.into_any(),
                        }}
                      </span>
                      <span>{move || i18n.text(status_presentation(&row.get().status).0)}</span>
                      <span class="opacity-40" aria-hidden="true">
                        "|"
                      </span>
                      <h2 class=move || {
                        let color = match order_card_status(&row.get()) {
                          "confirmed" => "text-order-confirmed-text",
                          "cancelled" => "text-order-cancelled-text",
                          "insufficient" => "text-stock-danger-text",
                          "low" => "text-stock-warning-text",
                          "sufficient" => "text-stock-success-text",
                          _ => "text-ink",
                        };
                        format!("text-sm font-bold {color}")
                      }>{i18n.text_with_args("ui-order-number", &[("id", id.to_string())])}</h2>
                      <Show when=move || row.get().status == "draft">
                        <span class=move || {
                          let (_, badge, _) = card_presentation(&row.get());
                          format!(
                            "ml-auto inline-flex items-center gap-1.5 rounded-full border px-2.5 \
                              py-1 text-[10px] font-bold {badge}",
                          )
                        }>
                          <span class="flex items-center shrink-0" aria-hidden="true">
                            {move || match order_card_status(&row.get()) {
                              "insufficient" => view! { <PackageX size=14 /> }.into_any(),
                              "low" => view! { <PackageMinus size=14 /> }.into_any(),
                              "sufficient" => view! { <PackageCheck size=14 /> }.into_any(),
                              _ => view! { <PackageSearch size=14 /> }.into_any(),
                            }}
                          </span>
                          {move || {
                            let (_, _, label) = card_presentation(&row.get());
                            i18n.text(label)
                          }}
                        </span>
                      </Show>
                    </div>
                    <dl class="grid grid-cols-2 gap-3 my-4 mx-4 text-sm">
                      <div>
                        <dt class="text-xs text-muted">{move || i18n.text("ui-customer")}</dt>
                        <dd class="m-0 font-semibold text-secondary">
                          {move || { row.get().customer_name.unwrap_or_else(|| "—".to_owned()) }}
                        </dd>
                      </div>
                      <div>
                        <dt class="text-xs text-muted">{move || i18n.text("ui-warehouses")}</dt>
                        <dd class="m-0 font-semibold text-secondary">
                          {move || { row.get().warehouse_name.unwrap_or_else(|| "—".to_owned()) }}
                        </dd>
                      </div>
                      <div>
                        <dt class="text-xs text-muted">{move || i18n.text("ui-created")}</dt>
                        <dd class="m-0 font-semibold text-secondary">
                          {move || { DisplayFormat::new(&i18n.locale()).datetime(&row.get().created_at) }}
                        </dd>
                      </div>
                      <div>
                        <dt class="text-xs text-muted">{move || i18n.text("ui-order-total")}</dt>
                        <dd class="m-0 font-semibold text-secondary">
                          {move || { DisplayFormat::new(&i18n.locale()).vnd(row.get().total_vnd) }}
                        </dd>
                      </div>
                    </dl>
                    <div
                      class="flex gap-2 justify-between items-center py-3 px-3 mt-auto border-t sm:px-4 border-line"
                      data-testid="order-card-actions"
                    >
                      <A
                        href=format!("/orders/{id}")
                        attr:class=concat!(
                          "inline-flex gap-1.5 justify-center items-center py-2 px-2.5 text-sm font-semibold ",
                          "whitespace-nowrap ",
                          "rounded-lg border border-line bg-surface text-ink hover:bg-surface-muted ",
                          "focus-visible:outline-2 ",
                          "focus-visible:outline-offset-2 focus-visible:outline-accent after:absolute after:inset-0 ",
                          "after:rounded-xl ",
                          "sm:px-3 min-h-10",
                        )
                      >
                        <span class="inline-flex shrink-0" aria-hidden="true">
                          <Eye size=16 />
                        </span>
                        {move || i18n.text("ui-view")}
                      </A>
                      <button
                        type="button"
                        class=concat!(
                          "inline-flex relative z-10 gap-1.5 justify-center items-center py-2 px-2.5 text-sm ",
                          "font-semibold ",
                          "whitespace-nowrap rounded-lg border sm:px-3 border-line bg-surface text-accent min-h-10 ",
                          "hover:bg-surface-muted focus-visible:outline-2 focus-visible:outline-offset-2 ",
                          "focus-visible:outline-accent",
                        )
                        aria-haspopup="dialog"
                        on:click=move |_| invoice_id.set(Some(id))
                      >
                        <span class="inline-flex shrink-0" aria-hidden="true">
                          <FileText size=16 />
                        </span>
                        {move || i18n.text("ui-invoice-view")}
                      </button>
                    </div>
                  </article>
                }
              }
            />
          </div>
        </div>
        <Pagination
          options=ORDER_PAGE_SIZE_OPTIONS.to_vec()
          page=page.read_only()
          page_size=page_size.read_only()
          total=total.read_only()
          visible_count=Signal::derive(move || orders.with(Vec::len))
          busy=busy.read_only()
          on_page=Callback::new(move |p| {
            navigate_query.run((p, page_size.get(), search.get(), status_filter.get()))
          })
          on_page_size=Callback::new(move |size| { navigate_query.run((1, size, search.get(), status_filter.get())) })
        />
      </section>
    }
}
