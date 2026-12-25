//! Draft order creation form.

use crate::api;
use crate::components::back_button::BackButton;
use crate::components::focus_first_invalid::FocusFirstInvalid;
use crate::components::form_controls::{ReferenceSelectInput, TextInput};
use crate::forms::positive_id;
use crate::i18n::I18n;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::hooks::use_navigate;
use lucide_leptos::ShoppingCart;
use serde_json::Value;

#[component]
pub(crate) fn page() -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let navigate = use_navigate();
    let navigate_submit = navigate.clone();
    let back_to_list = {
        let navigate = navigate.clone();
        Callback::new(move |_| navigate("/orders", Default::default()))
    };
    let customer_id = RwSignal::new(String::new());
    let warehouse_id = RwSignal::new(String::new());
    let address_id = RwSignal::new(String::new());
    let product_id = RwSignal::new(String::new());
    let quantity = RwSignal::new("1".to_owned());
    let busy = RwSignal::new(false);
    let field_errors =
        RwSignal::new(std::collections::HashMap::<String, String>::new());
    let focus_invalid_request = RwSignal::new(0_u64);

    let scope = StoredValue::new(crate::request_scope::RequestScope::new());
    let submit = move |event: web_sys::SubmitEvent| {
        event.prevent_default();
        let raw_values = [
            ("customer_id", customer_id.get()),
            ("address_id", address_id.get()),
            ("warehouse_id", warehouse_id.get()),
            ("product_id", product_id.get()),
            ("quantity", quantity.get()),
        ];
        let required_errors = raw_values
            .iter()
            .filter(|(_, value)| value.trim().is_empty())
            .map(|(field, _)| {
                let label = match *field {
                    "customer_id" => "ui-customer",
                    "address_id" => "ui-delivery-address",
                    "warehouse_id" => "ui-warehouses",
                    "product_id" => "ui-products",
                    _ => "ui-quantity",
                };
                (
                    (*field).to_owned(),
                    i18n.text_with_args(
                        "ui-field-required",
                        &[("field", i18n.text(label))],
                    ),
                )
            })
            .collect::<std::collections::HashMap<_, _>>();
        field_errors.set(required_errors.clone());
        if !required_errors.is_empty() {
            focus_invalid_request
                .update(|request| *request = request.wrapping_add(1));
            return;
        }
        let parsed = (
            customer_id.get().parse::<i64>(),
            warehouse_id.get().parse::<i64>(),
            address_id.get().parse::<i64>(),
            product_id.get().parse::<i64>(),
            quantity.get().parse::<i64>(),
        );
        let invalid_number = i18n.text("ui-order-ids-integers");
        for (key, result) in [
            ("customer_id", &parsed.0),
            ("warehouse_id", &parsed.1),
            ("address_id", &parsed.2),
            ("product_id", &parsed.3),
            ("quantity", &parsed.4),
        ] {
            if result.as_ref().map_or(true, |value| *value <= 0) {
                field_errors.update(|errors| {
                    errors.insert(key.to_owned(), invalid_number.clone());
                });
            }
        }
        if !field_errors.get().is_empty() {
            focus_invalid_request
                .update(|request| *request = request.wrapping_add(1));
            return;
        }
        let customer_id = parsed.0.expect("validated customer id");
        let warehouse_id = parsed.1.expect("validated warehouse id");
        let address_id = parsed.2.expect("validated delivery address id");
        let product_id = parsed.3.expect("validated product id");
        let quantity = parsed.4.expect("validated quantity");
        let payload = serde_json::json!({
            "customer_id": customer_id,
            "warehouse_id": warehouse_id,
            "address_id": address_id,
            "items": [
                {"product_id": product_id,
                    "quantity": quantity}
            ]
        }
        );
        let ticket = scope.get_value().begin();
        busy.set(true);
        let navigate_after_submit = navigate_submit.clone();
        spawn_local(async move {
            let result =
                api::post_validated::<_, Value>("/orders", &payload).await;
            if !ticket.is_current() {
                return;
            }
            busy.set(false);
            match result {
                Ok(order) => match order["id"].as_i64() {
                    Some(id) => navigate_after_submit(
                        &format!("/orders/{id}"),
                        Default::default(),
                    ),
                    None => crate::components::toast::notify_error(
                        i18n.text("ui-api-error"),
                    ),
                },
                Err(error) => {
                    let errors = error
                        .fields
                        .into_iter()
                        .map(|(field, message)| {
                            let field = field
                                .rsplit('.')
                                .next()
                                .unwrap_or(&field)
                                .to_owned();
                            (field, message)
                        })
                        .collect::<std::collections::HashMap<String, String>>();
                    let has_field_errors = !errors.is_empty();
                    field_errors.set(errors);
                    if has_field_errors {
                        focus_invalid_request.update(|request| {
                            *request = request.wrapping_add(1)
                        });
                    }
                }
            }
        });
    };

    view! {
      <section class=concat!(
        "overflow-y-auto p-4 mx-auto h-full max-h-full rounded-2xl border shadow-sm border-line bg-surface ",
        "max-[760px]:p-3",
      )>
        <header class="mb-6">
          <div class="mb-5">
            <BackButton on_click=back_to_list />
          </div>
          <h1 class="mb-1 text-2xl font-bold text-ink">{move || i18n.text("ui-create-draft-order")}</h1>
          <p class="m-0 text-sm text-muted">{move || i18n.text("ui-order-form-help")}</p>
        </header>
        <form id="draft-order-form" class="space-y-4" novalidate on:submit=submit>
          <FocusFirstInvalid container_id="draft-order-form" request=focus_invalid_request.read_only() />
          <ReferenceSelectInput
            disabled=Signal::derive(move || busy.get())
            label="ui-customer"
            path=Signal::derive(|| { "/customers?status=active&page=1&per_page=100".to_owned() })
            value=customer_id
            display_field="full_name"
            secondary_field="email"
            placeholder="ui-select-customer"
            error=Signal::derive(move || { field_errors.get().get("customer_id").cloned().unwrap_or_default() })
          />
          <ReferenceSelectInput
            disabled=Signal::derive(move || busy.get())
            label="ui-delivery-address"
            path=Signal::derive(move || {
              let customer = customer_id.get();
              if positive_id(&customer) {
                format!("/customers/{customer}/addresses?page=1&per_page=100")
              } else {
                String::new()
              }
            })
            value=address_id
            display_field="address_line"
            secondary_field="city"
            placeholder="ui-select-address"
            error=Signal::derive(move || { field_errors.get().get("address_id").cloned().unwrap_or_default() })
          />
          <ReferenceSelectInput
            disabled=Signal::derive(move || busy.get())
            label="ui-warehouses"
            path=Signal::derive(|| { "/warehouses?status=active&page=1&per_page=100".to_owned() })
            value=warehouse_id
            display_field="name"
            secondary_field="code"
            placeholder="ui-select-record"
            error=Signal::derive(move || { field_errors.get().get("warehouse_id").cloned().unwrap_or_default() })
          />
          <ReferenceSelectInput
            disabled=Signal::derive(move || busy.get())
            label="ui-products"
            path=Signal::derive(|| { "/products?status=active&page=1&per_page=100".to_owned() })
            value=product_id
            display_field="name"
            secondary_field="sku"
            placeholder="ui-select-record"
            error=Signal::derive(move || { field_errors.get().get("product_id").cloned().unwrap_or_default() })
          />
          <TextInput
            label="ui-quantity"
            value=quantity
            kind="number"
            required=true
            error=Signal::derive(move || { field_errors.get().get("quantity").cloned().unwrap_or_default() })
          />
          <button
            type="submit"
            class=concat!(
              "inline-flex gap-2 justify-center items-center py-3 px-4 w-full text-sm font-bold text-white ",
              "rounded-lg border cursor-pointer disabled:opacity-50 disabled:cursor-wait border-catalog-500 ",
              "bg-catalog-500 hover:bg-catalog-600",
            )
            disabled=busy
          >
            <ShoppingCart size=17 />
            {move || i18n.text("ui-create-draft-order")}
          </button>
        </form>
      </section>
    }
}
