@admin
Feature: Admin build excludes learning tools
  Scenario: Commerce routes work while lab UI and API routes are absent
    Given the admin build is open on Products
    Then Source and Performance links are absent from navigation
    And their direct URLs show the not found screen
    And the admin API does not expose learning endpoints
