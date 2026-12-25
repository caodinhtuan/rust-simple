@catalog @resources
Feature: Standard resource CRUD screens
  Scenario Outline: Create edit and delete a standalone resource
    Given the app is open on resource "<resource>"
    When I create a "<resource>" record through its form
    Then the "<resource>" detail displays the saved name
    Then the "<resource>" edit route survives Back Forward and reload
    When I edit the "<resource>" record name
    Then the "<resource>" detail keeps the edited name after reload
    When I delete that "<resource>" record with confirmation
    Then its "<resource>" list no longer contains the record
    Examples:
      | resource   |
      | brands     |
      | tags       |
      | warehouses |
      | customers  |

  Scenario Outline: Duplicate errors preserve input and allow a corrected save
    Given the app is open on resource "<resource>"
    When I create a "<resource>" record through its form
    Then the "<resource>" detail displays the saved name
    When I submit a duplicate "<resource>" record
    Then the "<resource>" duplicate error preserves input and permits correction
    Examples:
      | resource   |
      | brands     |
      | tags       |
      | warehouses |
      | customers  |
