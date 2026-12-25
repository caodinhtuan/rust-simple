use crate::i18n::I18n;
use leptos::prelude::*;
use lucide_leptos::{Check, ChevronDown, ChevronUp};
use wasm_bindgen::JsCast;

/// Searchable single-select shared by forms, filters, and relationship pickers.
#[component]
pub(crate) fn autocomplete_select(
    options: Signal<Vec<(String, String)>>,
    selected: Signal<String>,
    on_change: Callback<String>,
    placeholder: Signal<String>,
    label: Signal<String>,
    required: bool,
    disabled: Signal<bool>,
    #[prop(optional)] input_ref: NodeRef<leptos::html::Input>,
    #[prop(optional)] invalid: Option<Signal<bool>>,
    #[prop(optional)] open_upward: bool,
    #[prop(optional)] remote: bool,
    #[prop(optional)] loading: Option<Signal<bool>>,
    #[prop(optional)] failed: Option<Signal<bool>>,
    #[prop(optional)] on_search: Option<Callback<String>>,
    #[prop(optional)] children: Option<ChildrenFn>,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let open = RwSignal::new(false);
    let search = RwSignal::new(String::new());
    let active = RwSignal::new(usize::MAX);
    let open_options = move || {
        if disabled.get_untracked() || open.get_untracked() {
            return;
        }
        search.set(String::new());
        active.set(usize::MAX);
        open.set(true);
        if let Some(callback) = on_search {
            callback.run(String::new());
        }
    };
    Effect::new(move |_| {
        options.track();
        search.track();
        active.set(usize::MAX);
    });
    let selected_label = move || {
        let selected_id = selected.get();
        options
            .get()
            .into_iter()
            .find(|(id, _)| *id == selected_id)
            .map(|(_, label)| label)
            .unwrap_or_default()
    };
    let input_value = move || {
        if open.get() { search.get() } else { selected_label() }
    };

    let list_id = StoredValue::new(format!(
        "select-{}",
        js_sys::Math::random().to_string().replace('.', "")
    ));
    Effect::new(move |_| {
        let index = active.get();
        if !open.get() || index == usize::MAX {
            return;
        }
        let Some(document) = web_sys::window().and_then(|w| w.document())
        else {
            return;
        };
        let Some(option) = document
            .get_element_by_id(&format!("{}-{index}", list_id.get_value()))
        else {
            return;
        };
        let Some(list) = option.parent_element() else {
            return;
        };
        let option_rect = option.get_bounding_client_rect();
        let list_rect = list.get_bounding_client_rect();
        let delta = if option_rect.top() < list_rect.top() {
            option_rect.top() - list_rect.top()
        } else if option_rect.bottom() > list_rect.bottom() {
            option_rect.bottom() - list_rect.bottom()
        } else {
            0.0
        };
        list.set_scroll_top(list.scroll_top() + delta.round() as i32);
    });
    view! {
      <div
        class="relative w-full"
        on:focusout=move |event: web_sys::FocusEvent| {
          let inside = event.current_target().and_then(|target| target.dyn_into::<web_sys::Node>().ok());
          let next = event.related_target().and_then(|target| target.dyn_into::<web_sys::Node>().ok());
          if !inside.is_some_and(|node| node.contains(next.as_ref())) {
            open.set(false);
          }
        }
        on:keydown=move |event: web_sys::KeyboardEvent| {
          if event.key() == "Escape" && open.get() {
            event.prevent_default();
            event.stop_propagation();
            if let Some(input) = input_ref.get() {
              let _ = input.focus();
            }
            open.set(false);
          }
        }
      >
        <input
          node_ref=input_ref
          class=concat!(
            "py-2.5 px-3 pr-9 w-full text-sm rounded-lg border cursor-pointer focus:ring-2 focus:outline-none ",
            "disabled:opacity-60 disabled:cursor-not-allowed border-input-border bg-input text-ink ",
            "placeholder:text-muted focus:border-catalog-500 focus:ring-catalog-500/20",
          )
          class:border-red-400=move || invalid.is_some_and(|invalid| invalid.get())
          class:ring-1=move || invalid.is_some_and(|invalid| invalid.get())
          class:ring-red-300=move || invalid.is_some_and(|invalid| invalid.get())
          aria-invalid=move || invalid.is_some_and(|invalid| invalid.get()).to_string()
          type="search"
          role="combobox"
          aria-autocomplete="list"
          aria-label=move || label.get()
          aria-busy=move || loading.is_some_and(|value| value.get()).to_string()
          aria-expanded=move || open.get().to_string()
          aria-haspopup="listbox"
          aria-controls=move || list_id.get_value()
          aria-activedescendant=move || {
            (open.get() && active.get() != usize::MAX).then(|| format!("{}-{}", list_id.get_value(), active.get()))
          }
          prop:value=input_value
          placeholder=move || placeholder.get()
          required=required
          disabled=move || disabled.get()
          on:focus=move |_| open_options()
          // Selecting an option keeps focus on this input. A subsequent
          // click must reopen it even though no new focus event fires.
          on:click=move |_| open_options()
          on:input=move |event| {
            let query = event_target_value(&event);
            let clear_selection = !selected.with(String::is_empty) || invalid.is_some_and(|invalid| invalid.get());
            search.set(query.clone());
            active.set(usize::MAX);
            if let Some(callback) = on_search {
              callback.run(query);
            }
            if clear_selection {
              on_change.run(String::new());
            }
            open.set(true);
          }
          on:keydown=move |event: web_sys::KeyboardEvent| {
            if event.key() == "ArrowDown" || event.key() == "ArrowUp" {
              event.prevent_default();
              open.set(true);
              let query = search.get().trim().to_lowercase();
              let count = options
                .with(|items| {
                  items.iter().filter(|(_, label)| { remote || label.to_lowercase().contains(&query) }).count()
                });
              if count == 0 {
                active.set(usize::MAX);
                return;
              }
              active
                .update(|index| {
                  *index = if event.key() == "ArrowDown" {
                    if *index == usize::MAX { 0 } else { (*index + 1).min(count - 1) }
                  } else if *index == usize::MAX {
                    count - 1
                  } else {
                    index.saturating_sub(1)
                  };
                });
            } else if event.key() == "Enter" && open.get() {
              event.prevent_default();
              let query = search.get().trim().to_lowercase();
              if let Some((id, _)) = options
                .get()
                .into_iter()
                .filter(|(_, label)| remote || label.to_lowercase().contains(&query))
                .nth(if active.get() == usize::MAX { 0 } else { active.get() })
              {
                on_change.run(id);
                search.set(String::new());
                open.set(false);
              }
            }
          }
        />
        <span
          class="absolute right-3 top-1/2 -translate-y-1/2 text-muted"
          class:cursor-pointer=move || !disabled.get()
          class:cursor-not-allowed=move || disabled.get()
          aria-hidden="true"
          on:mousedown=|event| event.prevent_default()
          on:click=move |_| {
            if disabled.get() {
              return;
            }
            if open.get() {
              open.set(false);
            } else {
              open_options();
              if let Some(input) = input_ref.get() {
                let _ = input.focus();
              }
            }
          }
        >
          {move || {
            if open.get() {
              view! { <ChevronUp size=16 /> }.into_any()
            } else {
              view! { <ChevronDown size=16 /> }.into_any()
            }
          }}
        </span>
        <Show when=move || open.get() && !disabled.get()>
          <div class=if open_upward {
            "absolute bottom-full z-30 mb-1 w-full rounded-xl border border-line bg-surface p-1 shadow-xl"
          } else {
            "absolute top-full z-30 mt-1 w-full rounded-xl border border-line bg-surface p-1 shadow-xl"
          }>
            <div
              role="listbox"
              tabindex="-1"
              aria-label=move || label.get()
              id=move || list_id.get_value()
              class="overflow-y-auto max-h-60"
            >
              {move || {
                let query = search.get().trim().to_lowercase();
                let matches = options
                  .get()
                  .into_iter()
                  .filter(|(_, label)| { remote || label.to_lowercase().contains(&query) })
                  .collect::<Vec<_>>();
                if matches.is_empty()
                  && (loading.is_some_and(|value| value.get()) || failed.is_some_and(|value| value.get()))
                {
                  ().into_any()
                } else if matches.is_empty() {
                  view! {
                    <p role="status" class="py-2 px-3 text-sm text-muted">
                      {i18n.text("ui-no-matching-records")}
                    </p>
                  }
                    .into_any()
                } else {
                  matches
                    .into_iter()
                    .enumerate()
                    .map(|(index, (id, label))| {
                      let is_selected = selected.get() == id;
                      view! {
                        <button
                          type="button"
                          role="option"
                          tabindex="-1"
                          id=format!("{}-{index}", list_id.get_value())
                          aria-selected=move || {
                            (if active.get() == usize::MAX { is_selected } else { active.get() == index }).to_string()
                          }
                          class:bg-accent-soft=move || active.get() == index
                          class=concat!(
                            "flex justify-between items-center py-2 px-3 w-full text-sm text-left rounded-lg ",
                            "cursor-pointer text-ink aria-selected:bg-accent-soft aria-selected:text-accent ",
                            "hover:bg-surface-muted",
                          )
                          on:mousedown=|event| event.prevent_default()
                          on:click=move |_| {
                            on_change.run(id.clone());
                            search.set(String::new());
                            open.set(false);
                          }
                        >
                          <span>{label}</span>
                          {is_selected
                            .then(|| {
                              view! {
                                <span aria-hidden="true" class="text-accent">
                                  <Check size=15 />
                                </span>
                              }
                            })}
                        </button>
                      }
                    })
                    .collect_view()
                    .into_any()
                }
              }}
            </div>
            {children.as_ref().map(|children| children())}
          </div>
        </Show>
      </div>
    }
}
