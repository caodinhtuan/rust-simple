//! Manifest and API response types used by the source browser.

use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(super) struct SourceFile {
    pub(super) id: String,
    pub(super) path: String,
    pub(super) source_path: String,
    pub(super) group: String,
    pub(super) name: String,
    #[serde(default)]
    pub(super) source_function: Option<String>,
    #[serde(default)]
    pub(super) run_chapter: Option<u8>,
}

#[derive(Debug, Deserialize)]
pub(super) struct SourceManifest {
    pub(super) files: Vec<SourceFile>,
    #[serde(default)]
    pub(super) book_sources: Vec<BookSource>,
}

#[derive(Debug, Deserialize)]
pub(super) struct BookSource {
    pub(super) path: String,
    pub(super) source_path: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct BookChapter {
    pub(super) number: u8,
    pub(super) title: String,
    pub(super) source_file: String,
    pub(super) source_function: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct ChapterOutput {
    pub(super) number: u8,
    pub(super) title: String,
    pub(super) output: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct ChapterSource {
    pub(super) source: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct RunAllOutput {
    pub(super) chapters_run: usize,
    pub(super) output: String,
}
