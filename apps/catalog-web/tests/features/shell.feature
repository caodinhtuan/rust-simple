@shell
Feature: Shared responsive navigation and preferences
  @locale
  Scenario: Theme locale and mobile navigation remain usable across commerce screens
    Given the Catalog Web shell is open
    When I enable dark mode and select Vietnamese
    Then commerce list screens retain theme locale and accessible navigation after reload
    When I navigate through the mobile sidebar
    Then the sidebar closes and the destination fits the viewport
