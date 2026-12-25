//! Root shell composition: localization, theme, header, sidebar, and route outlet.

use crate::i18n::I18n;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::Router;

#[component]
pub fn app() -> impl IntoView {
    let i18n = I18n::new();
    provide_context(i18n);
    super::connection::provide_api_connection();
    let connection = expect_context::<super::connection::ApiConnection>();
    let versions = super::api_versions::provide_versions(connection);
    let offline = Memo::new(move |_| connection.offline());
    let recovered = RwSignal::new(false);
    Effect::new(move |was_offline: Option<bool>| {
        let offline = offline.get();
        if offline {
            recovered.set(false);
        } else if was_offline == Some(true) {
            recovered.set(true);
            if let Ok(timeout) = set_timeout_with_handle(
                move || {
                    recovered.try_set(false);
                },
                std::time::Duration::from_secs(4),
            ) {
                on_cleanup(move || timeout.clear());
            }
        }
        offline
    });
    let recovered = recovered.read_only();
    spawn_local(async move {
        i18n.initialize().await;
    });

    let i18n = expect_context::<I18n>();
    let dark_mode = RwSignal::new(load_dark_mode());
    let sidebar_collapsed = RwSignal::new(false);
    let mobile_sidebar_open = RwSignal::new(false);
    synchronize_document_theme(dark_mode, i18n);

    view! {
      <ApiOfflineNotice recovered app_ready=versions.ready.read_only() />
      <Show when=move || versions.ready.get()>
        <div class="fixed inset-x-0 top-0 pointer-events-none h-19 app-compact:h-17">
          <ApiOfflineBanner />
          <ApiRecoveryBanner recovered />
        </div>
      </Show>
      <Show
        when=move || i18n.is_ready() && versions.ready.get()
        fallback=move || {
          view! {
            <Show
              when=move || versions.error.get()
              fallback=move || {
                view! {
                  <main
                    class="grid place-items-center py-10 px-5 min-h-dvh bg-canvas text-ink"
                    role="status"
                    aria-live="polite"
                  >
                    <div class="flex gap-3 items-center text-sm font-semibold text-secondary">
                      <span class="rounded-full border-2 animate-spin size-4 border-line border-t-accent"></span>
                      <span>"Loading application… / Đang tải ứng dụng…"</span>
                    </div>
                  </main>
                }
              }
            >
              <crate::components::error_page::ErrorPage
                status=503
                title_key="ui-api-startup-title"
                description_key="ui-api-startup-message"
                action_key="ui-api-startup-retry"
                hint_key="ui-api-startup-auto-retry"
                retry=true
                on_retry=Callback::new(move |_| versions.retry())
                retrying=versions.checking.read_only()
              />
            </Show>
          }
        }
      >
        <Show
          when=move || i18n.has_source()
          fallback=move || {
            view! {
              <main class="grid gap-4 place-content-center p-6 min-h-screen bg-canvas text-ink" role="alert">
                <p>"Language files could not be loaded. / Không tải được ngôn ngữ."</p>
                <a class="underline" href="/">
                  "Reload / Tải lại"
                </a>
              </main>
            }
          }
        >
          <Router>
            <super::router::DocumentMetadata />
            <PageLayout>
              <crate::components::toast::ToastViewport />
              <div class="flex overflow-hidden flex-col font-sans h-dvh min-w-[320px] bg-canvas text-ink">
                <div class=move || {
                  if sidebar_collapsed.get() {
                    "grid min-h-0 min-w-0 flex-1 grid-rows-[auto_minmax(0,1fr)] grid-cols-[76px_minmax(0,1fr)] app-compact:grid-cols-1"
                  } else {
                    "grid min-h-0 min-w-0 flex-1 grid-rows-[auto_minmax(0,1fr)] grid-cols-[238px_minmax(0,1fr)] app-compact:grid-cols-1"
                  }
                }>
                  <super::sidebar::Sidebar collapsed=sidebar_collapsed mobile_open=mobile_sidebar_open />
                  <div class="relative shrink-0 app-wide:col-start-2">
                    <super::header::AppHeader dark_mode mobile_sidebar_open />
                    <ApiOfflineBanner />
                    <ApiRecoveryBanner recovered />
                    <Show when=move || i18n.boot_error().is_some()>
                      <p
                        class=concat!(
                          "py-2 px-3 mx-5 mt-3 text-sm rounded-lg border border-stock-warning-border bg-stock-warning-bg ",
                          "text-stock-warning-text",
                        )
                        role="status"
                      >
                        {move || i18n.text("ui-manifest-warning")}
                      </p>
                    </Show>
                  </div>
                  <main class="overflow-hidden p-4 pb-2 min-w-0 min-h-0 app-wide:col-start-2 app-compact:p-4">
                    <super::router::RouteOutlet />
                  </main>
                </div>
              </div>
            </PageLayout>
          </Router>
        </Show>
      </Show>
    }
}

#[component]
fn api_offline_notice(
    recovered: ReadSignal<bool>,
    app_ready: ReadSignal<bool>,
) -> impl IntoView {
    let connection = expect_context::<super::connection::ApiConnection>();
    let i18n = expect_context::<I18n>();
    let offline = move || i18n.is_ready() && connection.offline();
    let dim_layout = move || offline() && app_ready.get();

    view! {
      <div
        class=concat!(
          "fixed inset-0 pointer-events-none z-[100] bg-slate-950/35 motion-safe:transition-opacity ",
          "motion-safe:duration-1000 dark:bg-slate-950/55",
        )
        class=("opacity-100", dim_layout)
        class=("opacity-0", move || !dim_layout())
        aria-hidden="true"
      ></div>
      <div class="sr-only" role="status">
        {move || {
          if offline() {
            format!("{}. {}", i18n.text("ui-api-offline-title"), i18n.text("ui-api-offline-retry"))
          } else if recovered.get() && i18n.is_ready() {
            i18n.text("ui-api-recovered")
          } else {
            String::new()
          }
        }}
      </div>
    }
}

#[component]
fn api_offline_banner() -> impl IntoView {
    let connection = expect_context::<super::connection::ApiConnection>();
    let i18n = expect_context::<I18n>();
    let offline = move || i18n.is_ready() && connection.offline();

    view! {
      <div
        class=concat!(
          "flex overflow-hidden absolute inset-0 items-center px-4 border-b shadow-lg pointer-events-none z-[101] ",
          "border-amber-300/35 bg-linear-to-r from-rose-950/90 via-slate-950/90 to-rose-950/90 ",
          "motion-safe:transition-opacity motion-safe:duration-1000",
        )
        class=("opacity-100", offline)
        class=("opacity-0", move || !offline())
        aria-hidden="true"
      >
        <div
          class=concat!(
            "flex gap-3 items-center mx-auto w-fit motion-safe:transition-[translate] motion-safe:duration-[4200ms] ",
            "motion-safe:ease-in-out",
          )
          class=("motion-safe:translate-x-[100vw]", move || !offline())
        >
          <span class=concat!(
            "grid place-items-center text-amber-300 rounded-full ring-1 size-9 shrink-0 bg-amber-300/15 ",
            "ring-amber-300/30",
          )>
            <lucide_leptos::TriangleAlert size=18 />
          </span>
          <p class="flex flex-wrap gap-y-0.5 gap-x-3 items-baseline">
            <strong class="text-base font-extrabold text-amber-200">
              {move || i18n.is_ready().then(|| i18n.text("ui-api-offline-title"))}
            </strong>
            <span class="text-sm font-medium text-rose-100">
              {move || i18n.is_ready().then(|| i18n.text("ui-api-offline-retry"))}
            </span>
          </p>
        </div>
      </div>
    }
}

#[component]
fn api_recovery_banner(recovered: ReadSignal<bool>) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let visible = move || recovered.get() && i18n.is_ready();

    view! {
      <div
        class=concat!(
          "flex absolute inset-0 gap-3 justify-center items-center px-4 text-sm font-semibold text-emerald-50 ",
          "border-b shadow-lg pointer-events-none z-[102] border-emerald-300/35 bg-emerald-950/95 ",
          "motion-safe:transition-opacity motion-safe:duration-1000",
        )
        class=("opacity-100", visible)
        class=("opacity-0", move || !visible())
        aria-hidden="true"
      >
        <span class=concat!(
          "grid place-items-center text-emerald-200 rounded-full ring-1 size-9 shrink-0 bg-emerald-300/15 ",
          "ring-emerald-300/30",
        )>
          <lucide_leptos::CircleCheck size=18 />
        </span>
        <p>{move || i18n.is_ready().then(|| i18n.text("ui-api-recovered"))}</p>
      </div>
    }
}

#[component]
fn page_layout(children: ChildrenFn) -> impl IntoView {
    let pathname = leptos_router::hooks::use_location().pathname;

    view! {
      <Show
        when=move || cfg!(feature = "lab") && pathname.get().trim_end_matches('/') == "/source/file"
        fallback=move || children()
      >
        <main class="overflow-hidden min-w-0 h-dvh bg-[#0b1220] text-slate-100">
          <super::router::RouteOutlet />
        </main>
      </Show>
    }
}

fn synchronize_document_theme(dark_mode: RwSignal<bool>, i18n: I18n) {
    Effect::new(move |_| {
        let theme = if dark_mode.get() { "dark" } else { "light" };
        let locale = i18n.locale();
        if let Some(window) = web_sys::window() {
            if let Some(root) = window
                .document()
                .and_then(|document| document.document_element())
            {
                let _ = root.set_attribute("data-theme", theme);
                let _ = root.set_attribute("lang", &locale);
            }
            if let Ok(Some(storage)) = window.local_storage() {
                let _ = storage.set_item("catalog-theme", theme);
            }
        }
    });
}

fn load_dark_mode() -> bool {
    web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .and_then(|storage| storage.get_item("catalog-theme").ok().flatten())
        .is_some_and(|theme| theme == "dark")
}
