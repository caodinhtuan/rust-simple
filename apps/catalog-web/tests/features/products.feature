@catalog @orders
Feature: Product management and server-side filters
  Scenario: Create and edit a product with its relationships
    Given isolated category brand and tag choices exist
    When I create a product with those choices through the form
    Then the saved product displays its category brand tag and price
    When I edit the product name and price
    Then reloading the product detail keeps the changes
    When I replace the product tags and then clear all tags
    Then the product has no tags after reload
    When I delete the saved product with confirmation
    Then the product list no longer displays the saved product

  Scenario: Search and filter active and inactive products
    Given isolated active and inactive products exist
    When I search Products by the unique fixture text
    Then both fixture products are listed
    When I filter by the active category and active status
    Then only the active fixture product is listed
    When I clear the category and filter inactive products
    Then only the inactive fixture product is listed after reload

  Scenario Outline: A partial tag write can be retried without creating another product
    Given isolated category brand and tag choices exist
    When I submit a "<mode>" product whose tags fail with "<failure>"
    Then the partial "<mode>" save keeps one product and the unsaved tag selection
    When I correct the product name and retry through the error action
    Then the "<mode>" retry uses the same product and persists its desired tags
    Examples:
      | mode   | failure |
      | create | 503     |
      | create | network |
      | edit   | 503     |
      | edit   | network |

  @optimization
  Scenario: Add multiple tags without leaving the product picker
    Given isolated category brand and tag choices exist
    When I add two product tags by clicking the already focused picker again
    Then the saved product displays its category brand tag and price
