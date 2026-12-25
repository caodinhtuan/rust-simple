@async @catalog @lookups
Feature: Scoped reads and relationship lookup lifecycle
  Scenario: Lookup ignores obsolete results and recovers network errors without false empty states
    Given a product form with controlled category search is open
    When a slower category search finishes after my newer search
    Then only the newest category option is displayed
    When category lookup fails and I retry it
    Then lookup recovers and a successful empty search has valid keyboard state

  Scenario: A request failure after leaving a route does not notify the new page
    Given a category list request is held until I leave the route
    When I navigate away and the held request fails
    Then the new page has no stale error notification

  Scenario: Timed out reads show an inline failure and recover through Retry
    Given a category list read stalls until its abort signal fires
    Then the list shows a timeout instead of an empty result
    When I retry the category list read
    Then the category list recovers without a duplicate error toast

  Scenario: Lookup cache is reused and invalidated after editing a referenced brand
    Given a product and brand exist for lookup cache verification
    When I revisit the product editor within the same browser app
    Then cached relationship labels avoid repeated lookup reads
    When I rename the referenced brand through its edit form
    Then the product editor displays the new brand name and reloads its invalidated lookup
    When a referenced label read fails once after the next save
    Then Retry fetches the label again and displays its recovered name

  Scenario: Missing selected relationships show a recoverable error
    Given a selected category is missing from its hydration response
    Then the form explains the missing selection and allows choosing another category

  Scenario: Failed edit and tag reads cannot overwrite a record with unloaded defaults
    Given an edit form fails its initial record and then tag read
    Then saving is blocked until both reads recover through Retry

  Scenario Outline: Invalid routes invalidate an already running read
    Given a "<screen>" read is pending when its route becomes invalid
    Then the invalid "<screen>" route has no stale data or endless loading
    Examples:
      | screen       |
      | detail       |
      | edit         |
      | address list |

  Scenario: Changing customer resets address paging and removes previous owner choices
    Given two customers have distinct address lookup pages
    When I load a later address page and switch the order customer
    Then only the new customer addresses are shown starting from page one

  @inventory
  Scenario: Inventory read failures do not masquerade as zero stock
    Given an inventory snapshot read fails before any successful load
    Then Inventory reports the read failure without empty stock panels
    When I retry the inventory read successfully
    Then Inventory displays its snapshot and retains it during a later read failure

  Scenario: Detail relationship failures stay visible and recover through Retry
    Given a product detail cannot load its referenced brand name
    Then the detail keeps its record and reports the relationship failure
    When I retry the detail relationship read
    Then the detail displays the brand name and clears the error
