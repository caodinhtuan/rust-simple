//! Runtime localization resources and validation for the browser UI.

use fluent_bundle::{FluentArgs, FluentResource, concurrent::FluentBundle};
#[cfg(target_arch = "wasm32")]
use leptos::prelude::*;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use unic_langid::LanguageIdentifier;

/// Fluent message bundle safe to keep in shared reactive state.
pub type LocaleBundle = FluentBundle<FluentResource>;

/// A locale offered by the static translation manifest.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct LocaleOption {
    /// Canonical BCP 47 language tag and FTL filename stem.
    pub id: String,
    /// Language name displayed in its own language in the selector.
    pub native_name: String,
}

/// Runtime-discovered locale list; adding a locale does not add a Rust enum case.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct LocaleManifest {
    /// Locale to use when no saved selection is available.
    pub default: String,
    /// Languages published alongside the frontend static assets.
    pub locales: Vec<LocaleOption>,
}

impl LocaleManifest {
    /// Parse and validate the manifest before using any locale ID as a URL path.
    pub fn parse(json: &str) -> Result<Self, String> {
        let manifest: Self = serde_json::from_str(json).map_err(|error| {
            format!("Invalid locale manifest JSON: {error}")
        })?;
        if manifest.locales.is_empty() {
            return Err(
                "Locale manifest must contain at least one locale".to_owned()
            );
        }

        let mut seen = HashSet::new();
        for locale in &manifest.locales {
            validate_locale_id(&locale.id)?;
            if locale.native_name.trim().is_empty() {
                return Err(format!(
                    "Locale {} has an empty native name",
                    locale.id
                ));
            }
            if !seen.insert(locale.id.as_str()) {
                return Err(format!("Duplicate locale ID: {}", locale.id));
            }
        }

        validate_locale_id(&manifest.default)?;
        if !seen.contains(manifest.default.as_str()) {
            return Err(format!(
                "Default locale {} is not in the locale list",
                manifest.default
            ));
        }

        Ok(manifest)
    }

    /// Check whether a saved language tag is currently published.
    pub fn contains(&self, locale_id: &str) -> bool {
        self.locales.iter().any(|locale| locale.id == locale_id)
    }
}

/// Reject path syntax and malformed/non-canonical tags before constructing URLs.
pub fn validate_locale_id(locale_id: &str) -> Result<(), String> {
    if locale_id.is_empty()
        || !locale_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        return Err(format!("Invalid locale ID: {locale_id}"));
    }

    let parsed = locale_id
        .parse::<LanguageIdentifier>()
        .map_err(|_| format!("Invalid language tag: {locale_id}"))?;
    if parsed != locale_id {
        return Err(format!("Locale ID must be canonical: {locale_id}"));
    }

    Ok(())
}

/// Parse one external Fluent resource into a locale-specific runtime bundle.
pub fn parse_bundle(
    locale_id: &str,
    source: String,
) -> Result<LocaleBundle, String> {
    validate_locale_id(locale_id)?;
    let language = locale_id
        .parse::<LanguageIdentifier>()
        .map_err(|_| format!("Invalid language tag: {locale_id}"))?;
    let resource = FluentResource::try_new(source).map_err(|(_, errors)| {
        format!("Could not parse {locale_id} translation resource: {errors:?}")
    })?;

    let mut bundle = LocaleBundle::new_concurrent(vec![language]);
    bundle.add_resource(resource).map_err(|errors| {
        format!("Invalid {locale_id} translation resource: {errors:?}")
    })?;
    Ok(bundle)
}

/// Resolve a message from the selected locale, then from the English source.
pub fn format_message(
    locale_id: &str,
    message_id: &str,
    arguments: &[(&str, String)],
    bundles: &HashMap<String, Arc<LocaleBundle>>,
) -> Option<String> {
    format_message_inner(locale_id, message_id, arguments, None, bundles)
}

/// Keep the plural operand numeric; display text can be passed separately.
pub fn format_count_message(
    locale_id: &str,
    message_id: &str,
    count: i64,
    arguments: &[(&str, String)],
    bundles: &HashMap<String, Arc<LocaleBundle>>,
) -> Option<String> {
    format_message_inner(locale_id, message_id, arguments, Some(count), bundles)
}

fn format_message_inner(
    locale_id: &str,
    message_id: &str,
    arguments: &[(&str, String)],
    count: Option<i64>,
    bundles: &HashMap<String, Arc<LocaleBundle>>,
) -> Option<String> {
    let mut fluent_arguments = FluentArgs::new();
    for (name, value) in arguments {
        fluent_arguments.set(*name, value.as_str());
    }
    if let Some(count) = count {
        fluent_arguments.set("count", count);
    }
    for candidate in [locale_id, "en"] {
        let translation = bundles.get(candidate).and_then(|bundle| {
            bundle
                .get_message(message_id)
                .and_then(|message| message.value())
                .map(|pattern| (bundle, pattern))
        });
        if let Some((bundle, pattern)) = translation {
            let mut errors = Vec::new();
            let text = bundle.format_pattern(
                pattern,
                Some(&fluent_arguments),
                &mut errors,
            );
            if errors.is_empty() {
                return Some(text.into_owned());
            }
        }
        #[cfg(all(target_arch = "wasm32", debug_assertions))]
        report_error(&format!(
            "Missing or invalid {candidate} translation: {message_id}"
        ));
        if candidate == "en" {
            break;
        }
    }
    None
}

/// Reactive localization state shared by the app shell and every resource page.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy)]
pub struct I18n {
    locale: leptos::prelude::RwSignal<String>,
    locales: leptos::prelude::RwSignal<Vec<LocaleOption>>,
    bundles: leptos::prelude::RwSignal<HashMap<String, Arc<LocaleBundle>>>,
    ready: leptos::prelude::RwSignal<bool>,
    boot_error: leptos::prelude::RwSignal<Option<String>>,
    switch_error: leptos::prelude::RwSignal<bool>,
    switch_generation: leptos::prelude::RwSignal<u64>,
}

#[cfg(target_arch = "wasm32")]
impl I18n {
    /// Create the initial state with English as a temporary safe selection.
    pub fn new() -> Self {
        Self {
            locale: leptos::prelude::RwSignal::new("en".to_owned()),
            locales: leptos::prelude::RwSignal::new(Vec::new()),
            bundles: leptos::prelude::RwSignal::new(HashMap::new()),
            ready: leptos::prelude::RwSignal::new(false),
            boot_error: leptos::prelude::RwSignal::new(None),
            switch_error: leptos::prelude::RwSignal::new(false),
            switch_generation: leptos::prelude::RwSignal::new(0),
        }
    }

    /// Load the runtime manifest, source fallback, and saved locale bundle.
    pub async fn initialize(&self) {
        const ENGLISH_ONLY: &str = r#"{"default":"en","locales":[
            {"id":"en","native_name":"English"},
            {"id":"vi","native_name":"Tiếng Việt"}
        ]}"#;
        let manifest_result = fetch_text(locale_manifest_path())
            .await
            .and_then(|json| LocaleManifest::parse(&json));
        let manifest = match manifest_result {
            Ok(manifest) => manifest,
            Err(error) => {
                report_error(&error);
                self.boot_error.set(Some(error));
                LocaleManifest::parse(ENGLISH_ONLY)
                    .expect("built-in fallback manifest is valid")
            }
        };
        let saved_locale = browser_storage().and_then(|storage| {
            storage.get_item("catalog-locale").ok().flatten()
        });
        let selected = saved_locale
            .filter(|locale| manifest.contains(locale))
            .unwrap_or_else(|| manifest.default.clone());
        self.locales.set(manifest.locales);

        if let Err(error) = self.load_bundle("en").await {
            report_error(&error);
            self.boot_error.set(Some(error));
            self.bundles.update(|bundles| {
                bundles.insert(
                    "en".to_owned(),
                    Arc::new(
                        parse_bundle(
                            "en",
                            include_str!("../public/locales/en.ftl").to_owned(),
                        )
                        .expect("embedded English translations must be valid"),
                    ),
                );
            });
        }

        let selected_result = match selected.as_str() {
            "en" => Ok(()),
            "vi" => match self.load_bundle("vi").await {
                Ok(()) => Ok(()),
                Err(error) => {
                    report_error(&error);
                    self.boot_error.set(Some(error));
                    self.bundles.update(|bundles| {
                        bundles.insert(
                            "vi".to_owned(),
                            Arc::new(
                                parse_bundle(
                                    "vi",
                                    include_str!("../public/locales/vi.ftl").to_owned(),
                                )
                                .expect("embedded Vietnamese translations must be valid"),
                            ),
                        );
                    });
                    Ok(())
                }
            },
            _ => self.load_bundle(&selected).await,
        };
        if let Err(error) = selected_result {
            report_error(&error);
            self.boot_error.set(Some(error));
            self.locale.set("en".to_owned());
            self.persist_locale("en");
            self.ready.set(true);
            return;
        }

        self.locale.set(selected.clone());
        self.persist_locale(&selected);
        self.ready.set(true);
    }

    /// Read the active locale reactively from a Leptos view or effect.
    pub fn locale(&self) -> String {
        self.locale.get()
    }

    /// Read the available languages reactively for the locale selector.
    pub fn locales(&self) -> Vec<LocaleOption> {
        self.locales.get()
    }

    /// Whether the source catalog is available for safe rendering.
    pub fn has_source(&self) -> bool {
        self.bundles.with(|bundles| bundles.contains_key("en"))
    }

    /// Return whether initial runtime catalogs are ready to render.
    pub fn is_ready(&self) -> bool {
        self.ready.get()
    }

    /// Return an optional startup warning when the manifest or selected resource failed.
    pub fn boot_error(&self) -> Option<String> {
        self.boot_error.get()
    }

    /// Translate a message ID using the selected bundle and English fallback.
    pub fn text(&self, message_id: &str) -> String {
        self.text_with_args(message_id, &[])
    }

    /// Translate a message with named Fluent arguments.
    pub fn text_with_args(
        &self,
        message_id: &str,
        arguments: &[(&str, String)],
    ) -> String {
        let locale = self.locale.get();
        let bundles = self.bundles.get();
        match format_message(&locale, message_id, arguments, &bundles) {
            Some(text) => text,
            None => {
                report_error(&format!(
                    "Missing or invalid translation message: {message_id}"
                ));
                message_id.to_owned()
            }
        }
    }

    /// Format a count for a locale tracked by the caller without parsing localized numbers.
    pub fn text_with_count(
        &self,
        locale: &str,
        message_id: &str,
        count: i64,
        arguments: &[(&str, String)],
    ) -> String {
        format_count_message(
            locale,
            message_id,
            count,
            arguments,
            &self.bundles.get_untracked(),
        )
        .unwrap_or_else(|| message_id.to_owned())
    }

    /// A failed switch preserves the active bundle and exposes a localized warning.
    pub fn switch_failed(&self) -> bool {
        self.switch_error.get()
    }

    /// Translate known protocol errors at render time; unknown server diagnostics remain data.
    pub fn error_text(&self, message: &str) -> String {
        if message.contains("NetworkError")
            || message.contains("Failed to fetch")
        {
            return self.text("ui-error-network");
        }
        if let Some(details) = message.strip_prefix("Insufficient stock: ") {
            return format!(
                "{} {details}",
                self.text("ui-error-insufficient-stock")
            );
        }
        if let Some(fields) = message.strip_prefix("Invalid input: ") {
            let fields = fields
                .split("; ")
                .map(|detail| {
                    if let Some((field, value)) = detail.split_once(": ") {
                        let key =
                            crate::pages::crud::helpers::field_label_key(field);
                        let label = if key == "ui-column-default" {
                            field.to_owned()
                        } else {
                            self.text(key)
                        };
                        self.text_with_args(
                            "ui-field-error",
                            &[
                                ("field", label),
                                ("message", self.error_text(value)),
                            ],
                        )
                    } else {
                        detail.to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join("; ");
            return self.text_with_args(
                "ui-validation-summary",
                &[
                    ("message", self.text("ui-error-validation")),
                    ("fields", fields),
                ],
            );
        }
        if let Some(status) = message
            .strip_prefix("API request failed (HTTP ")
            .and_then(|s| s.strip_suffix(')'))
        {
            return self.text_with_args(
                "ui-api-request-failed-http",
                &[("status", status.to_owned())],
            );
        }
        let key = match message {
            "Invalid input" => "ui-error-validation",
            "Record not found" | "Route not found" => "ui-error-not-found",
            "Conflict" => "ui-error-conflict",
            "Resource is inactive" => "ui-error-resource-inactive",
            "Insufficient stock" => "ui-error-insufficient-stock",
            "Invalid order state" => "ui-error-invalid-order-state",
            "Database is busy" => "ui-error-database-busy",
            "Internal server error" => "ui-error-server",
            "Request timed out. Retry to reload." => "ui-error-timeout",
            "Invalid JSON"
            | "Invalid path"
            | "Invalid query"
            | "Unsupported media type"
            | "Method not allowed" => "ui-error-invalid-request",
            "Payload too large" => "ui-error-payload-large",
            "Idempotency key conflict" => "ui-error-idempotency",
            "Inventory capacity exceeded" => "ui-error-inventory-capacity",
            "must not be blank" => "ui-validation-blank",
            "must be a positive integer" => "ui-validation-positive",
            "must be a non-negative integer" => "ui-validation-nonnegative",
            "must contain 3 to 32 ASCII letters, digits, or hyphens" => {
                "ui-validation-code"
            }
            "must contain 1 to 200 characters" => "ui-validation-name-200",
            "must contain 1 to 100 characters" => "ui-validation-name-100",
            "must contain at most 100 characters" => "ui-validation-max-100",
            "must contain at most 1000 characters" => "ui-validation-max-1000",
            "must be active or inactive" => "ui-validation-status",
            "must be a valid ASCII email address"
            | "local and domain parts must not be empty" => {
                "ui-validation-email"
            }
            _ => return message.to_owned(),
        };
        self.text(key)
    }

    /// Load and select a published locale without reloading the page.
    pub async fn select_locale(&self, locale_id: String) -> Result<(), String> {
        if !self
            .locales
            .get_untracked()
            .iter()
            .any(|locale| locale.id == locale_id)
        {
            return Err(format!("Locale is not published: {locale_id}"));
        }

        self.switch_error.set(false);
        let generation = self.switch_generation.get_untracked().wrapping_add(1);
        self.switch_generation.set(generation);
        if !self.bundles.get_untracked().contains_key(&locale_id) {
            let bundle = match download_bundle(&locale_id).await {
                Ok(bundle) => Arc::new(bundle),
                Err(error) => {
                    if self.switch_generation.get_untracked() == generation {
                        self.switch_error.set(true);
                    }
                    return Err(error);
                }
            };
            if self.switch_generation.get_untracked() != generation {
                return Ok(());
            }
            self.bundles.update(|bundles| {
                bundles.insert(locale_id.clone(), bundle);
            });
        }
        if self.switch_generation.get_untracked() == generation {
            self.locale.set(locale_id.clone());
            self.persist_locale(&locale_id);
        }
        Ok(())
    }

    async fn load_bundle(&self, locale_id: &str) -> Result<(), String> {
        if self.bundles.get_untracked().contains_key(locale_id) {
            return Ok(());
        }
        let bundle = Arc::new(download_bundle(locale_id).await?);
        self.bundles.update(|bundles| {
            bundles.insert(locale_id.to_owned(), bundle);
        });
        Ok(())
    }

    fn persist_locale(&self, locale_id: &str) {
        let Some(storage) = browser_storage() else {
            return;
        };
        if let Err(error) = storage.set_item("catalog-locale", locale_id) {
            report_error(&format!(
                "Could not save locale preference: {error:?}"
            ));
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_text(path: &str) -> Result<String, String> {
    let response = gloo_net::http::Request::get(path)
        // Mutable locale filenames must observe asset-only deployments on reload.
        // Parsed bundles still remain cached for this app lifetime.
        .cache(web_sys::RequestCache::NoStore)
        .send()
        .await
        .map_err(|error| format!("Could not fetch {path}: {error}"))?;
    if !response.ok() {
        return Err(format!(
            "Could not fetch {path}: HTTP {}",
            response.status()
        ));
    }
    response
        .text()
        .await
        .map_err(|error| format!("Could not read {path}: {error}"))
}

#[cfg(target_arch = "wasm32")]
async fn download_bundle(locale_id: &str) -> Result<LocaleBundle, String> {
    validate_locale_id(locale_id)?;
    let path = locale_bundle_path(locale_id);
    parse_bundle(locale_id, fetch_text(&path).await?)
}

fn locale_manifest_path() -> &'static str {
    "/locales/manifest.json"
}

fn locale_bundle_path(locale_id: &str) -> String {
    format!("/locales/{locale_id}.ftl")
}

#[cfg(target_arch = "wasm32")]
fn browser_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

#[cfg(target_arch = "wasm32")]
fn report_error(message: &str) {
    web_sys::console::error_1(&message.into());
}

#[cfg(test)]
mod tests {
    use super::{
        LocaleManifest, LocaleOption, format_message, locale_bundle_path,
        locale_manifest_path, parse_bundle,
    };
    use std::collections::{HashMap, HashSet};
    use std::sync::Arc;

    const VALID_MANIFEST: &str = r#"{
        "default": "en",
        "locales": [
            { "id": "en", "native_name": "English" },
            { "id": "vi", "native_name": "Tiếng Việt" }
        ]
    }"#;
    const ENGLISH_CATALOG: &str = include_str!("../public/locales/en.ftl");
    const VIETNAMESE_CATALOG: &str = include_str!("../public/locales/vi.ftl");

    fn message_ids(source: &str) -> HashSet<&str> {
        source
            .lines()
            .filter_map(|line| line.split_once('=').map(|(id, _)| id.trim()))
            .filter(|id| !id.is_empty())
            .collect()
    }

    #[test]
    fn shipped_catalogs_parse_and_have_matching_message_ids() {
        parse_bundle("en", ENGLISH_CATALOG.to_owned()).unwrap();
        parse_bundle("vi", VIETNAMESE_CATALOG.to_owned()).unwrap();
        assert_eq!(
            message_ids(ENGLISH_CATALOG),
            message_ids(VIETNAMESE_CATALOG)
        );
    }

    #[test]
    fn literal_translation_calls_exist_in_the_english_catalog() {
        let ids = message_ids(ENGLISH_CATALOG);
        fn collect(path: &std::path::Path, sources: &mut Vec<String>) {
            for entry in std::fs::read_dir(path).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    collect(&path, sources);
                } else if path
                    .extension()
                    .is_some_and(|extension| extension == "rs")
                    && path.file_name().unwrap() != "i18n.rs"
                {
                    sources.push(std::fs::read_to_string(path).unwrap());
                }
            }
        }
        let mut sources = Vec::new();
        collect(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut sources,
        );
        for source in sources {
            for literal in source.split('"').skip(1).step_by(2) {
                if (literal.starts_with("ui-") || literal.starts_with("field-"))
                    && literal.bytes().all(|c| {
                        c.is_ascii_lowercase()
                            || c.is_ascii_digit()
                            || c == b'-'
                    })
                {
                    assert!(
                        ids.contains(literal),
                        "missing translation ID: {literal}"
                    );
                }
            }
        }
    }

    #[test]
    fn parses_manifest_and_runtime_locale_ids() {
        let manifest = LocaleManifest::parse(VALID_MANIFEST).unwrap();

        assert_eq!(manifest.default, "en");
        assert!(manifest.contains("vi"));
        assert!(!manifest.contains("fr"));
    }

    #[test]
    fn locale_resources_resolve_from_the_site_root_on_nested_routes() {
        assert_eq!(locale_manifest_path(), "/locales/manifest.json");
        assert_eq!(locale_bundle_path("vi"), "/locales/vi.ftl");
    }

    #[test]
    fn rejects_invalid_manifest_shapes_and_locale_paths() {
        let invalid_manifests = [
            "not json",
            r#"{"default":"en","locales":[]}"#,
            r#"{"default":"fr","locales":[{"id":"en","native_name":"English"}]}"#,
            r#"{"default":"en","locales":[{"id":"en","native_name":"English"},{"id":"en","native_name":"English"}]}"#,
            r#"{"default":"en","locales":[{"id":"en","native_name":"  "}]}"#,
            r#"{"default":"../en","locales":[{"id":"../en","native_name":"English"}]}"#,
            r#"{"default":"en","locales":[{"id":"en/../../x","native_name":"English"}]}"#,
            r#"{"default":"en_US","locales":[{"id":"en_US","native_name":"English"}]}"#,
        ];

        for manifest in invalid_manifests {
            assert!(LocaleManifest::parse(manifest).is_err(), "{manifest}");
        }
    }

    #[test]
    fn formats_fluent_arguments_and_falls_back_per_message_to_english() {
        let english = Arc::new(
            parse_bundle(
                "en",
                "welcome = Welcome, { $name }!\nitems = { $count } items"
                    .to_owned(),
            )
            .unwrap(),
        );
        let french = Arc::new(
            parse_bundle("fr", "welcome = Bonjour, { $name } !".to_owned())
                .unwrap(),
        );
        let bundles = HashMap::from([
            ("en".to_owned(), english),
            ("fr".to_owned(), french),
        ]);

        assert_eq!(
            format_message(
                "fr",
                "welcome",
                &[("name", "Tuan".to_owned())],
                &bundles
            ),
            Some("Bonjour, \u{2068}Tuan\u{2069} !".to_owned())
        );
        assert_eq!(
            format_message(
                "fr",
                "items",
                &[("count", "3".to_owned())],
                &bundles
            ),
            Some("\u{2068}3\u{2069} items".to_owned())
        );
    }

    #[test]
    fn rejects_duplicate_messages_and_malformed_resources() {
        for source in ["save = Save\nsave = Again", "broken = {"] {
            assert!(parse_bundle("en", source.to_owned()).is_err());
        }
    }

    #[test]
    fn invalid_selected_message_falls_back_to_source() {
        let bundles = HashMap::from([
            (
                "en".to_owned(),
                Arc::new(parse_bundle("en", "save = Save".to_owned()).unwrap()),
            ),
            (
                "vi".to_owned(),
                Arc::new(
                    parse_bundle("vi", "save = { missing }".to_owned())
                        .unwrap(),
                ),
            ),
        ]);
        assert_eq!(
            format_message("vi", "save", &[], &bundles).as_deref(),
            Some("Save")
        );
    }

    #[test]
    fn numeric_plurals_and_string_selects_work_in_both_catalogs() {
        let bundles = HashMap::from([
            (
                "en".to_owned(),
                Arc::new(
                    parse_bundle("en", ENGLISH_CATALOG.to_owned()).unwrap(),
                ),
            ),
            (
                "vi".to_owned(),
                Arc::new(
                    parse_bundle("vi", VIETNAMESE_CATALOG.to_owned()).unwrap(),
                ),
            ),
        ]);
        for (locale, count, expected) in [
            ("en", 1, "record"),
            ("en", 2, "records"),
            ("vi", 1, "bản ghi"),
            ("vi", 2, "bản ghi"),
        ] {
            let text = super::format_count_message(
                locale,
                "ui-pagination-records",
                count,
                &[("visible", count.to_string()), ("total", "12".to_owned())],
                &bundles,
            )
            .unwrap();
            assert!(text.contains(expected), "{text}");
            if locale == "en" && count == 1 {
                assert!(!text.contains("records"));
            }
        }
        for (locale, expected) in [("en", "Edit"), ("vi", "Chỉnh sửa")] {
            let text = format_message(
                locale,
                "ui-record-form-title",
                &[
                    ("mode", "edit".to_owned()),
                    ("resource", "Books".to_owned()),
                ],
                &bundles,
            )
            .unwrap();
            assert!(text.contains(expected), "{text}");
        }
    }

    #[test]
    fn third_locale_is_data_driven_without_a_rust_locale_variant() {
        let manifest = LocaleManifest {
            default: "en".to_owned(),
            locales: vec![
                LocaleOption {
                    id: "en".to_owned(),
                    native_name: "English".to_owned(),
                },
                LocaleOption {
                    id: "fr".to_owned(),
                    native_name: "Français".to_owned(),
                },
            ],
        };
        let french = Arc::new(
            parse_bundle("fr", "save = Enregistrer".to_owned()).unwrap(),
        );
        let english =
            Arc::new(parse_bundle("en", "save = Save".to_owned()).unwrap());
        let bundles = HashMap::from([
            ("en".to_owned(), english),
            ("fr".to_owned(), french),
        ]);

        assert!(manifest.contains("fr"));
        assert_eq!(
            format_message("fr", "save", &[], &bundles),
            Some("Enregistrer".to_owned())
        );
    }
}
