//! Dashboard landing page with API health and common resource shortcuts.

use super::sidebar::{AppIcon, app_icon};
use crate::i18n::I18n;
use leptos::prelude::*;
use lucide_leptos::{ArrowUpRight, RotateCw};

#[component]
pub(super) fn home_page(on_navigate: Callback<&'static str>) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let chart_error = RwSignal::new(String::new());
    let chart_loading = RwSignal::new(false);
    let chart_refresh = RwSignal::new(0_u64);

    let shortcuts = [
        (
            "products",
            "ui-products",
            "ui-manage-items",
            AppIcon::Package,
        ),
        (
            "categories",
            "ui-categories",
            "ui-organize-catalog",
            AppIcon::Categories,
        ),
        (
            "customers",
            "ui-customers",
            "ui-customer-profiles",
            AppIcon::Users,
        ),
        (
            "orders",
            "ui-orders",
            "ui-manage-orders",
            AppIcon::ShoppingCart,
        ),
    ];

    view! {
      <section class="flex overflow-hidden flex-col gap-4 mx-auto min-w-0 h-full min-h-0">
        <div class=concat!(
          "flex overflow-hidden gap-4 justify-between items-center py-8 min-w-0 text-white rounded-2xl min-h-[205px] ",
          "shrink-0 app-compact:px-6 app-compact:py-6 app-compact:min-h-[180px] ",
          "bg-[radial-gradient(circle_at_82%_22%,#5d8dca70,transparent_28%),linear-gradient(120deg,#1a3556,#234c7a)] ",
          "px-[clamp(22px,4vw,48px)]",
        )>
          <div class="min-w-0">
            <p class="mb-1.5 font-extrabold text-blue-200 uppercase text-[11px] tracking-[.14em]">
              {move || i18n.text("ui-home-eyebrow")}
            </p>
            <h2 class="mb-2.5 font-bold tracking-tight text-white text-[clamp(28px,4vw,38px)]">
              {move || i18n.text("ui-welcome")}
            </h2>
            <p class="mb-0 text-sm leading-relaxed text-blue-100 max-w-[530px]">
              {move || i18n.text("ui-home-description")}
            </p>
          </div>
          <div
            class=concat!(
              "grid overflow-hidden relative place-items-center text-7xl font-extrabold text-white border ",
              "transition-all ",
              "duration-500 ease-out hover:bg-gradient-to-br hover:scale-110 hover:rotate-0 group isolate mr-[4%] ",
              "size-[126px] shrink-0 aspect-square rotate-4 rounded-[32px] border-white/15 bg-white/10 ",
              "app-compact:mr-0 ",
              "app-compact:size-[76px] app-compact:rounded-[22px] app-compact:text-5xl hover:border-cyan-300/50 ",
              "hover:from-cyan-400/80 hover:via-indigo-500/80 hover:to-purple-500/80 ",
              "hover:shadow-[0_0_35px_rgba(99,102,241,0.45)]",
            )
            aria-hidden="true"
          >
            <span class=concat!(
              "relative z-10 leading-none text-transparent bg-clip-text bg-gradient-to-br from-white via-white ",
              "to-white ",
              "transition-all duration-500 ease-out group-hover:from-white group-hover:via-cyan-100 ",
              "group-hover:to-violet-200 group-hover:drop-shadow-[0_0_12px_rgba(255,255,255,0.65)]",
            )>R</span>

            <span class=concat!(
              "absolute inset-0 bg-gradient-to-r from-transparent to-transparent transition-transform duration-700 ",
              "ease-in-out -translate-x-full pointer-events-none group-hover:translate-x-full via-white/30",
            )></span>
          </div>
        </div>
        <div class="overflow-y-auto flex-1 p-1 min-w-0 min-h-0">
          <super::overview_charts::OverviewCharts
            error=chart_error
            loading=chart_loading
            refresh=chart_refresh.read_only()
          />
          <div class="my-4">
            <p class="mb-1.5 font-extrabold text-blue-500 uppercase text-[11px] tracking-[.14em]">
              {move || i18n.text("ui-quick-access")}
            </p>
            <h3 class="m-0 text-xl font-bold text-ink">{move || i18n.text("ui-jump-back-in")}</h3>
          </div>
          <div class="grid grid-cols-2 gap-3.5 app-compact:grid-cols-1">
            {shortcuts
              .into_iter()
              .map(|(key, title, description, icon)| {
                view! {
                  <button
                    class=concat!(
                      "flex relative gap-3 items-start p-3 min-w-0 text-left rounded-xl border transition ",
                      "duration-150 ",
                      "hover:shadow-md hover:-translate-y-0.5 active:translate-y-px group min-h-20 overflow-clip ",
                      "border-line ",
                      "bg-surface hover:border-accent hover:bg-accent-soft focus-visible:border-accent ",
                      "focus-visible:bg-accent-soft",
                    )
                    on:click=move |_| on_navigate.run(key)
                  >
                    <span
                      class=concat!(
                        "grid place-items-center rounded-xl size-[42px] shrink-0 bg-accent-soft text-accent ",
                        "[&_svg]:size-5",
                      )
                      aria-hidden="true"
                    >
                      {app_icon(icon)}
                    </span>
                    <span class=concat!(
                      "flex-1 pr-6 min-w-0 duration-200 ease-out origin-left scale-100 group-hover:scale-105 ",
                      "transition-[scale] motion-reduce:transition-none group-focus-visible:scale-105",
                    )>
                      <span class=concat!(
                        "block text-sm font-bold leading-5 transition-colors duration-200 group-hover:font-extrabold ",
                        "text-ink ",
                        "motion-reduce:transition-none group-hover:text-accent group-focus-visible:font-extrabold ",
                        "group-focus-visible:text-accent",
                      )>{move || i18n.text(title)}</span>
                      <span class=concat!(
                        "block mt-1 text-xs leading-relaxed transition-colors duration-200 group-hover:font-bold ",
                        "text-muted ",
                        "motion-reduce:transition-none group-hover:text-ink group-focus-visible:font-bold ",
                        "group-focus-visible:text-ink",
                      )>{move || i18n.text(description)}</span>
                    </span>
                    <span
                      class=concat!(
                        "absolute top-4 right-4 duration-200 ease-out scale-100 group-hover:scale-125 ",
                        "group-hover:rotate-0 ",
                        "rotate-55 text-muted transition-[color,rotate,scale] motion-reduce:transition-none ",
                        "group-hover:text-accent group-focus-visible:scale-125 group-focus-visible:rotate-0 ",
                        "group-focus-visible:text-accent",
                      )
                      aria-hidden="true"
                    >
                      <ArrowUpRight size=16 />
                    </span>
                  </button>
                }
              })
              .collect_view()}
          </div>
        </div>
        <Show when=move || !chart_error.get().is_empty()>
          <div class="flex justify-center py-3 shrink-0" role="alert" aria-live="polite">
            <div class=concat!(
              "flex gap-3 justify-center items-center py-2 px-3 text-sm rounded-lg border border-line ",
              "bg-surface-muted text-secondary",
            )>
              <span>{move || i18n.error_text(&chart_error.get())}</span>
              <button
                type="button"
                class=concat!(
                  "inline-flex gap-1.5 items-center py-1.5 px-2.5 font-semibold rounded-md border shrink-0 ",
                  "border-line bg-surface text-accent hover:bg-accent-soft",
                )
                disabled=chart_loading
                on:click=move |_| chart_refresh.update(|value| *value = value.wrapping_add(1))
              >
                <RotateCw size=14 />
                {move || i18n.text("ui-retry")}
              </button>
            </div>
          </div>
        </Show>
      </section>
    }
}
