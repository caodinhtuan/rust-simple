@accessibility
Feature: Commerce keyboard and accessibility semantics
  Scenario Outline: Dialog focus stays inside the modal and returns to its trigger
    Given accessibility fixtures at viewport width <width>
    Then confirmation and tag dialogs contain keyboard focus and isolate the background

    Examples:
      | width |
      | 1440  |
      | 390   |

  Scenario Outline: Relationship picker supports keyboard selection and pagination
    Given accessibility fixtures at viewport width <width>
    Then relationship options and load more work through the keyboard
    And lookup failure can be retried through the keyboard

    Examples:
      | width |
      | 1440  |
      | 390   |
