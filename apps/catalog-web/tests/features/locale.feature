@locale
Feature: Runtime locale assets and recovery
  Scenario: Publish a third locale against the identical built WASM
    Given the runtime locale acceptance browser is open
    Then a third locale published only as assets works without rebuilding

  Scenario: Locale switch failures preserve preferences and cached bundles work offline
    Given the runtime locale acceptance browser is open
    Then failed locale switches retain English and cached Vietnamese works offline

  Scenario Outline: Startup locale failures show a warning and keep the app usable
    Given the runtime locale acceptance browser is open
    Then startup locale failure "<fault>" is recoverable
    Examples:
      | fault         |
      | manifest-http |
      | manifest-json |
      | vi-http       |
      | vi-parse      |
      | en-network    |

  Scenario: Unknown stored locale is repaired to the manifest default
    Given the runtime locale acceptance browser is open
    Then an unpublished stored locale recovers without changing the theme

  Scenario: Vietnamese formatting and validation preserve API values
    Given the runtime locale acceptance browser is open
    Then English and Vietnamese formatting preserve product data and translate validation

  @dashboard
  Scenario: Existing dashboard chart labels react to locale changes
    Given the runtime locale acceptance browser is open
    Then dashboard status labels change language without refetching data
