//! Loading source manifest entries and selected source text.

use super::model::{BookChapter, ChapterSource, SourceFile, SourceManifest};
use crate::{api, i18n::I18n};
use gloo_net::http::Request;
use leptos::prelude::*;
use leptos::task::spawn_local;

/// Load runnable samples from the static manifest and the Rust Book API.
pub(super) async fn load_source_catalog(
    i18n: I18n,
) -> Result<(Vec<SourceFile>, Option<String>, Option<bool>), String> {
    let response = Request::get("/source/manifest.json").send().await.map_err(
        |error| {
            i18n.text_with_args(
                "ui-source-index-fetch",
                &[("error", error.to_string())],
            )
        },
    )?;
    if !response.ok() {
        return Err(i18n.text_with_args(
            "ui-source-index-http",
            &[("status", response.status().to_string())],
        ));
    }

    let manifest =
        response.json::<SourceManifest>().await.map_err(|error| {
            i18n.text_with_args(
                "ui-source-index-read",
                &[("error", error.to_string())],
            )
        })?;
    let mut source_files = manifest.files;
    // A production/admin API intentionally omits learning routes. Probe this
    // optional capability without the generic API helper emitting an error toast.
    let chapters = load_book_chapters().await;
    let chapter_available = chapters.as_ref().ok().map(Option::is_some);
    let chapter_error =
        match chapters {
            Ok(Some(chapters)) => {
                for chapter in chapters {
                    if let Some(source) =
                        manifest.book_sources.iter().find(|source| {
                            source.source_path == chapter.source_file
                        })
                    {
                        source_files.push(SourceFile {
                            id: format!("chapter-{:02}", chapter.number),
                            path: source.path.clone(),
                            source_path: source.source_path.clone(),
                            group: "Rust Book".to_owned(),
                            name: format!(
                                "{:02} - {}",
                                chapter.number, chapter.title
                            ),
                            source_function: Some(chapter.source_function),
                            run_chapter: Some(chapter.number),
                        });
                    }
                }
                None
            }
            Ok(None) => None,
            Err(error) => Some(i18n.text_with_args(
                "ui-source-chapters-fetch",
                &[("error", error)],
            )),
        };

    Ok((source_files, chapter_error, chapter_available))
}

async fn load_book_chapters() -> Result<Option<Vec<BookChapter>>, String> {
    let response = Request::get(&api::url("/learning/chapters"))
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if response.status() == 404 {
        return Ok(None);
    }
    if !response.ok() {
        return Err(format!("HTTP {}", response.status()));
    }
    response
        .json()
        .await
        .map(Some)
        .map_err(|error| error.to_string())
}

/// Fetch the selected file, ignoring a response if a newer selection exists.
#[allow(clippy::too_many_arguments)] // Explicit page-owned signals and translator, no ambient async context.
pub(super) fn load_source_file(
    file: SourceFile,
    selected: RwSignal<Option<SourceFile>>,
    source_text: RwSignal<String>,
    original_source_text: RwSignal<String>,
    error: RwSignal<String>,
    loading: RwSignal<bool>,
    generation: RwSignal<u64>,
    run_output: RwSignal<String>,
    i18n: I18n,
) {
    let path = format!("/source/{}", file.path);
    let chapter_number = file.run_chapter;
    let request_generation = generation.get_untracked().wrapping_add(1);
    generation.set(request_generation);
    selected.set(Some(file));
    source_text.set(String::new());
    original_source_text.set(String::new());
    error.set(String::new());
    run_output.set(String::new());
    loading.set(true);

    spawn_local(async move {
        let result = if let Some(number) = chapter_number {
            api::get::<ChapterSource>(&format!(
                "/learning/chapters/{number}/source"
            ))
            .await
            .map(|chapter| chapter.source)
        } else {
            fetch_raw_source(&path, i18n).await
        };
        if generation.get_untracked() == request_generation {
            match result {
                Ok(text) => {
                    source_text.set(text.clone());
                    original_source_text.set(text);
                }
                Err(load_error) => error.set(load_error),
            }
            loading.set(false);
        }
    });
}

pub(super) async fn fetch_raw_source(
    path: &str,
    i18n: I18n,
) -> Result<String, String> {
    match Request::get(path).send().await {
        Ok(response) if response.ok() => {
            response.text().await.map_err(|load_error| {
                i18n.text_with_args(
                    "ui-source-file-read",
                    &[("error", load_error.to_string())],
                )
            })
        }
        Ok(response) => Err(i18n.text_with_args(
            "ui-source-file-http",
            &[("status", response.status().to_string())],
        )),
        Err(load_error) => Err(i18n.text_with_args(
            "ui-source-file-fetch",
            &[("error", load_error.to_string())],
        )),
    }
}
