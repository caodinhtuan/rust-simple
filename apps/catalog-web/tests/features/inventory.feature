@orders @inventory
Feature: Safe inventory adjustments
  Scenario: Preview the selected product stock before and after an adjustment
    Given an isolated customer address product and warehouse with ten units exist
    When I preview an adjustment of three units for the selected product
    Then the stock preview shows ten plus three equals thirteen without saving
    When I preview removing eleven units
    Then the stock preview warns that the expected stock is negative
    When I submit an adjustment removing four units
    Then the stock preview refreshes to six units after saving
    When I select a warehouse where the product has no stock
    Then the stock preview shows zero units for that warehouse

  Scenario: Retry and replay an adjustment without adding stock twice
    Given an isolated customer address product and warehouse with ten units exist
    When a temporary network failure interrupts my adjustment of three units
    Then the inventory form keeps the delta and key and stock remains ten
    When I retry the unchanged adjustment through the form
    Then stock is thirteen and the adjustment is recorded once
    When I replay the same delta and idempotency key through the form
    Then stock is thirteen and the adjustment is recorded once

  @optimization
  Scenario: Inventory pages preserve warehouse totals and newest-first history
    Given a warehouse with controlled pages of 121 balances and movements is open
    Then Inventory shows warehouse totals and the newest movement across all pages
    When I page both inventory panels forward and back and refresh the same balance IDs
    Then Inventory keeps the warehouse total and updates existing keyed rows
