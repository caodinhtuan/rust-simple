use crate::i18n::I18n;
use crate::pages::crud::helpers::{
    column_label_key, display_cell, status_label_key,
};
use leptos::prelude::*;
use lucide_leptos::{Eye, Plus, Tag, X};
use serde_json::Value;

/// Read-only table with a single explicit action callback for each record.
#[component]
pub(crate) fn data_table(
    rows: ReadSignal<Vec<Value>>,
    columns: Vec<String>,
    busy: ReadSignal<bool>,
    on_view: Callback<i64>,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let indexed_rows = Memo::new(move |_| {
        rows.with(|rows| {
            crate::row_index::build(rows, |row| row["id"].as_i64())
        })
    });
    let header_columns = columns.clone();
    let tags_dialog = RwSignal::new(None::<(i64, Vec<Value>)>);
    let dialog_section = NodeRef::<leptos::html::Section>::new();
    let dialog_open = RwSignal::new(false);
    Effect::new(move |_| dialog_open.set(tags_dialog.with(Option::is_some)));
    super::dialog_focus::use_focus(dialog_open.read_only(), dialog_section);
    view! {
      <div class="flex flex-col h-full min-h-0">
        <div
          class="overflow-auto flex-1 min-h-0 rounded-xl border border-line"
          aria-busy=move || busy.get().to_string()
        >
          <table class=concat!(
            "w-full text-left border-collapse [&_th]:sticky [&_th]:top-0 [&_th]:z-10 [&_th]:whitespace-nowrap ",
            "[&_th]:bg-table-header [&_th]:px-4 [&_th]:py-3 [&_th]:text-[10px] [&_th]:font-extrabold [&_th]:uppercase ",
            "[&_th]:tracking-[.08em] [&_th]:text-muted [&_td]:max-w-[280px] [&_td]:border-t [&_td]:border-line-soft ",
            "[&_td]:px-4 [&_td]:py-3 [&_td]:text-[13px] [&_td]:text-secondary [&_td]:[overflow-wrap:anywhere]",
          )>
            <thead>
              <tr>
                <For
                  each=move || header_columns.clone()
                  key=|column| column.clone()
                  children=move |column| {
                    let label_key = column_label_key(&column);
                    view! { <th scope="col">{move || i18n.text(label_key)}</th> }
                  }
                />
                <th scope="col" class="w-32 text-right whitespace-nowrap min-w-32">
                  {move || i18n.text("ui-action")}
                </th>
              </tr>
            </thead>
            <tbody>
              <For
                each=move || {
                  rows
                    .with(|rows| { rows.iter().map(|row| row["id"].as_i64().unwrap_or_default()).collect::<Vec<_>>() })
                }
                key=|id| *id
                children=move |id| {
                  let columns = columns.clone();
                  let row = Memo::new(move |_| {
                    indexed_rows
                      .with(|index| {
                        rows
                          .with(|rows| {
                            index.get(&id).and_then(|position| rows.get(*position)).cloned().unwrap_or_default()
                          })
                      })
                  });
                  move || {
                    let row = row.get();
                    let row_columns = columns.clone();
                    view! {
                      <tr
                        class="transition-colors hover:bg-surface-muted"
                        class:animate-pulse=move || busy.get()
                        class:opacity-50=move || busy.get()
                      >
                        <For
                          each=move || row_columns.clone()
                          key=|column| column.clone()
                          children={
                            let row = row.clone();
                            move |column| {
                              let value = row[&column].clone();
                              let related_label = column
                                .strip_suffix("_id")
                                .map(|name| format!("{name}_name"))
                                .and_then(|name| row[&name].as_str())
                                .map(str::to_owned);
                              let text_column = column.clone();
                              let text_value = value.clone();
                              let text = move || {
                                related_label
                                  .clone()
                                  .unwrap_or_else(|| display_cell(&text_column, &text_value, &i18n.locale()))
                              };
                              if column == "tags" {
                                let tags = value.as_array().cloned().unwrap_or_default();
                                let no_tags = tags.is_empty();
                                let visible_tags = tags.iter().take(4).cloned().collect::<Vec<_>>();
                                let hidden_tags = tags.iter().skip(4).cloned().collect::<Vec<_>>();
                                let hidden_count = tags.len().saturating_sub(4);
                                let modal_tags = tags.clone();
                                let tooltip_id = format!("product-tags-overflow-{id}");
                                view! {
                                  <td>
                                    <div class="flex relative flex-wrap gap-1.5 items-center min-w-32">
                                      <For
                                        each=move || visible_tags.clone()
                                        key=|tag| tag["id"].as_i64().unwrap_or_default()
                                        children=move |tag| {
                                          view! {
                                            <span class=concat!(
                                              "inline-flex gap-1.5 items-center py-1 px-2.5 font-semibold ",
                                              "rounded-full border border-catalog-100 bg-catalog-50 text-[11px] ",
                                              "text-catalog-600",
                                            )>
                                              <span class="shrink-0" aria-hidden="true">
                                                <Tag size=12 />
                                              </span>
                                              {tag["name"].as_str().unwrap_or_default().to_owned()}
                                            </span>
                                          }
                                        }
                                      />
                                      {no_tags
                                        .then(|| {
                                          view! { <span class="text-xs text-muted">"—"</span> }
                                        })}
                                      {(hidden_count > 0)
                                        .then(|| {
                                          view! {
                                            <div class="relative group/tag-overflow">
                                              <button
                                                type="button"
                                                class=concat!(
                                                  "inline-flex gap-0.5 items-center py-1 px-2.5 font-bold ",
                                                  "rounded-full border transition cursor-pointer ",
                                                  "border-line bg-surface text-[11px] text-accent hover:border-accent ",
                                                  "hover:bg-accent-soft ",
                                                  "focus-visible:outline-2 focus-visible:outline-offset-2 ",
                                                  "focus-visible:outline-accent",
                                                )
                                                aria-label=move || {
                                                  i18n
                                                    .text_with_args(
                                                      "ui-view-all-product-tags",
                                                      &[("count", hidden_count.to_string())],
                                                    )
                                                }
                                                aria-describedby=tooltip_id.clone()
                                                on:click=move |_| { tags_dialog.set(Some((id, modal_tags.clone()))) }
                                              >
                                                <Plus size=12 />
                                                {hidden_count}
                                              </button>
                                              <div
                                                id=tooltip_id
                                                role="tooltip"
                                                class=concat!(
                                                  "flex absolute left-0 top-full invisible z-20 flex-wrap gap-1.5 p-3 ",
                                                  "rounded-xl border shadow-xl opacity-0 ",
                                                  "transition pointer-events-auto max-w-80 border-line bg-surface ",
                                                  "group-hover/tag-overflow:visible ",
                                                  "group-hover/tag-overflow:opacity-100 ",
                                                  "group-focus-within/tag-overflow:visible ",
                                                  "group-focus-within/tag-overflow:opacity-100",
                                                )
                                              >
                                                {hidden_tags
                                                  .iter()
                                                  .map(|tag| {
                                                    view! {
                                                      <span class=concat!(
                                                        "inline-flex gap-1.5 items-center py-1 px-2.5 font-semibold ",
                                                        "rounded-full border border-catalog-100 bg-catalog-50 ",
                                                        "text-[11px] text-catalog-600",
                                                      )>
                                                        <span class="shrink-0" aria-hidden="true">
                                                          <Tag size=12 />
                                                        </span>
                                                        {tag["name"].as_str().unwrap_or_default().to_owned()}
                                                      </span>
                                                    }
                                                  })
                                                  .collect_view()}
                                              </div>
                                            </div>
                                          }
                                        })}
                                    </div>
                                  </td>
                                }
                                  .into_any()
                              } else if column == "status" {
                                let status = value.as_str().unwrap_or_default();
                                let (color, label_key) = match status {
                                  "active" => {
                                    (
                                      "border-success-text/20 bg-success-bg text-success-text",
                                      Some(status_label_key(status)),
                                    )
                                  }
                                  "inactive" => {
                                    ("border-line bg-surface-muted text-muted", Some(status_label_key(status)))
                                  }
                                  _ => ("border-line bg-surface-muted text-muted", None),
                                };
                                view! {
                                  <td>
                                    <span class=format!(
                                      "inline-flex items-center gap-1.5 whitespace-nowrap rounded-full border \
                                      px-2.5 py-1 text-[11px] font-semibold {color}",
                                    )>
                                      <span class="bg-current rounded-full size-1.5 shrink-0" aria-hidden="true"></span>
                                      {move || match label_key {
                                        Some(key) => i18n.text(key),
                                        None => text(),
                                      }}
                                    </span>
                                  </td>
                                }
                                  .into_any()
                              } else {
                                view! { <td>{text}</td> }.into_any()
                              }
                            }
                          }
                        />
                        <td class="w-32 text-right whitespace-nowrap min-w-32">
                          <button
                            type="button"
                            class=concat!(
                              "inline-flex gap-2 items-center py-1.5 px-2 text-xs font-bold whitespace-nowrap ",
                              "rounded-md disabled:opacity-50 text-accent hover:bg-accent-soft",
                            )
                            disabled=busy
                            on:click=move |_| on_view.run(id)
                          >
                            <Eye size=14 />
                            {move || i18n.text("ui-view")}
                          </button>
                        </td>
                      </tr>
                    }
                  }
                }
              />
            </tbody>
          </table>
        </div>
        <Show when=move || {
          tags_dialog.get().is_some()
        }>
          {move || {
            tags_dialog
              .get()
              .map(|(product_id, tags)| {
                view! {
                  <div
                    class="grid fixed inset-0 z-50 place-items-center p-4 bg-slate-950/55 backdrop-blur-sm"
                    role="presentation"
                    on:click=move |_| tags_dialog.set(None)
                    on:keydown=move |event: web_sys::KeyboardEvent| {
                      if event.key() == "Escape" {
                        tags_dialog.set(None);
                      }
                    }
                  >
                    <section
                      node_ref=dialog_section
                      tabindex="-1"
                      on:keydown=move |event: web_sys::KeyboardEvent| super::dialog_focus::trap(&event)
                      class="p-6 w-full max-w-xl rounded-2xl border shadow-2xl border-line bg-surface"
                      role="dialog"
                      aria-modal="true"
                      aria-labelledby="product-tags-dialog-title"
                      on:click=|event| event.stop_propagation()
                    >
                      <div class="flex gap-4 justify-between items-start mb-5">
                        <div>
                          <h2 id="product-tags-dialog-title" class="text-lg font-bold text-ink">
                            {i18n.text("ui-product-tags")}
                          </h2>
                          <p class="mt-1 text-sm text-muted">
                            {i18n.text_with_args("ui-product-tags-for", &[("id", product_id.to_string())])}
                          </p>
                        </div>
                        <button
                          type="button"
                          class=concat!(
                            "grid place-items-center rounded-lg cursor-pointer size-9 shrink-0 text-muted ",
                            "hover:bg-surface-muted hover:text-ink",
                          )
                          aria-label=move || i18n.text("ui-close")
                          on:click=move |_| tags_dialog.set(None)
                        >
                          <X size=18 />
                        </button>
                      </div>
                      <div class=concat!(
                        "flex overflow-y-auto flex-wrap gap-2 content-start p-4 rounded-xl border max-h-[60vh] ",
                        "border-line-soft bg-surface-muted/40",
                      )>
                        {tags
                          .into_iter()
                          .map(|tag| {
                            view! {
                              <span class=concat!(
                                "inline-flex gap-1.5 items-center py-1.5 px-3 text-xs font-semibold rounded-full ",
                                "border border-catalog-100 bg-catalog-50 text-catalog-600",
                              )>
                                <span class="shrink-0" aria-hidden="true">
                                  <Tag size=12 />
                                </span>
                                {tag["name"].as_str().unwrap_or_default().to_owned()}
                              </span>
                            }
                          })
                          .collect_view()}
                      </div>
                    </section>
                  </div>
                }
              })
          }}
        </Show>
      </div>
    }
}
