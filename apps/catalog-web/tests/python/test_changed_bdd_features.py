import contextlib
import importlib.util
import io
from pathlib import PurePosixPath
from pathlib import Path
import sys
import unittest


SCRIPT = Path(__file__).resolve().parents[2] / "scripts" / "changed-bdd-features.py"
SPEC = importlib.util.spec_from_file_location("changed_bdd_features", SCRIPT)
changed_bdd_features = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(changed_bdd_features)


class ChangedBddFeaturesTests(unittest.TestCase):
    def assert_features(self, path, expected):
        self.assertEqual(changed_bdd_features.features_for(PurePosixPath(path)), expected)

    def test_catalog_api_test_files_select_the_related_feature(self):
        self.assert_features("apps/catalog-api/tests/products.rs", {"products"})
        self.assert_features("apps/catalog-api/tests/v2/products.rs", changed_bdd_features.ALL_FEATURES)
        self.assert_features("apps/catalog-api/tests/v2/other.rs", changed_bdd_features.ALL_FEATURES)

    def test_feature_and_bdd_files_select_known_or_all_features(self):
        self.assert_features("apps/catalog-web/tests/features/orders.feature", {"orders"})
        self.assert_features("apps/catalog-web/tests/features/unknown.feature", set())
        self.assert_features("apps/catalog-web/tests/bdd/products.rs", {"products"})
        self.assert_features("apps/catalog-web/tests/bdd/support.rs", changed_bdd_features.ALL_FEATURES)
        self.assert_features("apps/catalog-web/tests/bdd/unknown.rs", set())

    def test_catalog_api_and_browser_integration_tests_select_all_features(self):
        self.assert_features("apps/catalog-api/src/app.rs", changed_bdd_features.ALL_FEATURES)
        self.assert_features("apps/catalog-web/tests/catalog_web.rs", changed_bdd_features.ALL_FEATURES)
        self.assert_features("apps/catalog-web/tests/catalog_web/helpers.rs", changed_bdd_features.ALL_FEATURES)

    def test_root_workflow_and_catalog_web_configuration_select_all_features(self):
        for path in (
            "Cargo.toml",
            ".github/workflows/catalog-web-bdd.yml",
            "apps/catalog-web/Cargo.toml",
            "apps/catalog-web/package-lock.json",
            "apps/catalog-web/Trunk.toml",
            "apps/catalog-web/build.rs",
            "apps/catalog-web/scripts/bdd-env.py",
        ):
            with self.subTest(path=path):
                self.assert_features(path, changed_bdd_features.ALL_FEATURES)
        self.assert_features("docs/readme.md", set())

    def test_catalog_api_versions_and_shared_modules_map_to_features(self):
        self.assert_features("apps/catalog-api/src/v1/products.rs", {"products"})
        self.assert_features("apps/catalog-api/src/v2/api_docs.rs", changed_bdd_features.ALL_FEATURES)
        self.assert_features("apps/catalog-api/src/v2/unknown.rs", changed_bdd_features.ALL_FEATURES)
        self.assert_features("apps/catalog-api/src/shared/models/customers.rs", {"customers", "standard_resources"})
        self.assert_features("apps/catalog-api/src/shared/product_writes.rs", {"products"})
        self.assert_features("apps/catalog-api/src/shared/order_edit.rs", {"orders"})
        self.assert_features("apps/catalog-api/src/shared/learning.rs", {"admin"})
        self.assert_features("apps/catalog-api/src/shared/unknown.rs", changed_bdd_features.ALL_FEATURES)

    def test_catalog_web_pages_and_shared_components_map_to_features(self):
        self.assert_features("apps/catalog-web/src/pages/products/page.rs", {"products"})
        self.assert_features("apps/catalog-web/src/pages/unknown/page.rs", changed_bdd_features.ALL_FEATURES)
        self.assert_features("apps/catalog-web/src/components/table.rs", changed_bdd_features.ALL_FEATURES)
        self.assert_features("apps/catalog-web/src/app/mod.rs", changed_bdd_features.ALL_FEATURES)
        self.assert_features("apps/catalog-web/src/api.rs", changed_bdd_features.ALL_FEATURES)
        self.assert_features("apps/catalog-web/src/unknown.rs", set())
        self.assert_features("other/src/lib.rs", set())

    def test_main_prints_sorted_features_for_all_and_changed_paths(self):
        original_argv, original_stdin = sys.argv, sys.stdin
        try:
            sys.argv = [str(SCRIPT), "--all"]
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                changed_bdd_features.main()
            self.assertEqual(output.getvalue().splitlines()[1], ",".join(sorted(changed_bdd_features.ALL_FEATURES)))

            sys.argv = [str(SCRIPT)]
            sys.stdin = io.StringIO("apps/catalog-web/src/pages/products/page.rs\n")
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                changed_bdd_features.main()
            self.assertEqual(output.getvalue().splitlines(), ['["products"]', "products"])
        finally:
            sys.argv, sys.stdin = original_argv, original_stdin


if __name__ == "__main__":
    unittest.main()
