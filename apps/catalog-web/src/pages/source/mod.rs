//! Browser page for browsing the Rust sample source tree.

use crate::i18n::I18n;
use leptos::prelude::*;
use leptos::task::spawn_local;
use lucide_leptos::{Eraser, ExternalLink, Eye, EyeOff, FileCode, Play};
use model::SourceFile;
use wasm_bindgen::JsCast;

mod data;
mod model;
mod runner;

use data::{load_source_catalog, load_source_file};

fn full_source_href(file: &SourceFile) -> String {
    let path = js_sys::encode_uri_component(&file.path);
    match &file.source_function {
        Some(function) => {
            let function = js_sys::encode_uri_component(function);
            format!("/source/file?path={path}&function={function}")
        }
        None => format!("/source/file?path={path}"),
    }
}

#[component]
fn open_source_icon() -> impl IntoView {
    view! {
      <span
        class=concat!(
          "inline-flex duration-300 ease-out scale-100 text-muted transition-[color,scale] ",
          "motion-safe:group-hover:scale-110 motion-safe:group-focus-visible:scale-110 ",
          "motion-reduce:transition-colors group-hover:text-accent group-focus-visible:text-accent",
        )
        aria-hidden="true"
      >
        <ExternalLink size=16 />
      </span>
    }
}

/// List available project examples and load the selected Rust file as text.
#[component]
pub(crate) fn page() -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let files = RwSignal::new(Vec::<SourceFile>::new());
    let selected = RwSignal::new(None::<SourceFile>);
    let source_text = RwSignal::new(String::new());
    let original_source_text = RwSignal::new(String::new());
    let error = RwSignal::new(String::new());
    let run_output = RwSignal::new(String::new());
    let running = RwSignal::new(false);
    let loading = RwSignal::new(true);
    let chapter_available = RwSignal::new(None::<bool>);
    let generation = RwSignal::new(0_u64);
    let source_share = RwSignal::new(68.0_f64);
    let resizing = RwSignal::new(false);
    let divider_hovered = RwSignal::new(false);
    let editor_visible = RwSignal::new(true);
    let preview_visible = RwSignal::new(true);

    Effect::new(move |_| {
        if running.get() || run_output.get().is_empty() {
            return;
        }
        if let Some(result) = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| {
                document.get_element_by_id("source-run-result")
            })
        {
            result.scroll_into_view_with_bool(true);
        }
    });

    spawn_local(async move {
        match load_source_catalog(i18n).await {
            Ok((source_files, catalog_error, available)) => {
                chapter_available.set(available);
                if let Some(catalog_error) = catalog_error {
                    error.set(catalog_error);
                }
                let first = source_files
                    .iter()
                    .find(|file| file.run_chapter == Some(1))
                    .or_else(|| source_files.first())
                    .cloned();
                files.set(source_files);
                if let Some(file) = first {
                    load_source_file(
                        file,
                        selected,
                        source_text,
                        original_source_text,
                        error,
                        loading,
                        generation,
                        run_output,
                        i18n,
                    );
                } else {
                    loading.set(false);
                }
            }
            Err(load_error) => {
                error.set(load_error);
                loading.set(false);
            }
        }
    });

    let groups = move || {
        let mut groups = files.get().into_iter().fold(
            std::collections::BTreeMap::<String, Vec<SourceFile>>::new(),
            |mut grouped, file| {
                grouped.entry(file.group.clone()).or_default().push(file);
                grouped
            },
        );
        std::mem::take(&mut groups)
    };

    view! {
      <section class=concat!(
        "flex overflow-hidden flex-col p-4 mx-auto h-full min-h-0 rounded-2xl border border-line bg-surface ",
        "shadow-[0_12px_35px_#0000000a]",
      )>
        <header class="flex flex-wrap gap-4 justify-between items-end pb-5 mb-6 border-b shrink-0 border-line-soft">
          <div>
            <p class="mb-2 font-extrabold text-blue-500 uppercase text-[11px] tracking-[.14em]">
              {move || i18n.text("ui-source-eyebrow")}
            </p>
            <h2 class="mb-2 font-bold tracking-tight text-[26px] text-ink">{move || i18n.text("ui-source-title")}</h2>
            <p class="text-sm text-muted">{move || i18n.text("ui-source-description")}</p>
          </div>
          <button
            class=concat!(
              "inline-flex gap-2 items-center py-2 px-3.5 text-xs font-semibold text-white rounded-lg border ",
              "disabled:cursor-wait border-catalog-500 bg-catalog-500 hover:bg-catalog-600 disabled:opacity-55",
            )
            disabled=move || running.get() || chapter_available.get() != Some(true)
            on:click=move |_| runner::run_all_chapters(run_output, running, i18n)
          >
            <span class="inline-flex" aria-hidden="true">
              <Play size=14 />
            </span>
            {move || { if running.get() { i18n.text("ui-source-running") } else { i18n.text("ui-source-run-all") } }}
          </button>
        </header>

        <Show when=move || chapter_available.get() == Some(false)>
          <p
            class=concat!(
              "py-2 px-3 mb-4 text-sm rounded-lg border border-stock-warning-border bg-stock-warning-bg ",
              "text-stock-warning-text",
            )
            role="status"
          >
            {move || i18n.text("ui-source-api-lab-required")}
          </p>
        </Show>

        <Show when=move || !error.get().is_empty()>
          <p
            class="py-3 px-3.5 mb-4 text-sm rounded-lg border border-stock-danger-border bg-error-bg text-error"
            role="alert"
          >
            {move || i18n.error_text(&error.get())}
          </p>
        </Show>
        <Show when=move || !loading.get() && files.get().is_empty() && error.get().is_empty()>
          <p class="py-3 px-4 mb-4 text-sm rounded-lg border border-line bg-surface-muted text-muted" role="status">
            {move || i18n.text("ui-source-no-runnable")}
          </p>
        </Show>

        <div class=concat!(
          "grid flex-1 gap-5 min-h-0 grid-cols-[260px_minmax(0,1fr)] max-[800px]:grid-cols-1 ",
          "max-[800px]:grid-rows-[minmax(120px,25%)_minmax(0,1fr)]",
        )>
          <aside
            class="overflow-y-auto p-2 min-h-0 rounded-xl border border-line bg-surface-muted"
            aria-label=move || i18n.text("ui-source-files")
          >
            <For
              each=groups
              key=|(group, _)| group.clone()
              children=move |(group, group_files)| {
                view! {
                  <div class="mb-4">
                    <h3 class="px-2 mb-2 text-xs font-bold tracking-wide uppercase text-muted">
                      {move || { if group == "Rust Book" { i18n.text("ui-source-book-group") } else { group.clone() } }}
                    </h3>
                    <For
                      each=move || group_files.clone()
                      key=|file| file.id.clone()
                      children=move |file| {
                        let target_file = file.clone();
                        let select_file = Callback::new(move |()| {
                          load_source_file(
                            target_file.clone(),
                            selected,
                            source_text,
                            original_source_text,
                            error,
                            loading,
                            generation,
                            run_output,
                            i18n,
                          );
                        });
                        let href = full_source_href(&file);
                        let action_label = if file.source_function.is_some() {
                          "ui-source-open-function"
                        } else {
                          "ui-source-open-full"
                        };
                        let file_id = file.id.clone();
                        let is_selected = Memo::new(move |_| {
                          selected.with(|current| { current.as_ref().is_some_and(|current| current.id == file_id) })
                        });
                        view! {
                          <div
                            class="flex gap-1 items-center mb-1 rounded-lg border-l-2"
                            class=(["bg-accent-soft", "border-accent"], move || is_selected.get())
                            class=("border-transparent", move || !is_selected.get())
                          >
                            <button
                              class=concat!(
                                "inline-flex flex-1 gap-2 items-center py-2 pl-2 min-w-0 text-xs text-left ",
                                "rounded-lg hover:text-accent",
                              )
                              class=(["text-accent", "font-bold", "italic"], move || is_selected.get())
                              class=(["text-ink", "font-medium"], move || !is_selected.get())
                              on:click=move |_| select_file.run(())
                            >
                              <span class="grid place-items-center size-4 shrink-0" aria-hidden="true">
                                <FileCode size=14 />
                              </span>
                              <span class="min-w-0 truncate">{file.name.clone()}</span>
                            </button>
                            <a
                              class=concat!(
                                "grid place-items-center text-xs bg-transparent rounded-md group size-8 shrink-0 ",
                                "text-muted",
                              )
                              href=href
                              target="_blank"
                              rel="noopener noreferrer"
                              aria-label=move || i18n.text(action_label)
                              title=move || i18n.text(action_label)
                            >
                              <OpenSourceIcon />
                            </a>
                          </div>
                        }
                      }
                    />
                  </div>
                }
              }
            />
          </aside>

          <article class="flex overflow-hidden flex-col min-w-0 min-h-0 rounded-xl border border-line">
            <div class=concat!(
              "flex flex-wrap gap-3 justify-between items-center py-3 px-4 border-b shrink-0 border-line ",
              "bg-surface-muted",
            )>
              <strong class="min-w-0 text-sm truncate text-ink">
                {move || {
                  selected
                    .get()
                    .map(|file| {
                      file
                        .source_function
                        .map(|function| { format!("{} · fn {function}()", file.source_path) })
                        .unwrap_or(file.source_path)
                    })
                    .unwrap_or_else(|| i18n.text("ui-source-empty"))
                }}
              </strong>
              <div class="flex flex-wrap gap-2 justify-end items-center">
                <Show when=move || selected.get().is_some()>
                  <a
                    class=concat!(
                      "inline-flex gap-2 items-center py-1.5 px-3 text-xs font-semibold rounded-lg border group ",
                      "border-line bg-surface text-secondary hover:text-accent",
                    )
                    href=move || selected.with(|file| { file.as_ref().map(full_source_href).unwrap_or_default() })
                    target="_blank"
                    rel="noopener noreferrer"
                  >
                    <OpenSourceIcon />
                    {move || {
                      i18n
                        .text(
                          if selected.with(|file| { file.as_ref().is_some_and(|file| file.source_function.is_some()) })
                          {
                            "ui-source-open-function"
                          } else {
                            "ui-source-open-full"
                          },
                        )
                    }}
                  </a>
                </Show>
                <button
                  type="button"
                  class=concat!(
                    "inline-flex gap-2 items-center py-1.5 px-3 text-xs font-semibold rounded-lg border border-line ",
                    "bg-surface text-secondary hover:bg-surface-muted",
                  )
                  aria-pressed=move || editor_visible.get().to_string()
                  on:click=move |_| editor_visible.update(|visible| *visible = !*visible)
                >
                  <span class="inline-flex" aria-hidden="true">
                    <Show when=move || editor_visible.get() fallback=|| view! { <Eye size=14 /> }>
                      <EyeOff size=14 />
                    </Show>
                  </span>
                  {move || {
                    i18n.text(if editor_visible.get() { "ui-source-hide-editor" } else { "ui-source-show-editor" })
                  }}
                </button>
                <button
                  type="button"
                  class=concat!(
                    "inline-flex gap-2 items-center py-1.5 px-3 text-xs font-semibold rounded-lg border border-line ",
                    "bg-surface text-secondary hover:bg-surface-muted",
                  )
                  aria-pressed=move || preview_visible.get().to_string()
                  on:click=move |_| preview_visible.update(|visible| *visible = !*visible)
                >
                  <span class="inline-flex" aria-hidden="true">
                    <Show when=move || preview_visible.get() fallback=|| view! { <Eye size=14 /> }>
                      <EyeOff size=14 />
                    </Show>
                  </span>
                  {move || {
                    i18n.text(if preview_visible.get() { "ui-source-hide-preview" } else { "ui-source-show-preview" })
                  }}
                </button>
                <button
                  type="button"
                  class=concat!(
                    "inline-flex gap-2 items-center py-1.5 px-3 text-xs font-semibold rounded-lg border border-line ",
                    "bg-surface text-secondary hover:bg-surface-muted",
                  )
                  disabled=move || run_output.get().is_empty() || running.get()
                  on:click=move |_| run_output.set(String::new())
                >
                  <span class="inline-flex" aria-hidden="true">
                    <Eraser size=14 />
                  </span>
                  {move || i18n.text("ui-source-clear")}
                </button>
                <button
                  class=concat!(
                    "inline-flex gap-2 items-center py-1.5 px-3.5 text-xs font-semibold text-white rounded-lg ",
                    "hover:opacity-90 disabled:opacity-50 disabled:cursor-not-allowed bg-accent",
                  )
                  disabled=move || { running.get() || loading.get() || source_text.get().is_empty() }
                  on:click=move |_| {
                    match selected.get_untracked() {
                      Some(file) if let Some(number) = file.run_chapter => {
                        let code = source_text.get_untracked();
                        let is_dirty = code != original_source_text.get_untracked();
                        runner::run_book_chapter(number, code, is_dirty, run_output, running, i18n)
                      }
                      Some(_) => runner::run_source(source_text.get_untracked(), run_output, running, i18n),
                      None => {}
                    }
                  }
                >
                  <span class="inline-flex" aria-hidden="true">
                    <Play size=14 />
                  </span>
                  {move || {
                    if running.get() {
                      i18n.text("ui-source-running")
                    } else if selected.get().is_some_and(|file| file.run_chapter.is_some()) {
                      i18n.text("ui-source-run-sample")
                    } else {
                      i18n.text("ui-source-run")
                    }
                  }}
                </button>
              </div>
            </div>
            <div
              id="source-split-area"
              class=concat!(
                "flex flex-col flex-1 min-h-0 duration-150 ease-out transition-[flex-grow] ",
                "motion-reduce:transition-none",
              )
              style:flex-basis="0px"
              style:flex-grow=move || source_share.get().to_string()
              on:pointerup=move |_| resizing.set(false)
              on:pointercancel=move |_| resizing.set(false)
            >
              <div class=move || {
                let editor = editor_visible.get();
                let preview = preview_visible.get();
                match (editor, preview) {
                  (true, true) => {
                    "grid min-h-0 min-w-0 flex-1 grid-cols-2 gap-2 max-[800px]:grid-cols-1 max-[800px]:grid-rows-2"
                  }
                  (true, false) => "grid min-h-0 min-w-0 flex-1 grid-cols-1",
                  (false, true) => "grid min-h-0 min-w-0 flex-1 grid-cols-1",
                  (false, false) => "grid min-h-0 min-w-0 flex-1 place-items-center",
                }
              }>
                <Show when=move || editor_visible.get()>
                  <section
                    class=move || {
                      if editor_visible.get() && preview_visible.get() {
                        concat!(
                          "flex min-h-0 min-w-0 flex-col overflow-hidden rounded-r-lg max-[800px]:rounded-b-lg ",
                          "max-[800px]:rounded-r-none border border-line",
                        )
                      } else {
                        "flex min-h-0 min-w-0 flex-col overflow-hidden rounded-none border border-line"
                      }
                    }
                    aria-label=move || i18n.text("ui-source-editor")
                  >
                    <h3 class=concat!(
                      "py-2 px-3 text-xs font-bold tracking-wide uppercase border-b shrink-0 border-slate-700 ",
                      "bg-[#111b2c] text-slate-300",
                    )>{move || i18n.text("ui-source-editor")}</h3>
                    <textarea
                      class=concat!(
                        "overflow-auto flex-1 p-4 min-w-0 min-h-0 font-mono text-xs leading-6 outline-none ",
                        "resize-none focus-visible:ring-2 focus-visible:ring-inset bg-[#0b1220] text-slate-100 ",
                        "[tab-size:4] focus-visible:ring-accent",
                      )
                      prop:value=move || source_text.get()
                      placeholder=move || i18n.text("ui-source-editor-empty")
                      spellcheck="false"
                      aria-label=move || i18n.text("ui-source-editor")
                      disabled=move || loading.get() || selected.get().is_none()
                      on:input=move |event| {
                        source_text.set(event_target_value(&event));
                      }
                    ></textarea>
                  </section>
                </Show>
                <Show when=move || preview_visible.get()>
                  <section
                    class=move || {
                      if editor_visible.get() && preview_visible.get() {
                        concat!(
                          "flex min-h-0 min-w-0 flex-col overflow-hidden rounded-l-lg max-[800px]:rounded-t-lg ",
                          "max-[800px]:rounded-l-none border border-line",
                        )
                      } else {
                        "flex min-h-0 min-w-0 flex-col overflow-hidden rounded-none border border-line"
                      }
                    }
                    aria-label=move || i18n.text("ui-source-preview")
                  >
                    <h3 class=concat!(
                      "py-2 px-3 text-xs font-bold tracking-wide uppercase border-b shrink-0 border-slate-700 ",
                      "bg-[#111b2c] text-slate-300",
                    )>{move || i18n.text("ui-source-preview")}</h3>
                    <div class="overflow-hidden flex-1 min-w-0 min-h-0">
                      <Show
                        when=move || !loading.get() && !source_text.get().is_empty()
                        fallback=move || {
                          view! {
                            <p class="grid place-items-center p-5 h-full text-sm text-muted" role="status">
                              {move || {
                                i18n.text(if loading.get() { "ui-source-loading" } else { "ui-source-editor-empty" })
                              }}
                            </p>
                          }
                        }
                      >
                        <CodeBlock source=source_text.read_only() />
                      </Show>
                    </div>
                  </section>
                </Show>
                <Show when=move || !editor_visible.get() && !preview_visible.get()>
                  <p class="px-5 text-sm text-muted" role="status">
                    {move || i18n.text("ui-source-panels-hidden")}
                  </p>
                </Show>
              </div>
            </div>
            <div
              class=move || {
                if resizing.get() {
                  "group flex h-4 shrink-0 touch-none cursor-row-resize items-center justify-center \
                  bg-accent-soft text-accent transition-all duration-150 focus-visible:outline-2 \
                  focus-visible:outline-accent motion-reduce:transition-none"
                } else {
                  "group flex h-3 shrink-0 touch-none cursor-row-resize items-center justify-center \
                  bg-surface-muted text-muted transition-all duration-150 hover:bg-accent-soft hover:text-accent \
                    focus-visible:outline-2 focus-visible:outline-accent motion-reduce:transition-none"
                }
              }
              role="separator"
              aria-orientation="horizontal"
              aria-label=move || i18n.text("ui-source-resize-panels")
              aria-valuemin="20"
              aria-valuemax="80"
              aria-valuenow=move || source_share.get().round().to_string()
              tabindex="0"
              on:pointerenter=move |_| divider_hovered.set(true)
              on:pointerleave=move |_| divider_hovered.set(false)
              on:pointerdown=move |event: web_sys::PointerEvent| {
                event.prevent_default();
                if let Some(target) = event
                  .current_target()
                  .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                {
                  let _ = target.set_pointer_capture(event.pointer_id());
                }
                resizing.set(true);
              }
              on:pointermove=move |event: web_sys::PointerEvent| {
                if resizing.get()
                  && let Some((top, bottom)) = web_sys::window()
                    .and_then(|window| window.document())
                    .and_then(|document| {
                      let top = document.get_element_by_id("source-split-area")?.get_bounding_client_rect().top();
                      let bottom = document.get_element_by_id("source-run-result")?.get_bounding_client_rect().bottom();
                      Some((top, bottom))
                    })
                {
                  let total_height = bottom - top;
                  if total_height > 0.0 {
                    let offset = f64::from(event.client_y()) - top;
                    source_share.set((offset / total_height * 100.0).clamp(20.0, 80.0));
                  }
                }
              }
              on:pointerup=move |_| resizing.set(false)
              on:pointercancel=move |_| resizing.set(false)
              on:keydown=move |event: web_sys::KeyboardEvent| match event.key().as_str() {
                "ArrowUp" => {
                  event.prevent_default();
                  source_share.update(|share| *share = (*share - 5.0).max(20.0));
                }
                "ArrowDown" => {
                  event.prevent_default();
                  source_share.update(|share| *share = (*share + 5.0).min(80.0));
                }
                _ => {}
              }
            >
              <svg
                xmlns="http://www.w3.org/2000/svg"
                width="12"
                height="12"
                viewBox="0 0 24 24"
                fill="none"
                stroke=move || { if resizing.get() || divider_hovered.get() { "var(--accent)" } else { "#356FC0" } }
                stroke-width="1.75"
                stroke-linecap="round"
                stroke-linejoin="round"
                class="lucide lucide-square-split-vertical preview-icon"
                aria-hidden="true"
              >
                <path d="M2 12h20" />
                <path d="M21 16v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-3" />
                <path d="M3 8V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v3" />
              </svg>
            </div>
            <section
              id="source-run-result"
              class=concat!(
                "flex overflow-hidden flex-col p-2 min-w-0 border-t duration-150 ease-out min-h-24 scroll-mt-24 ",
                "border-line bg-surface-muted transition-[flex-grow] motion-reduce:transition-none",
              )
              style:flex-basis="0px"
              style:flex-grow=move || (100.0 - source_share.get()).to_string()
              aria-live="polite"
            >
              <div class=concat!(
                "flex justify-between items-center mb-2 text-xs font-bold tracking-wide uppercase shrink-0 ",
                "text-muted",
              )>
                <h3>{move || i18n.text("ui-source-output")}</h3>
                <span>{move || if running.get() { i18n.text("ui-source-running") } else { String::new() }}</span>
              </div>
              <pre class=concat!(
                "overflow-auto flex-1 p-4 min-h-0 font-mono text-xs leading-5 whitespace-pre-wrap break-words ",
                "rounded-lg bg-[#0b1220]",
              )>
                <code>
                  {move || {
                    if run_output.get().is_empty() {
                      view! { <span class="text-slate-500">{move || i18n.text("ui-source-output-empty")}</span> }
                        .into_any()
                    } else {
                      syntax::ansi_spans(&run_output.get())
                        .into_iter()
                        .map(|segment| {
                          view! {
                            <span class=segment.class style=segment.style>
                              {segment.text}
                            </span>
                          }
                        })
                        .collect_view()
                        .into_any()
                    }
                  }}
                </code>
              </pre>
            </section>
          </article>
        </div>
      </section>
    }
}

#[component]
pub(crate) fn full_file_page() -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let query = leptos_router::hooks::use_query_map().get_untracked();
    let path = query.get("path").filter(|path| {
        path.starts_with("files/")
            && path.ends_with(".rs")
            && path.split('/').all(|part| {
                !matches!(part, "" | "." | "..")
                    && part.chars().all(|character| {
                        character.is_ascii_alphanumeric()
                            || matches!(character, '-' | '_' | '.')
                    })
            })
    });
    let function = StoredValue::new(query.get("function").unwrap_or_default());
    let source = RwSignal::new(String::new());
    let error = RwSignal::new(String::new());
    let loading = RwSignal::new(true);

    if let Some(path) = path {
        spawn_local(async move {
            match data::fetch_raw_source(&format!("/source/{path}"), i18n).await
            {
                Ok(text) => source.set(text),
                Err(message) => error.set(message),
            }
            loading.set(false);
        });
    } else {
        error.set(i18n.text("ui-source-empty"));
        loading.set(false);
    }

    view! {
      <div class="h-full min-h-0">
        <Show
          when=move || !loading.get()
          fallback=move || {
            view! {
              <p class="p-4 text-sm text-slate-300" role="status">
                {i18n.text("ui-source-loading")}
              </p>
            }
          }
        >
          <Show
            when=move || error.read().is_empty()
            fallback=move || {
              view! {
                <p class="p-4 text-sm text-red-300" role="alert">
                  {move || i18n.error_text(&error.get())}
                </p>
              }
            }
          >
            <CodeBlock source=source.read_only() function=function.get_value() />
          </Show>
        </Show>
      </div>
    }
}

#[component]
fn code_block(
    source: ReadSignal<String>,
    #[prop(optional)] function: String,
) -> impl IntoView {
    let pane = NodeRef::<leptos::html::Div>::new();
    let declaration = (!function.is_empty()).then(|| format!("fn {function}("));

    if declaration.is_some() {
        Effect::new(move |_| {
            source.track();
            if let Some(pane) = pane.get()
                && let Ok(Some(line)) =
                    pane.query_selector("[data-source-target]")
            {
                pane.set_scroll_top(
                    pane.scroll_top()
                        + (line.get_bounding_client_rect().top()
                            - pane.get_bounding_client_rect().top())
                            as i32
                        - 16,
                );
            }
        });
    }

    view! {
      <div
        node_ref=pane
        class="overflow-auto py-4 w-full h-full min-h-0 font-mono text-xs leading-6 bg-[#0b1220] text-slate-100"
      >
        <pre class="m-0 min-w-max [tab-size:4]">
          <code class="block">
            {move || {
              source
                .with(|text| {
                  text
                    .lines()
                    .enumerate()
                    .map(|(index, line)| {
                      let target = declaration
                        .as_ref()
                        .is_some_and(|declaration| {
                          let line = line.trim_start();
                          let signature = line
                            .strip_prefix("pub(super) ")
                            .or_else(|| line.strip_prefix("pub "))
                            .unwrap_or(line);
                          signature.starts_with(declaration)
                        });
                      view! {
                        <span
                          class="flex whitespace-pre min-h-6"
                          class:bg-slate-800=target
                          data-source-target=target.then_some("")
                        >
                          <span
                            class=concat!(
                              "sticky left-0 pr-3 w-12 text-right border-r select-none shrink-0 border-slate-800 ",
                              "bg-[#0b1220] text-slate-600",
                            )
                            aria-hidden="true"
                          >
                            {index + 1}
                          </span>
                          <span class="pr-6 pl-4 whitespace-pre">
                            {syntax::tokenize_rust(line)
                              .into_iter()
                              .map(|(text, class)| {
                                view! { <span class=class>{text}</span> }
                              })
                              .collect_view()}
                          </span>
                        </span>
                      }
                    })
                    .collect_view()
                })
            }}
          </code>
        </pre>
      </div>
    }
}

mod syntax {
    /// Split one Rust source line into safe text tokens with editor-like syntax colors.
    pub(super) fn tokenize_rust(line: &str) -> Vec<(String, &'static str)> {
        let mut tokens = Vec::new();
        let mut chars = line.char_indices().peekable();
        while let Some((start, current)) = chars.next() {
            let rest = &line[start..];
            if rest.starts_with("//") {
                tokens.push((rest.to_owned(), "text-emerald-400"));
                break;
            }
            if current == '"' {
                let mut end = start + current.len_utf8();
                let mut escaped = false;
                for (index, character) in chars.by_ref() {
                    end = index + character.len_utf8();
                    if character == '"' && !escaped {
                        break;
                    }
                    escaped = character == '\\' && !escaped;
                    if character != '\\' {
                        escaped = false;
                    }
                }
                tokens.push((line[start..end].to_owned(), "text-amber-300"));
                continue;
            }
            if current.is_ascii_digit() {
                let mut end = start + current.len_utf8();
                while let Some((index, character)) = chars.peek().copied() {
                    if character.is_ascii_alphanumeric()
                        || character == '_'
                        || character == '.'
                    {
                        chars.next();
                        end = index + character.len_utf8();
                    } else {
                        break;
                    }
                }
                tokens.push((line[start..end].to_owned(), "text-orange-300"));
                continue;
            }
            if current == '_' || current.is_alphabetic() {
                let mut end = start + current.len_utf8();
                while let Some((index, character)) = chars.peek().copied() {
                    if character == '_' || character.is_alphanumeric() {
                        chars.next();
                        end = index + character.len_utf8();
                    } else {
                        break;
                    }
                }
                let word = &line[start..end];
                let class = if matches!(
                    word,
                    "as" | "async"
                        | "await"
                        | "break"
                        | "const"
                        | "continue"
                        | "crate"
                        | "else"
                        | "enum"
                        | "extern"
                        | "false"
                        | "fn"
                        | "for"
                        | "if"
                        | "impl"
                        | "in"
                        | "let"
                        | "loop"
                        | "match"
                        | "mod"
                        | "move"
                        | "mut"
                        | "pub"
                        | "ref"
                        | "return"
                        | "self"
                        | "Self"
                        | "static"
                        | "struct"
                        | "super"
                        | "trait"
                        | "true"
                        | "type"
                        | "unsafe"
                        | "use"
                        | "where"
                        | "while"
                ) {
                    "text-violet-300"
                } else if matches!(
                    word,
                    "bool"
                        | "char"
                        | "f32"
                        | "f64"
                        | "i8"
                        | "i16"
                        | "i32"
                        | "i64"
                        | "i128"
                        | "isize"
                        | "str"
                        | "String"
                        | "u8"
                        | "u16"
                        | "u32"
                        | "u64"
                        | "u128"
                        | "usize"
                        | "Vec"
                        | "Option"
                        | "Result"
                ) {
                    "text-sky-300"
                } else if chars.peek().is_some_and(|(_, next)| *next == '!') {
                    "text-cyan-300"
                } else {
                    "text-slate-100"
                };
                tokens.push((word.to_owned(), class));
                continue;
            }
            let class = if current.is_whitespace() {
                "text-slate-100"
            } else if "{}[]()".contains(current) {
                "text-yellow-200"
            } else if ";:,.".contains(current) {
                "text-slate-400"
            } else {
                "text-pink-300"
            };
            tokens.push((current.to_string(), class));
        }
        tokens
    }

    pub(super) struct AnsiSpan {
        pub(super) text: String,
        pub(super) class: String,
        pub(super) style: String,
    }

    /// Convert terminal SGR color sequences to styled, safely escaped UI spans.
    pub(super) fn ansi_spans(output: &str) -> Vec<AnsiSpan> {
        let chars = output.chars().collect::<Vec<_>>();
        let mut spans = Vec::new();
        let mut buffer = String::new();
        let mut color_class = "text-slate-100";
        let mut color_style = String::new();
        let mut bold = false;
        let mut index = 0;

        while index < chars.len() {
            if chars[index] == '\u{1b}' && chars.get(index + 1) == Some(&'[') {
                let sequence_start = index + 2;
                if let Some(relative_end) = chars[sequence_start..]
                    .iter()
                    .position(|character| ('@'..='~').contains(character))
                {
                    let end = sequence_start + relative_end;
                    let final_character = chars[end];
                    if !buffer.is_empty() {
                        spans.push(ansi_span(
                            std::mem::take(&mut buffer),
                            color_class,
                            &color_style,
                            bold,
                        ));
                    }
                    if final_character == 'm' {
                        let parameters = chars[sequence_start..end]
                            .iter()
                            .collect::<String>();
                        apply_ansi_sgr(
                            &parameters,
                            &mut color_class,
                            &mut color_style,
                            &mut bold,
                        );
                    }
                    index = end + 1;
                    continue;
                }
            }
            if chars[index] != '\r' {
                buffer.push(chars[index]);
            }
            index += 1;
        }
        if !buffer.is_empty() {
            spans.push(ansi_span(buffer, color_class, &color_style, bold));
        }
        spans
    }

    fn ansi_span(
        text: String,
        color_class: &str,
        color_style: &str,
        bold: bool,
    ) -> AnsiSpan {
        AnsiSpan {
            text,
            class: if bold {
                format!("{color_class} font-bold")
            } else {
                color_class.to_owned()
            },
            style: color_style.to_owned(),
        }
    }

    fn apply_ansi_sgr(
        parameters: &str,
        color_class: &mut &'static str,
        color_style: &mut String,
        bold: &mut bool,
    ) {
        let codes = if parameters.is_empty() {
            vec![0]
        } else {
            parameters
                .split(';')
                .map(|code| code.parse::<u16>().unwrap_or(0))
                .collect::<Vec<_>>()
        };
        let mut index = 0;
        while index < codes.len() {
            match codes[index] {
                0 => {
                    *color_class = "text-slate-100";
                    color_style.clear();
                    *bold = false;
                }
                1 => *bold = true,
                22 => *bold = false,
                39 => {
                    *color_class = "text-slate-100";
                    color_style.clear();
                }
                30..=37 | 90..=97 => {
                    *color_class = ansi_color_class(codes[index]);
                    color_style.clear();
                }
                38 if codes.get(index + 1) == Some(&5)
                    && codes.get(index + 2).is_some() =>
                {
                    let (class, style) = ansi_256_color(codes[index + 2]);
                    *color_class = class;
                    *color_style = style;
                    index += 2;
                }
                38 if codes.get(index + 1) == Some(&2)
                    && codes.len() > index + 4 =>
                {
                    let red = codes[index + 2].min(255);
                    let green = codes[index + 3].min(255);
                    let blue = codes[index + 4].min(255);
                    *color_class = "text-slate-100";
                    *color_style =
                        format!("color: rgb({red}, {green}, {blue})");
                    index += 4;
                }
                _ => {}
            }
            index += 1;
        }
    }

    fn ansi_color_class(code: u16) -> &'static str {
        match code {
            30 => "text-slate-950",
            31 | 91 => "text-red-400",
            32 | 92 => "text-green-400",
            33 | 93 => "text-yellow-300",
            34 | 94 => "text-blue-400",
            35 | 95 => "text-fuchsia-400",
            36 | 96 => "text-cyan-300",
            37 | 97 => "text-slate-100",
            90 => "text-slate-400",
            _ => "text-slate-100",
        }
    }

    fn ansi_256_color(code: u16) -> (&'static str, String) {
        if code < 16 {
            return (
                ansi_color_class(match code {
                    0 => 30,
                    1 => 31,
                    2 => 32,
                    3 => 33,
                    4 => 34,
                    5 => 35,
                    6 => 36,
                    7 => 37,
                    8 => 90,
                    9 => 91,
                    10 => 92,
                    11 => 93,
                    12 => 94,
                    13 => 95,
                    14 => 96,
                    _ => 97,
                }),
                String::new(),
            );
        }
        let (red, green, blue) = if code < 232 {
            let value = code - 16;
            let channel =
                |value: u16| if value == 0 { 0 } else { 55 + value * 40 };
            (
                channel(value / 36),
                channel((value / 6) % 6),
                channel(value % 6),
            )
        } else {
            let gray = 8 + (code - 232) * 10;
            (gray, gray, gray)
        };
        (
            "text-slate-100",
            format!("color: rgb({red}, {green}, {blue})"),
        )
    }
}
