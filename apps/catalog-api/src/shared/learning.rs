//! HTTP endpoints for browsing and running the trusted Rust Book examples.

use crate::{AppError, internal_error};
use axum::{
    Json,
    extract::{Path, rejection::PathRejection},
};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path as FsPath, PathBuf},
    sync::OnceLock,
    time::Duration,
};
use syn::{Item, spanned::Spanned};
use tokio::process::Command;
use tokio::sync::Semaphore;
use utoipa::ToSchema;

const MAX_CHAPTER_SOURCE_BYTES: usize = 100_000;
const CHAPTER_COMPILE_TIMEOUT: Duration = Duration::from_secs(45);
const CHAPTER_RUN_TIMEOUT: Duration = Duration::from_secs(5);
static EDITED_CHAPTER_SLOTS: OnceLock<Semaphore> = OnceLock::new();

#[derive(Debug, Serialize, ToSchema)]
pub struct ChapterSummary {
    pub number: u8,
    pub title: &'static str,
    pub source_file: &'static str,
    pub source_function: &'static str,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ChapterOutput {
    pub number: u8,
    pub title: String,
    pub output: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RunChapterRequest {
    pub source: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RunAllOutput {
    pub chapters_run: usize,
    pub output: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ChapterSource {
    pub number: u8,
    pub title: String,
    pub source_file: &'static str,
    pub source_function: &'static str,
    pub source: String,
}

#[utoipa::path(
    get,
    path = "/api/v1/learning/chapters",
    responses((status = 200, body = [ChapterSummary])),
    operation_id = "listRustBookChapters",
    tag = "rust-learning"
)]
pub async fn list_chapters() -> Json<Vec<ChapterSummary>> {
    Json(
        rust_simple::book::CHAPTERS
            .iter()
            .map(|chapter| ChapterSummary {
                number: chapter.number,
                title: chapter.title,
                source_file: chapter.source_file,
                source_function: chapter.source_function,
            })
            .collect(),
    )
}

#[utoipa::path(
    get,
    path = "/api/v1/learning/chapters/{number}/source",
    params(("number" = u8, Path, description = "Rust Book chapter number")),
    responses(
        (status = 200, body = ChapterSource),
        (status = 400, body = crate::error::ApiErrorResponse),
        (status = 404, body = crate::error::ApiErrorResponse)
    ),
    operation_id = "getRustBookChapterSource",
    tag = "rust-learning"
)]
pub async fn get_chapter_source(
    path: Result<Path<u8>, PathRejection>,
) -> Result<Json<ChapterSource>, AppError> {
    let Path(number) = path.map_err(AppError::from)?;
    let chapter = rust_simple::book::CHAPTERS
        .iter()
        .find(|chapter| chapter.number == number)
        .ok_or(AppError::NotFound)?;
    let source = chapter_function_source(chapter)?;

    Ok(Json(ChapterSource {
        number,
        title: chapter.title.to_owned(),
        source_file: chapter.source_file,
        source_function: chapter.source_function,
        source,
    }))
}

fn chapter_function_source(
    chapter: &rust_simple::book::Chapter,
) -> Result<String, AppError> {
    let module_source = chapter_module_source(chapter.source_file)?;
    let syntax = syn::parse_file(module_source).map_err(|error| {
        internal_error("parse Rust Book source module", error)
    })?;
    syntax
        .items
        .into_iter()
        .find_map(|item| match item {
            Item::Fn(function)
                if function.sig.ident == chapter.source_function =>
            {
                let start = function.span().start().line.saturating_sub(1);
                let end = function.span().end().line;
                Some(
                    module_source
                        .lines()
                        .skip(start)
                        .take(end.saturating_sub(start))
                        .collect::<Vec<_>>()
                        .join("\n"),
                )
            }
            _ => None,
        })
        .ok_or(AppError::NotFound)
}

fn chapter_module_source(source_file: &str) -> Result<&'static str, AppError> {
    match source_file {
        "src/book/basics.rs" => {
            Ok(include_str!("../../../../src/book/basics.rs"))
        }
        "src/book/advanced.rs" => {
            Ok(include_str!("../../../../src/book/advanced.rs"))
        }
        _ => Err(AppError::NotFound),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/learning/chapters/{number}/run",
    params(("number" = u8, Path, description = "Rust Book chapter number")),
    responses(
        (status = 200, body = ChapterOutput),
        (status = 400, body = crate::error::ApiErrorResponse),
        (status = 404, body = crate::error::ApiErrorResponse)
    ),
    operation_id = "runRustBookChapter",
    tag = "rust-learning"
)]
pub async fn run_one_chapter(
    path: Result<Path<u8>, PathRejection>,
) -> Result<Json<ChapterOutput>, AppError> {
    let Path(number) = path.map_err(AppError::from)?;
    let chapter = rust_simple::book::CHAPTERS
        .iter()
        .find(|chapter| chapter.number == number)
        .ok_or(AppError::NotFound)?;
    let title = chapter.title.to_owned();
    let output = run_trusted_chapter(number).await?;

    Ok(Json(ChapterOutput { number, title, output }))
}

#[utoipa::path(
    post,
    path = "/api/v1/learning/chapters/{number}/run-edited",
    params(("number" = u8, Path, description = "Rust Book chapter number")),
    request_body = RunChapterRequest,
    responses(
        (status = 200, body = ChapterOutput),
        (status = 400, body = crate::error::ApiErrorResponse),
        (status = 404, body = crate::error::ApiErrorResponse),
        (status = 413, body = crate::error::ApiErrorResponse),
        (status = 429, body = crate::error::ApiErrorResponse)
    ),
    operation_id = "runEditedRustBookChapter",
    tag = "rust-learning"
)]
pub async fn run_edited_chapter_endpoint(
    path: Result<Path<u8>, PathRejection>,
    Json(request): Json<RunChapterRequest>,
) -> Result<Json<ChapterOutput>, AppError> {
    let Path(number) = path.map_err(AppError::from)?;
    let chapter = rust_simple::book::CHAPTERS
        .iter()
        .find(|chapter| chapter.number == number)
        .ok_or(AppError::NotFound)?;
    if request.source.len() > MAX_CHAPTER_SOURCE_BYTES {
        return Err(AppError::PayloadTooLarge);
    }
    let title = chapter.title.to_owned();
    let original_source = chapter_function_source(chapter)?;
    let output = if request.source == original_source {
        run_trusted_chapter(number).await?
    } else {
        let _slot = EDITED_CHAPTER_SLOTS
            .get_or_init(|| Semaphore::new(2))
            .try_acquire()
            .map_err(|_| AppError::Conflict)?;
        run_edited_chapter(chapter, &request.source).await?
    };
    Ok(Json(ChapterOutput { number, title, output }))
}

async fn run_trusted_chapter(number: u8) -> Result<String, AppError> {
    tokio::task::spawn_blocking(move || {
        let mut output = Vec::new();
        rust_simple::book::run_chapter(number, &mut output)
            .map_err(std::io::Error::other)?;
        String::from_utf8(output).map_err(std::io::Error::other)
    })
    .await
    .map_err(|error| internal_error("join Rust Book chapter runner", error))?
    .map_err(|error| internal_error("run Rust Book chapter", error))
}

async fn run_edited_chapter(
    chapter: &'static rust_simple::book::Chapter,
    source: &str,
) -> Result<String, AppError> {
    validate_chapter_function(chapter.source_function, source)?;

    let module = chapter_module_source(chapter.source_file)?;
    let (start, end) = {
        let syntax = syn::parse_file(module).map_err(|error| {
            internal_error("parse Rust Book source module", error)
        })?;
        let span = syntax
            .items
            .iter()
            .find_map(|item| match item {
                Item::Fn(function)
                    if function.sig.ident == chapter.source_function =>
                {
                    Some(function.span())
                }
                _ => None,
            })
            .ok_or(AppError::NotFound)?;
        (span.start().line.saturating_sub(1), span.end().line)
    };
    let mut lines = module.lines().map(str::to_owned).collect::<Vec<_>>();
    lines.splice(start..end, source.lines().map(str::to_owned));

    let temp = tempfile::tempdir()
        .map_err(|error| internal_error("create chapter sandbox", error))?;
    std::fs::write(temp.path().join("chapter.rs"), lines.join("\n")).map_err(
        |error| internal_error("write chapter sandbox source", error),
    )?;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root
        .canonicalize()
        .map_err(|error| internal_error("resolve Rust project path", error))?;

    let manifest = format!(
        concat!(
            "[package]\n",
            "name = \"chapter-runner\"\n",
            "version = \"0.0.0\"\n",
            "edition = \"2024\"\n\n",
            "[[bin]]\n",
            "name = \"chapter-runner\"\n",
            "path = \"main.rs\"\n\n",
            "[dependencies]\n",
            "rust-simple = {{ path = {:?} }}\n",
            "tokio = {{ version = \"1\", features = [\"rt\", \"sync\"] }}\n",
        ),
        root.display(),
    );

    std::fs::write(temp.path().join("Cargo.toml"), manifest).map_err(
        |error| internal_error("write chapter sandbox manifest", error),
    )?;

    std::fs::copy(root.join("Cargo.lock"), temp.path().join("Cargo.lock"))
        .map_err(|error| {
            internal_error("copy Rust dependency lockfile", error)
        })?;

    let main = format!(
        concat!(
            "use std::io::Write as _;\n",
            "pub use rust_simple::{{book, collections, geometry, presentation, search, server}};\n",
            "pub use rust_simple::{{Inventory, NewsArticle, Rectangle, ShirtColor, SocialPost, Summary}};\n",
            "type SampleResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;\n",
            "#[path = \"chapter.rs\"]\n",
            "mod chapter;\n",
            "fn main() {{\n",
            "    let mut output = Vec::new();\n",
            "    rust_simple::presentation::write_section_header(&mut output, \"CHAPTER\", usize::from({}u8), \"{}\").expect(\"chapter header failed\");\n",
            "    writeln!(output, \"  📄 Source: {} ({})\").expect(\"chapter metadata failed\");\n",
            "    chapter::{}(&mut output).expect(\"chapter execution failed\");\n",
            "    print!(\"{{}}\", String::from_utf8_lossy(&output));\n",
            "}}\n",
        ),
        chapter.number,
        chapter.title,
        chapter.source_file,
        chapter.source_function,
        chapter.source_function,
    );

    std::fs::write(temp.path().join("main.rs"), main).map_err(|error| {
        internal_error("write chapter sandbox runner", error)
    })?;

    let target_dir = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target")
        });
    let build = tokio::time::timeout(
        CHAPTER_COMPILE_TIMEOUT,
        Command::new("cargo")
            .arg("build")
            .arg("--offline")
            .arg("--quiet")
            .arg("--manifest-path")
            .arg(temp.path().join("Cargo.toml"))
            .arg("--target-dir")
            .arg(&target_dir)
            .current_dir(temp.path())
            .kill_on_drop(true)
            .output(),
    )
    .await
    .map_err(|_| {
        internal_error(
            "compile edited Rust chapter",
            std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "chapter compilation timed out",
            ),
        )
    })?
    .map_err(|error| internal_error("compile edited Rust chapter", error))?;
    if !build.status.success() {
        let diagnostics = String::from_utf8_lossy(&build.stderr);
        return Ok(format!("Compilation failed:\n{diagnostics}"));
    }

    let executable = target_dir.join("debug/chapter-runner");
    let sandbox_executable = temp.path().join("runner");
    std::fs::copy(&executable, &sandbox_executable).map_err(|error| {
        internal_error("prepare chapter sandbox binary", error)
    })?;
    run_in_bubblewrap(temp.path()).await
}

fn validate_chapter_function(
    function_name: &str,
    source: &str,
) -> Result<(), AppError> {
    let edited_function =
        syn::parse_str::<syn::ItemFn>(source).map_err(|error| {
            AppError::validation_field(
                "source",
                &format!("Invalid Rust function: {error}"),
            )
        })?;
    if edited_function.sig.ident != function_name {
        return Err(AppError::validation_field(
            "source",
            "Function name does not match this chapter",
        ));
    }
    Ok(())
}

async fn run_in_bubblewrap(source_dir: &FsPath) -> Result<String, AppError> {
    let stdout_path = source_dir.join("run.stdout");
    let stderr_path = source_dir.join("run.stderr");
    let stdout = std::fs::File::create(&stdout_path).map_err(|error| {
        internal_error("create chapter output capture", error)
    })?;
    let stderr = std::fs::File::create(&stderr_path).map_err(|error| {
        internal_error("create chapter error capture", error)
    })?;
    let mut command = Command::new("bwrap");
    command
        .args([
            "--clearenv",
            "--setenv",
            "PATH",
            "/usr/bin:/bin",
            "--setenv",
            "HOME",
            "/tmp",
            "--unshare-all",
            "--die-with-parent",
            "--ro-bind",
            "/usr",
            "/usr",
            "--ro-bind-try",
            "/bin",
            "/bin",
            "--ro-bind-try",
            "/lib",
            "/lib",
            "--ro-bind-try",
            "/lib64",
            "/lib64",
            "--ro-bind-try",
            "/etc/ld.so.cache",
            "/etc/ld.so.cache",
            "--proc",
            "/proc",
            "--dev",
            "/dev",
            "--size",
            "16777216",
            "--tmpfs",
            "/tmp",
            "--ro-bind",
        ])
        .arg(source_dir)
        .args([
            "/app",
            "--chdir",
            "/app",
            "--",
            "/usr/bin/prlimit",
            "--cpu=3",
            "--as=536870912",
            "--nproc=32",
            "--fsize=1048576",
            "--",
            "/app/runner",
        ])
        .stdout(std::process::Stdio::from(stdout))
        .stderr(std::process::Stdio::from(stderr));
    let mut child = command
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| internal_error("start Rust chapter sandbox", error))?;
    let status = tokio::time::timeout(CHAPTER_RUN_TIMEOUT, child.wait())
        .await
        .map_err(|_| {
            internal_error(
                "run edited Rust chapter",
                std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "chapter execution timed out",
                ),
            )
        })?
        .map_err(|error| {
            internal_error("wait for Rust chapter sandbox", error)
        })?;
    let stderr = std::fs::read_to_string(stderr_path)
        .map_err(|error| internal_error("read chapter error output", error))?;
    if !status.success() {
        return Err(internal_error(
            "run edited Rust chapter in Bubblewrap",
            std::io::Error::other(stderr),
        ));
    }
    std::fs::read_to_string(stdout_path)
        .map_err(|error| internal_error("read Rust chapter output", error))
}

#[utoipa::path(
    post,
    path = "/api/v1/learning/chapters/run-all",
    responses((status = 200, body = RunAllOutput)),
    operation_id = "runAllRustBookChapters",
    tag = "rust-learning"
)]
pub async fn run_all_chapters() -> Result<Json<RunAllOutput>, AppError> {
    let output = tokio::task::spawn_blocking(|| {
        let mut output = Vec::new();
        rust_simple::book::run_all(&mut output)
            .map_err(std::io::Error::other)?;
        String::from_utf8(output).map_err(std::io::Error::other)
    })
    .await
    .map_err(|error| {
        internal_error("join Rust Book all-chapters runner", error)
    })?
    .map_err(|error| internal_error("run all Rust Book chapters", error))?;

    Ok(Json(RunAllOutput {
        chapters_run: rust_simple::book::CHAPTERS.len(),
        output,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_source_modules_are_not_served() {
        assert!(matches!(
            chapter_module_source("src/book/missing.rs"),
            Err(AppError::NotFound)
        ));
    }

    #[test]
    fn edited_function_must_parse_and_keep_its_name() {
        assert!(validate_chapter_function("demo", "fn demo() {}").is_ok());
        assert!(validate_chapter_function("demo", "fn other() {}").is_err());
        assert!(validate_chapter_function("demo", "struct Demo;").is_err());
    }

    #[tokio::test]
    async fn sandbox_without_a_runner_reports_an_internal_error() {
        let empty = tempfile::tempdir().expect("sandbox directory");
        assert!(matches!(
            run_in_bubblewrap(empty.path()).await,
            Err(AppError::Internal(_))
        ));
    }
}
