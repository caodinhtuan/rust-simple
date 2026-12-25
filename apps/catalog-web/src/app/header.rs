//! Top application header: brand, API endpoint, theme, and language controls.

use crate::api;
use crate::components::autocomplete_select::AutocompleteSelect;
use crate::i18n::I18n;
use leptos::leptos_dom::helpers::window_event_listener;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;
use lucide_leptos::{CircleX, Menu, MoonStar, Sun};

#[component]
pub(crate) fn app_header(
    dark_mode: RwSignal<bool>,
    mobile_sidebar_open: RwSignal<bool>,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let connection = expect_context::<super::connection::ApiConnection>();
    let language_options = Signal::derive(move || {
        i18n.locales()
            .into_iter()
            .map(|locale| (locale.id, locale.native_name))
            .collect()
    });
    let language_change = Callback::new(move |locale| {
        spawn_local(async move {
            if let Err(error) = i18n.select_locale(locale).await {
                web_sys::console::error_1(&error.into());
            }
        });
    });
    let viewport_width = RwSignal::new(0.0);

    let _resize_listener =
        window_event_listener(leptos::ev::resize, move |_| {
            viewport_width.set(
                window()
                    .inner_width()
                    .ok()
                    .and_then(|width| width.as_f64())
                    .unwrap_or(0.0),
            );
        });

    Effect::new(move |_| {
        viewport_width.set(
            window()
                .inner_width()
                .ok()
                .and_then(|width| width.as_f64())
                .unwrap_or(0.0),
        );
    });
    view! {
      <header class=concat!(
        "flex sticky top-0 z-10 gap-4 justify-between items-center py-3.5 px-7 text-white border-b ",
        "max-[1100px]:flex-wrap shrink-0 min-h-[76px] border-white/10 bg-catalog-950 app-compact:min-h-[68px] ",
        "app-compact:px-4 app-compact:py-3",
      )>
        <div class="flex gap-3 items-center min-w-0">
          <button
            class=concat!(
              "grid place-items-center text-white rounded-lg border transition cursor-pointer ",
              "size-10 border-white/20 bg-white/10 app-wide:hidden hover:bg-white/20",
            )
            type="button"
            aria-label=move || {
              i18n.text(if mobile_sidebar_open.get() { "ui-close-navigation" } else { "ui-open-navigation" })
            }
            aria-controls="catalog-sidebar"
            aria-expanded=move || mobile_sidebar_open.get().to_string()
            on:click=move |_| mobile_sidebar_open.update(|open| *open = !*open)
          >
            {move || {
              if mobile_sidebar_open.get() {
                view! { <CircleX size=20 /> }.into_any()
              } else {
                view! { <Menu size=20 /> }.into_any()
              }
            }}
          </button>
          <A
            href="/"
            attr:class="group flex items-center gap-3 rounded-lg text-white no-underline \
            hover:text-white focus-visible:outline-2 focus-visible:outline-offset-4 \
            focus-visible:outline-blue-300"
          >
            <div
              class=concat!(
                "grid place-items-center text-2xl font-extrabold text-white bg-gradient-to-br ",
                "from-blue-400 to-blue-800 rounded-xl transition group-hover:scale-105 ",
                "size-[42px] aspect-square shrink-0",
              )
              aria-hidden="true"
            >
              "R"
            </div>
            <div class="app-compact:hidden">
              <p class="mb-1.5 font-extrabold text-blue-300 uppercase text-[11px] tracking-[.14em]">
                {move || i18n.text("ui-workspace-label")}
              </p>
              <h1 class="mb-0 text-xl font-bold tracking-tight">{move || i18n.text("ui-app-name")}</h1>
            </div>
          </A>
        </div>
        <div class="flex gap-4 items-center app-compact:gap-2">
          <a
            href=crate::api_url::swagger_url()
            target="_blank"
            rel="noopener noreferrer"
            title=move || connection.label(i18n)
            class=move || {
              let visibility = if viewport_width.get() < 1090.0 { "hidden" } else { "" };
              format!(
                "flex gap-2 items-center py-1.5 px-2.5 text-xs no-underline rounded-full border \
            transition-colors cursor-pointer hover:text-white border-white/20 \
            app-compact:hidden text-slate-100 hover:bg-white/10 \
            focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-blue-300 \
            {visibility}",
              )
            }
          >
            <svg class="size-5 shrink-0" viewBox="0 0 24 24" aria-hidden="true" focusable="false">
              <circle cx="12" cy="12" r="12" fill=move || connection.color() />
              <path
                d="M9 6H8c-1 0-1.5.7-1.5 1.5v2.8c0 .9-.5 1.7-1.5 1.7 1 0 1.5.8 1.5 1.7v2.8c0 .8.5 \
                1.5 1.5 1.5h1M15 6h1c1 0 1.5.7 1.5 1.5v2.8c0 .9.5 1.7 1.5 1.7-1 0-1.5.8-1.5 \
                1.7v2.8c0 .8-.5 1.5-1.5 1.5h-1"
                fill="none"
                stroke="#173647"
                stroke-width="1.5"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
              <g fill="#173647">
                <circle cx="12" cy="9" r=".8" />
                <circle cx="12" cy="12" r=".8" />
                <circle cx="12" cy="15" r=".8" />
              </g>
            </svg>
            "REST API: "
            <span
              data-testid="api-base-url"
              class="font-mono text-xs font-bold max-w-[250px] truncate text-slate-300 app-compact:hidden"
              title=api::API_BASE_URL
            >
              {api::API_BASE_URL}
            </span>
          </a>
          <button
            class=concat!(
              "inline-flex gap-2 items-center py-2 px-3 text-xs font-bold rounded-lg border shadow-sm transition ",
              "hover:shadow-md focus-visible:ring-2 active:scale-95 border-white/20 bg-white/10 text-slate-50 ",
              "hover:bg-white/20 focus-visible:ring-white/60",
            )
            type="button"
            aria-label=move || { i18n.text(if dark_mode.get() { "ui-theme-to-light" } else { "ui-theme-to-dark" }) }
            aria-pressed=move || dark_mode.get().to_string()
            on:click=move |_| dark_mode.update(|enabled| *enabled = !*enabled)
          >
            {move || {
              if dark_mode.get() {
                view! {
                  <span class="text-white">
                    <Sun size=16 />
                  </span>
                }
                  .into_any()
              } else {
                view! {
                  <span class="text-white">
                    <MoonStar size=16 />
                  </span>
                }
                  .into_any()
              }
            }}
            <span class="app-compact:hidden">
              {move || { i18n.text(if dark_mode.get() { "ui-theme-light" } else { "ui-theme-dark" }) }}
            </span>
          </button>
          <Show when=move || i18n.switch_failed()>
            <span class="text-xs text-amber-200 max-w-52" role="alert">
              {move || i18n.text("ui-locale-switch-failed")}
            </span>
          </Show>
          <label class=concat!(
            "flex gap-2 items-center text-xs text-white whitespace-nowrap shrink-0 [&>div]:w-29 [&>div>span]:right-6 ",
            "app-compact:[&>div]:w-20 [&_input]:!border-white/20 [&_input]:!bg-white/10 [&_input]:!px-2 ",
            "[&_input]:!text-white [&_input]:placeholder:!text-slate-300 [&_input]:!text-xs",
          )>
            <span class="app-compact:sr-only">{move || i18n.text("ui-language-label")}</span>
            <AutocompleteSelect
              label=Signal::derive(move || i18n.text("ui-language-label"))
              options=language_options
              selected=Signal::derive(move || i18n.locale())
              on_change=language_change
              placeholder=Signal::derive(move || i18n.text("ui-language-label"))
              required=true
              disabled=Signal::derive(|| false)
            />
          </label>
        </div>
      </header>
    }
}
