@lab @source
Feature: Rust source browser and optional lab capability
  Scenario: Browse book chapters and static source with the lab API
    Given the app is open on Source with the lab API
    Then book chapters and readable source code are displayed
    When I select the ownership source sample
    Then the ownership file is displayed without executing it

  Scenario: Static source remains usable when the API omits learning routes
    Given the API does not expose learning routes
    When I open Source through the sidebar
    Then static source is readable and book execution is disabled with an explanation
