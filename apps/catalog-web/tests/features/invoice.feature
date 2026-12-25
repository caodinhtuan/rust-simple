@invoice
Feature: Order invoice preview and print
  Scenario Outline: Open an invoice in place from the order list and detail
    Given an invoice order in "<status>" status
    Then its detail and list open the same "<status>" invoice without navigating
    And the direct invoice page keeps the original customer and item snapshots
    Examples:
      | status    |
      | draft     |
      | confirmed |
      | cancelled |

  Scenario: Print a long Vietnamese invoice from the modal and direct page
    Given a multi-page invoice order with Vietnamese item names
    Then the invoice fits a mobile viewport and prints every item in Vietnamese


  Scenario: Missing orders show an actionable invoice error
    Given the Catalog Web app is open on Categories
    Then opening a missing invoice shows an error and disables printing
