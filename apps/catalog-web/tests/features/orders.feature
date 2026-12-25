@orders @inventory @customers
Feature: Order lifecycle and inventory
  Scenario: Edit draft products and quantities atomically
    Given an isolated customer address product and warehouse with ten units exist
    When I create a draft order for two units through the form
    And I add another product and edit quantities in the draft
    Then the saved draft contains both products with the recalculated total
    When I remove a product and replace the remaining product in the draft
    Then the saved draft keeps the edited products after reload without changing stock
    When I edit the quantity directly in the order item table
    Then the line subtotal previews the new quantity and saves after confirmation

  Scenario: Confirm and cancel a draft order without losing stock
    Given an isolated customer address product and warehouse with ten units exist
    When I create a draft order for two units through the form
    Then the draft detail shows the customer address product and total
    When I confirm the order through its confirmation dialog
    Then inventory shows eight units and a confirmation movement
    When I cancel the confirmed order through its confirmation dialog
    Then inventory shows ten units and a cancellation movement
    And the reloaded order is cancelled and cannot be confirmed again

  Scenario: Server search finds an order beyond the first hundred and preserves paging history
    Given 121 isolated orders exist with the oldest order owned by a distinct customer
    When I move between filtered order pages with browser history
    Then order search finds the oldest order and resets the page after reload
