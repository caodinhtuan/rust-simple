#!/usr/bin/env python3
"""Map changed Catalog source and BDD files to focused browser features."""

import json
import sys
from pathlib import PurePosixPath


ALL_FEATURES = {
    "accessibility",
    "admin",
    "async_reads",
    "categories",
    "crud_errors",
    "customers",
    "dashboard",
    "inventory",
    "locale",
    "lookups",
    "orders",
    "products",
    "shell",
    "source",
    "standard_resources",
}

API_FEATURES = {
    "categories": {"categories", "standard_resources"},
    "customers": {"customers", "standard_resources"},
    "inventory": {"inventory"},
    "named_entities": {"lookups", "standard_resources"},
    "orders": {"orders"},
    "products": {"products"},
    "warehouses": {"inventory", "standard_resources"},
    "learning": {"admin"},
}

WEB_PAGES = {
    "addresses": {"customers", "standard_resources"},
    "brands": {"lookups", "standard_resources"},
    "categories": {"categories", "standard_resources"},
    "customers": {"customers"},
    "dashboard": {"dashboard"},
    "inventory": {"inventory"},
    "orders": {"orders"},
    "performance": {"source"},
    "products": {"products"},
    "source": {"source"},
    "tags": {"lookups", "standard_resources"},
    "warehouses": {"inventory", "standard_resources"},
}


API_SHARED_FEATURES = {
    "product_writes": {"products"},
    "products": {"products"},
    "order_edit": {"orders"},
    "order_creation": {"orders"},
    "learning": {"admin"},
}
API_TEST_SUPPORT_FILES = {"support", "fixtures", "mod", "delay", "slow_motion"}
WEB_CORE_FILES = {
    "api.rs", "api_url.rs", "models.rs", "forms.rs", "formatting.rs", "i18n.rs",
}
WEB_PACKAGE_FILES = {
    "Cargo.toml", "Cargo.lock", "package.json", "package-lock.json", "Trunk.toml", "build.rs",
}
WEB_BDD_SCRIPT_FILES = {
    "test-browser.sh", "test-bdd-platform.sh", "python3", "bdd-env.py", "bdd-ports.py",
    "serve-bdd.py", "changed-bdd-features.py",
}


def features_for_catalog_api_test(path: PurePosixPath) -> set[str]:
    parts = path.parts
    index = parts.index("tests")
    target = PurePosixPath(parts[index + 1]).stem if len(parts) > index + 1 else ""
    return API_FEATURES.get(target, ALL_FEATURES).copy()


def features_for_test_feature(path: PurePosixPath) -> set[str]:
    feature = path.stem
    return {feature} if feature in ALL_FEATURES else set()


def features_for_bdd_module(path: PurePosixPath) -> set[str]:
    name = path.stem
    if name in ALL_FEATURES:
        return {name}
    return ALL_FEATURES.copy() if name in API_TEST_SUPPORT_FILES else set()


def features_for_unversioned_api(parts: tuple[str, ...]) -> set[str]:
    if "shared" not in parts:
        return ALL_FEATURES.copy()
    index = parts.index("shared") + 1
    if index < len(parts) and parts[index] == "models":
        index += 1
    if index >= len(parts):
        return ALL_FEATURES.copy()
    module = PurePosixPath(parts[index]).stem
    if module in API_FEATURES:
        return API_FEATURES[module].copy()
    return API_SHARED_FEATURES.get(module, ALL_FEATURES).copy()


def features_for_versioned_api(parts: tuple[str, ...]) -> set[str]:
    version = next((candidate for candidate in ("v1", "v2") if candidate in parts), None)
    if version is None:
        return features_for_unversioned_api(parts)
    index = parts.index(version) + 1
    if index >= len(parts):
        return ALL_FEATURES.copy()
    module = PurePosixPath(parts[index]).stem
    if module in API_FEATURES:
        return API_FEATURES[module].copy()
    return ALL_FEATURES.copy()


def features_for_catalog_web(path: PurePosixPath, parts: tuple[str, ...]) -> set[str]:
    if "pages" in parts:
        index = parts.index("pages") + 1
        if index < len(parts):
            return WEB_PAGES.get(parts[index], ALL_FEATURES).copy()
    if "components" in parts or "app" in parts:
        return ALL_FEATURES.copy()
    return ALL_FEATURES.copy() if path.name in WEB_CORE_FILES else set()


def features_for_test_path(path: PurePosixPath, parts: tuple[str, ...]) -> set[str]:
    if "tests" in parts and "features" in parts:
        return features_for_test_feature(path)
    if "tests" in parts and "bdd" in parts:
        return features_for_bdd_module(path)
    if "tests" in parts and (path.name == "catalog_web.rs" or "catalog_web" in parts):
        return ALL_FEATURES.copy()
    return set()


def is_project_configuration(path: PurePosixPath, parts: tuple[str, ...]) -> bool:
    return (
        (len(parts) == 1 and path.name.startswith("Cargo."))
        or parts[:2] == (".github", "workflows")
        or (parts[:2] == ("apps", "catalog-web") and path.name in WEB_PACKAGE_FILES)
        or (parts[:3] == ("apps", "catalog-web", "scripts") and path.name in WEB_BDD_SCRIPT_FILES)
        or (parts[:2] == ("apps", "catalog-api") and "catalog-api" in parts and "tests" not in parts)
    )


def features_for_non_source(path: PurePosixPath, parts: tuple[str, ...]) -> set[str]:
    if is_project_configuration(path, parts):
        return ALL_FEATURES.copy()
    return features_for_test_path(path, parts)


def features_for(path: PurePosixPath) -> set[str]:
    parts = path.parts
    if "catalog-api" in parts and "tests" in parts:
        return features_for_catalog_api_test(path)
    if "src" not in parts:
        return features_for_non_source(path, parts)
    if "catalog-api" in parts:
        return features_for_versioned_api(parts)
    if "catalog-web" in parts:
        return features_for_catalog_web(path, parts)
    return set()


def main() -> None:
    if sys.argv[1:] == ["--all"]:
        names = sorted(ALL_FEATURES)
        print(json.dumps(names))
        print(",".join(names))
        return
    changed = {PurePosixPath(value.strip()) for value in sys.stdin if value.strip()}
    selected = set().union(*(features_for(path) for path in changed)) if changed else set()
    names = sorted(selected)
    print(json.dumps(names))
    print(",".join(names))


if __name__ == "__main__":
    main()
