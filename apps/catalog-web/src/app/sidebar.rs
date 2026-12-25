//! Sidebar navigation and reusable navigation icon/button components.

use crate::api;
use crate::i18n::I18n;
use crate::pages::crud::routes::is_navigation_active;
use leptos::prelude::*;
use leptos_router::hooks::{use_location, use_navigate};
#[cfg(feature = "lab")]
use lucide_leptos::{Activity, CodeXml};
use lucide_leptos::{
    Boxes, FolderTree, House, Package, PanelLeftClose, PanelLeftOpen,
    ShoppingCart, Store, Tag, Users, Warehouse,
};
use wasm_bindgen::JsCast;

#[component]
pub(crate) fn sidebar(
    collapsed: RwSignal<bool>,
    mobile_open: RwSignal<bool>,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let connection = expect_context::<super::connection::ApiConnection>();
    let connection_label = move || connection.label(i18n);
    let tooltip = SidebarTooltip {
        label: RwSignal::new(None),
        top: RwSignal::new(0.0_f64),
    };
    provide_context(tooltip);
    #[cfg(feature="lab")]
    let lab_links=view! {
      <NavButton collapsed mobile_open href="/source" label="ui-rust-source" icon=AppIcon::Code />
      <NavButton collapsed mobile_open href="/performance" label="ui-performance" icon=AppIcon::Activity />
    }.into_any();
    #[cfg(not(feature = "lab"))]
    let lab_links = ().into_any();
    view! {
      <Show when=move || mobile_open.get()>
        <button
          class="fixed inset-x-0 bottom-0 z-20 cursor-pointer top-[68px] bg-black/45 app-wide:hidden"
          type="button"
          aria-label=move || i18n.text("ui-close-navigation")
          on:click=move |_| mobile_open.set(false)
        ></button>
      </Show>
      <aside class=move || {
        if mobile_open.get() {
          "fixed left-0 top-[68px] z-30 flex h-[calc(100dvh-68px)] w-72 flex-col gap-1 \
            border-r border-line bg-sidebar shadow-2xl \
            transition-transform duration-200 translate-x-0 app-wide:sticky app-wide:top-0 \
            app-wide:h-full app-wide:min-h-0 app-wide:w-auto app-wide:row-span-2 app-wide:shadow-none"
        } else {
          "fixed left-0 top-[68px] z-30 flex h-[calc(100dvh-68px)] w-72 -translate-x-full flex-col \
            gap-1 border-r border-line bg-sidebar shadow-2xl \
            transition-transform duration-200 app-wide:sticky app-wide:top-0 \
            app-wide:h-full app-wide:min-h-0 app-wide:w-auto app-wide:row-span-2 app-wide:translate-x-0 \
            app-wide:shadow-none"
        }
      }>
        <nav
          id="catalog-sidebar"
          class="flex overflow-y-auto flex-col flex-1 gap-1 min-h-0"
          aria-label=move || i18n.text("ui-sidebar-label")
        >
          <div
            class="flex gap-2 justify-between items-center px-2 min-h-[75px]"
            class=("app-wide:justify-center", move || collapsed.get())
          >
            <div class="flex gap-2.5 items-center min-w-0" class=("app-wide:hidden", move || collapsed.get())>
              <span
                class=concat!(
                  "grid place-items-center text-white bg-gradient-to-br rounded-xl shadow-md size-9 shrink-0 ",
                  "from-catalog-500 to-catalog-700 shadow-catalog-500/20",
                )
                aria-hidden="true"
              >
                <Boxes size=20 />
              </span>
              <span class="text-sm font-extrabold tracking-tight truncate text-ink">
                {move || i18n.text("ui-app-name")}
              </span>
            </div>
            <button
              class=concat!(
                "grid place-items-center rounded-lg border transition-colors cursor-pointer size-9 shrink-0 border-line ",
                "bg-surface text-secondary app-compact:hidden hover:bg-surface-muted hover:text-ink ",
                "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent",
              )
              type="button"
              aria-label=move || {
                i18n.text(if collapsed.get() { "ui-expand-sidebar" } else { "ui-collapse-sidebar" })
              }
              aria-expanded=move || (!collapsed.get()).to_string()
              title=move || { i18n.text(if collapsed.get() { "ui-expand-sidebar" } else { "ui-collapse-sidebar" }) }
              on:click=move |_| { collapsed.update(|is_collapsed| *is_collapsed = !*is_collapsed) }
            >
              {move || {
                if collapsed.get() {
                  view! { <PanelLeftOpen size=18 /> }.into_any()
                } else {
                  view! { <PanelLeftClose size=18 /> }.into_any()
                }
              }}
            </button>
          </div>
          <div class="border-b divide border-line"></div>
          <div class="flex-col px-2">
            <SidebarSection collapsed label="ui-workspace" />
            <NavButton collapsed mobile_open href="/" label="ui-overview" icon=AppIcon::House />
            {lab_links}
            <SidebarSection collapsed label="ui-commerce-data" />
            <NavButton collapsed mobile_open href="/products" label="ui-products" icon=AppIcon::Package />
            <NavButton collapsed mobile_open href="/categories" label="ui-categories" icon=AppIcon::Categories />
            <NavButton collapsed mobile_open href="/brands" label="ui-brands" icon=AppIcon::Store />
            <NavButton collapsed mobile_open href="/tags" label="ui-tags" icon=AppIcon::Tag />
            <SidebarSection collapsed label="ui-customers-sales" />
            <NavButton collapsed mobile_open href="/customers" label="ui-customers" icon=AppIcon::Users />
            <NavButton collapsed mobile_open href="/orders" label="ui-orders" icon=AppIcon::ShoppingCart />
            <SidebarSection collapsed label="ui-operations" />
            <NavButton collapsed mobile_open href="/warehouses" label="ui-warehouses" icon=AppIcon::Warehouse />
            <NavButton collapsed mobile_open href="/inventory" label="ui-inventory" icon=AppIcon::Boxes />
            <div
              class=concat!(
                "grid gap-y-1 gap-x-2 items-center py-3 px-2 mt-auto border-t grid-cols-[10px_1fr] border-line ",
                "text-[11px] text-muted app-compact:hidden",
              )
              class:hidden=move || collapsed.get()
            >
              <span
                role="status"
                aria-label=connection_label
                title=connection_label
                class="rounded-full size-2 shadow-[0_0_0_3px_color-mix(in_srgb,currentColor_15%,transparent)]"
                class:motion-safe:animate-pulse=move || connection.checking()
                style:background-color=move || connection.color()
                style:color=move || connection.color()
              >
                <span class="sr-only">{connection_label}</span>
              </span>
              <span>{move || i18n.text("ui-api-endpoint")}</span>
              <code class="col-start-2 break-all text-[10px] text-muted">{api::API_BASE_URL}</code>
            </div>
          </div>
        </nav>
      </aside>
      <Show when=move || {
        collapsed.get() && tooltip.label.get().is_some()
      }>
        {move || {
          tooltip
            .label
            .get()
            .map(|label| {
              view! {
                <div
                  class=concat!(
                    "fixed py-2 px-3 text-xs font-semibold text-white whitespace-nowrap rounded-lg border shadow-xl ",
                    "opacity-95 ",
                    "-translate-y-1/2 pointer-events-none left-[84px] z-[70] max-w-60 border-slate-700 bg-slate-900 ",
                    "app-compact:hidden",
                  )
                  style:top=move || format!("{}px", tooltip.top.get())
                  role="tooltip"
                >
                  {move || i18n.text(label)}
                </div>
              }
            })
        }}
      </Show>
    }
}

#[component]
fn sidebar_section(
    collapsed: RwSignal<bool>,
    label: &'static str,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    view! {
      <div
        class="flex gap-2 items-center px-2.5 mt-3 mb-1"
        class=("app-wide:hidden", move || collapsed.get())
        aria-hidden="true"
      >
        <svg
          xmlns="http://www.w3.org/2000/svg"
          width="16"
          height="16"
          viewBox="0 0 24 24"
          fill="none"
          stroke="#356FC0"
          stroke-width="1.5"
          stroke-linecap="round"
          stroke-linejoin="round"
          class="lucide lucide-layout-list preview-icon"
        >
          <rect width="7" height="7" x="3" y="3" rx="1" />
          <rect width="7" height="7" x="3" y="14" rx="1" />
          <path d="M14 4h7" />
          <path d="M14 9h7" />
          <path d="M14 15h7" />
          <path d="M14 20h7" />
        </svg>
        <span class="font-black uppercase text-[10px] tracking-[.14em] text-accent">{move || i18n.text(label)}</span>
        <span class="flex-1 h-px min-w-3 bg-line/80"></span>
      </div>
    }
}

#[derive(Clone, Copy)]
struct SidebarTooltip {
    label: RwSignal<Option<&'static str>>,
    top: RwSignal<f64>,
}

#[derive(Clone, Copy)]
pub(super) enum AppIcon {
    House,
    #[cfg(feature = "lab")]
    Code,
    Package,
    Categories,
    Store,
    Tag,
    Users,
    ShoppingCart,
    Warehouse,
    Boxes,
    #[cfg(feature = "lab")]
    Activity,
}

pub(super) fn app_icon(icon: AppIcon) -> AnyView {
    match icon {
        AppIcon::House => view! { <House size=24 /> }.into_any(),
        #[cfg(feature = "lab")]
        AppIcon::Code => view! { <CodeXml size=24 /> }.into_any(),
        AppIcon::Package => view! { <Package size=24 /> }.into_any(),
        AppIcon::Categories => view! { <FolderTree size=24 /> }.into_any(),
        AppIcon::Store => view! { <Store size=24 /> }.into_any(),
        AppIcon::Tag => view! { <Tag size=24 /> }.into_any(),
        AppIcon::Users => view! { <Users size=24 /> }.into_any(),
        AppIcon::ShoppingCart => view! { <ShoppingCart size=24 /> }.into_any(),
        AppIcon::Warehouse => view! { <Warehouse size=24 /> }.into_any(),
        AppIcon::Boxes => view! { <Boxes size=24 /> }.into_any(),
        #[cfg(feature = "lab")]
        AppIcon::Activity => view! { <Activity size=24 /> }.into_any(),
    }
}

#[component]
fn nav_button(
    collapsed: RwSignal<bool>,
    mobile_open: RwSignal<bool>,
    href: &'static str,
    label: &'static str,
    icon: AppIcon,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let tooltip = expect_context::<SidebarTooltip>();
    let pathname = use_location().pathname;
    let navigate = use_navigate();
    view! {
      <a
        href=href
        class=concat!(
          "flex gap-3 items-center py-2 px-3 font-semibold text-left rounded-lg transition-colors cursor-pointer ",
          "group min-h-[42px] text-[13px] text-secondary app-compact:min-h-[38px] app-compact:shrink-0 ",
          "app-compact:gap-2 app-compact:px-2.5 app-compact:py-2 app-compact:text-xs ",
          "aria-[current=page]:bg-accent-soft aria-[current=page]:text-accent ",
          "aria-[current=page]:shadow-[inset_3px_0_var(--accent)] app-compact:aria-[current=page]:shadow-none ",
          "[&[aria-current=page]>span]:text-accent hover:bg-surface-muted hover:text-ink",
        )
        class=("app-wide:justify-center", move || collapsed.get())
        class=("app-wide:px-0", move || collapsed.get())
        aria-current=move || {
          let current = pathname.get();
          is_navigation_active(href, &current).then_some("page")
        }
        aria-label=move || i18n.text(label)
        on:mouseenter=move |event: web_sys::MouseEvent| {
          if collapsed.get() && let Some(top) = sidebar_tooltip_top(&event) {
            tooltip.top.set(top);
            tooltip.label.set(Some(label));
          }
        }
        on:mouseleave=move |_| tooltip.label.set(None)
        on:focus=move |event: web_sys::FocusEvent| {
          if collapsed.get() && let Some(top) = sidebar_tooltip_top(&event) {
            tooltip.top.set(top);
            tooltip.label.set(Some(label));
          }
        }
        on:blur=move |_| tooltip.label.set(None)
        on:click=move |event| {
          event.prevent_default();
          tooltip.label.set(None);
          navigate(href, Default::default());
          mobile_open.set(false);
        }
      >
        <span
          class="grid place-items-center w-4 text-muted [&_svg]:size-4 app-wide:[&_svg]:size-5"
          class=("app-wide:w-5", move || !collapsed.get())
          class=("app-wide:size-9", move || collapsed.get())
          aria-hidden="true"
        >
          {app_icon(icon)}
        </span>
        <span class=("app-wide:hidden", move || collapsed.get())>{move || i18n.text(label)}</span>
      </a>
    }
}

fn sidebar_tooltip_top(event: &web_sys::Event) -> Option<f64> {
    let item = event
        .current_target()?
        .dyn_into::<web_sys::Element>()
        .ok()?;
    let rect = item.get_bounding_client_rect();
    Some(rect.top() + rect.height() / 2.0)
}
