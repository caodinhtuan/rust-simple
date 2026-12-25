@catalog @resources
Feature: CRUD failures keep the operator's data safe
  Scenario: Required category validation keeps the other entered fields
    Given the Catalog Web app is open on Categories
    When I submit a category with an empty name and a description
    Then the name field is invalid and the description is retained

  Scenario: Duplicate save and referenced delete expose real API conflicts
    Given an isolated existing category is open
    When I try creating a category with the same name
    Then the form reports a save error and keeps my input
    When I correct the category name and save again
    Then the corrected category is saved
    When I try deleting that category while a product references it
    Then the dialog reports a conflict and the category remains after reload

  Scenario Outline: A category detail URL reports invalid or missing records
    Given the Catalog Web app is open on Categories
    When I open category detail with identifier "<id>"
    Then the detail shows an error instead of editable data
    Examples:
      | id                  |
      | invalid             |
      | 9223372036854775807 |

  Scenario Outline: A failed delete never removes the displayed record
    Given an isolated existing category is open
    When a "<failure>" failure interrupts its delete request
    Then the delete dialog displays the failure and allows cancellation
    And the category remains saved after cancelling the failed delete
    Examples:
      | failure |
      | server  |
      | network |

  Scenario: Deleting a stale category reports not found without pretending success
    Given an isolated existing category is open
    When another session removes the category before I confirm its deletion
    Then the stale delete reports not found and reload shows the missing record
