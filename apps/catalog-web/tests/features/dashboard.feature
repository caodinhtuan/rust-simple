@dashboard
Feature: Dashboard summary lifecycle
  Scenario: Refresh updates existing chart rows and retains the last successful snapshot
    Given the dashboard displays a controlled successful summary
    Then the order lifecycle chart colors match each status
    When I refresh to a delayed summary with the same metric labels
    Then the previous metrics remain visible until the new values arrive
    When the next summary request fails
    Then the dashboard reports the failure and keeps the last successful metrics
    When I refresh the summary again successfully
    Then the dashboard recovers with one summary request per refresh

  Scenario: Initial dashboard failure is distinct from real zero metrics
    Given the dashboard summary is unavailable on its first read
    When I retry the initial summary and the server returns zero values
    Then the dashboard displays real zero metrics and clears the failure
