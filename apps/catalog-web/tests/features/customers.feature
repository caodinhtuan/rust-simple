@customers @resources
Feature: Customer-owned addresses
  Scenario: Create a customer and maintain its delivery address
    Given the Catalog Web app is open on Customers
    When I create a customer through the form
    Then its customer detail displays the saved profile
    When I create an address under that customer
    Then its address detail belongs to that customer
    When I edit the address city
    Then the customer address list keeps the edited address after reload
    When I delete the saved address with confirmation
    Then the customer address list no longer displays that address
