use super::status_presentation;
use crate::components::button_styles::{BUTTON_PRIMARY, BUTTON_SECONDARY};
use crate::formatting::{DisplayFormat, EMPTY};
use crate::i18n::I18n;
use crate::request_scope::RequestScope;
use leptos::{prelude::*, task::spawn_local};
use leptos_router::hooks::use_params_map;
use lucide_leptos::{ArrowLeft, Download, ExternalLink, Printer, RotateCw, X};
use serde::Deserialize;

#[derive(Deserialize)]
struct Order {
    id: i64,
    customer_name_snapshot: Option<String>,
    recipient_name: String,
    phone: String,
    address_line: String,
    city: String,
    created_at: String,
    status: String,
    total_vnd: i64,
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    sku_snapshot: String,
    name_snapshot: String,
    quantity: i64,
    unit_price_vnd: i64,
}

#[component]
pub(crate) fn page() -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let params = use_params_map();
    let id = Memo::new(move |_| {
        params
            .get()
            .get("id")
            .and_then(|id| id.parse::<i64>().ok())
            .filter(|id| *id > 0)
    });
    view! {
      <div class="flex overflow-hidden flex-col px-1 h-full min-h-0 invoice-page">
        <div class="flex overflow-hidden flex-col flex-1 min-h-0 invoice-page-preview">
          <Show when=move || id.get().is_none()>
            <div class="flex flex-wrap gap-3 justify-between items-center mx-auto mb-3 w-full max-w-4xl">
              <p role="alert">{move || i18n.text("ui-select-valid-id")}</p>
              <a class=BUTTON_SECONDARY href="/orders">
                <span class="inline-flex shrink-0" aria-hidden="true">
                  <ArrowLeft size=16 />
                </span>
                {i18n.text("ui-back-to-list")}
              </a>
            </div>
          </Show>
          <InvoicePreview id=id.into() show_back_button=true />
        </div>
      </div>
    }
}

#[component]
pub(crate) fn invoice_dialog(selected: RwSignal<Option<i64>>) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    Effect::new(move |_| {
        let selected_id = selected.get();
        if let Some(dialog) = dialog.get()
            && selected_id.is_some()
            && !dialog.open()
            && dialog.show_modal().is_err()
        {
            selected.set(None);
        }
    });
    view! {
      <dialog
        node_ref=dialog
        class="invoice-dialog"
        aria-labelledby="invoice-dialog-title"
        on:close=move |_| selected.set(None)
      >
        <div class="invoice-dialog-toolbar">
          <span id="invoice-dialog-title" class="invoice-dialog-title">
            {move || i18n.text("ui-invoice-title")}
          </span>
          {move || {
            selected
              .get()
              .map(|id| {
                view! {
                  <a class=BUTTON_SECONDARY href=format!("/orders/{id}/invoice")>
                    <span class="inline-flex shrink-0" aria-hidden="true">
                      <ExternalLink size=16 />
                    </span>
                    {i18n.text("ui-invoice-open-page")}
                  </a>
                }
              })
          }}
          <button
            type="button"
            autofocus
            class="invoice-close"
            aria-label=move || i18n.text("ui-close")
            title=move || i18n.text("ui-close")
            on:click=move |_| {
              if let Some(dialog) = dialog.get() {
                dialog.close();
              }
            }
          >
            <span class="inline-flex" aria-hidden="true">
              <X size=20 />
            </span>
          </button>
        </div>
        <InvoicePreview id=selected.into() show_back_button=false />
      </dialog>
    }
}

#[component]
fn invoice_preview(
    id: Signal<Option<i64>>,
    show_back_button: bool,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let scope = StoredValue::new(RequestScope::new());
    let result = RwSignal::new(None::<Result<Order, String>>);
    let retry = RwSignal::new(0_u64);
    Effect::new(move |_| {
        retry.track();
        let ticket = scope.get_value().begin();
        result.set(None);
        let Some(id) = id.get() else { return };
        spawn_local(async move {
            let order =
                crate::api::get_for_scope(&format!("/orders/{id}"), &ticket)
                    .await;
            if ticket.is_current() {
                result.set(Some(order));
            }
        });
    });

    view! {
      <style>{include_str!("invoice.css")}</style>
      {move || {
        if id.get().is_none() {
          return ().into_any();
        }
        result
          .with(|result| match result {
            Some(Ok(order)) => invoice_document(order, i18n, show_back_button).into_any(),
            Some(Err(error)) => {
              view! {
                <div class="mx-auto max-w-4xl">
                  <h1 class="text-xl font-bold">{i18n.text("ui-invoice-title")}</h1>
                  <p role="alert" class="text-error">
                    {i18n.error_text(error)}
                  </p>
                  <button type="button" class=BUTTON_SECONDARY on:click=move |_| retry.update(|n| *n += 1)>
                    <span class="inline-flex shrink-0" aria-hidden="true">
                      <RotateCw size=16 />
                    </span>
                    {i18n.text("ui-retry")}
                  </button>
                </div>
              }
                .into_any()
            }
            None => {
              view! {
                <div class="mx-auto max-w-4xl">
                  <h1 class="text-xl font-bold">{i18n.text("ui-invoice-title")}</h1>
                  <p role="status">{i18n.text("ui-loading")}</p>
                </div>
              }
                .into_any()
            }
          })
      }}
    }
}

fn print_invoice(id: i64) {
    if let Some(window) = web_sys::window()
        && let Some(document) = window.document()
    {
        let previous_title = document.title();
        document.set_title(&format!("order-{id}-invoice"));
        let _ = window.print();
        document.set_title(&previous_title);
    }
}

fn invoice_document(
    order: &Order,
    i18n: I18n,
    show_back_button: bool,
) -> impl IntoView + use<> {
    let order_id = order.id;
    let locale = i18n.locale();
    let format = DisplayFormat::new(&locale);
    let seller = option_env!("CATALOG_INVOICE_SELLER_NAME")
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| i18n.text("ui-app-name"));
    let lines = order.items.iter().map(|item| {
        let subtotal = item.unit_price_vnd.checked_mul(item.quantity);
        view! {
          <tr>
            <td>{item.sku_snapshot.clone()}</td>
            <th scope="row">{item.name_snapshot.clone()}</th>
            <td class="invoice-number">{format.integer(item.quantity)}</td>
            <td class="invoice-number">{format.vnd(item.unit_price_vnd)}</td>
            <td class="invoice-number">{subtotal.map_or_else(|| EMPTY.to_owned(), |value| format.vnd(value))}</td>
          </tr>
        }
    }).collect_view();

    view! {
      <div class="invoice-actions">
        <div class="invoice-actions-start">
          {show_back_button
            .then(|| {
              view! {
                <a class=BUTTON_SECONDARY href=format!("/orders/{order_id}")>
                  <span class="inline-flex shrink-0" aria-hidden="true">
                    <ArrowLeft size=16 />
                  </span>
                  {i18n.text("ui-invoice-back")}
                </a>
              }
            })}
          <p
            id="invoice-pdf-help"
            class="my-0 text-sm text-muted [@container(min-width:701px)]:block [@container(max-width:700px)]:hidden"
          >
            {i18n.text("ui-invoice-pdf-help")}
          </p>
        </div>
        <div class="invoice-actions-end">
          <button type="button" class=BUTTON_SECONDARY on:click=move |_| print_invoice(order_id)>
            <span class="inline-flex shrink-0" aria-hidden="true">
              <Printer size=16 />
            </span>
            {i18n.text("ui-invoice-print")}
          </button>
          <button
            type="button"
            class=BUTTON_PRIMARY
            aria-describedby="invoice-pdf-help"
            on:click=move |_| print_invoice(order_id)
          >
            <span class="inline-flex shrink-0" aria-hidden="true">
              <Download size=16 />
            </span>
            {i18n.text("ui-invoice-pdf")}
          </button>
        </div>
      </div>
      <article class="invoice-document">
        <header class="invoice-heading">
          <div class="invoice-brand">
            <img
              class="invoice-logo"
              src=option_env!("CATALOG_INVOICE_SELLER_LOGO").filter(|path| !path.is_empty()).unwrap_or("/favicon.svg")
              alt=""
              width="48"
              height="48"
            />
            <div>
              <p class="invoice-label">{i18n.text("ui-invoice-seller")}</p>
              <p class="invoice-seller">{seller}</p>
              {option_env!("CATALOG_INVOICE_SELLER_ADDRESS")
                .filter(|value| !value.is_empty())
                .map(|value| view! { <p>{value}</p> })}
              {option_env!("CATALOG_INVOICE_SELLER_CONTACT")
                .filter(|value| !value.is_empty())
                .map(|value| view! { <p>{value}</p> })}
            </div>
          </div>
          <div class="invoice-identity">
            <h1>{i18n.text("ui-invoice-title")}</h1>
            <p class="invoice-reference">{i18n.text_with_args("ui-order-number", &[("id", order.id.to_string())])}</p>
          </div>
        </header>
        <dl class="invoice-metadata">
          <div>
            <dt class="invoice-label">{i18n.text("ui-created")}</dt>
            <dd>
              <time datetime=order.created_at.clone()>{format.datetime(&order.created_at)}</time>
            </dd>
          </div>
          <div>
            <dt class="invoice-label">{i18n.text("field-status")}</dt>
            <dd>
              <span class="invoice-status" data-status=order.status.clone()>
                {i18n.text(status_presentation(&order.status).0)}
              </span>
            </dd>
          </div>
        </dl>
        <div class="invoice-parties">
          <section>
            <h2>{i18n.text("ui-customer")}</h2>
            <p>{order.customer_name_snapshot.as_deref().unwrap_or(&order.recipient_name).to_owned()}</p>
          </section>
          <section>
            <h2>{i18n.text("ui-invoice-delivery")}</h2>
            <p>{order.recipient_name.clone()}</p>
            <p>{order.phone.clone()}</p>
            <p>{order.address_line.clone()}</p>
            <p>{order.city.clone()}</p>
          </section>
        </div>
        {if order.items.is_empty() {
          view! { <p>{i18n.text("ui-invoice-empty")}</p> }.into_any()
        } else {
          view! {
            <div class="invoice-table-scroll" tabindex="0" role="region" aria-labelledby="invoice-items">
              <table>
                <caption id="invoice-items">{i18n.text("ui-invoice-items")}</caption>
                <thead>
                  <tr>
                    <th scope="col">{i18n.text("field-sku")}</th>
                    <th scope="col">{i18n.text("field-name")}</th>
                    <th scope="col" class="invoice-number">
                      {i18n.text("ui-quantity")}
                    </th>
                    <th scope="col" class="invoice-number">
                      {i18n.text("ui-order-unit-price")}
                    </th>
                    <th scope="col" class="invoice-number">
                      {i18n.text("ui-order-subtotal")}
                    </th>
                  </tr>
                </thead>
                <tbody>{lines}</tbody>
              </table>
            </div>
          }
            .into_any()
        }}
        <footer class="invoice-total">
          <span>{i18n.text("ui-invoice-total")}</span>
          <strong>{format.vnd(order.total_vnd)}</strong>
        </footer>
      </article>
    }
}
