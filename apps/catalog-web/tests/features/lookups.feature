@catalog @lookups
Feature: Remote relationship choices beyond the first hundred records
  Scenario: Search hydrate and recover the selected category label
    Given 121 isolated category choices and a product using the last choice exist
    When I load another page of matching category choices
    Then the category choices contain no duplicate labels
    When I search and select the last category in the product filter
    Then that product is the only matching filtered record
    When the selected category label request fails while opening edit
    Then the form reports the label failure and Retry restores the selected name
