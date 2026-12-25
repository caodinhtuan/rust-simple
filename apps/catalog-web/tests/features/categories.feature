@catalog @resources
Feature: Category management in Catalog Web
  As a catalog operator
  I want to manage categories through the web interface
  So that products can be organized in the catalog

  Scenario: Create a category and view its saved detail
    Given the Catalog Web app is open on Categories
    When I create a category through the form
    Then the saved category detail displays its name
    When I edit the saved category name
    Then the updated category detail displays the new name
    When I dismiss the category delete dialog with Escape
    Then the category remains saved after reload
    When I delete the category with confirmation
    Then the deleted category is absent from the list
