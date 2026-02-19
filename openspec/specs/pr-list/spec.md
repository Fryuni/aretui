## Purpose

Define requirements for listing and navigating open pull requests in the terminal UI.

## Requirements

### Requirement: List open pull requests
The system SHALL fetch and display open pull requests for a GitHub repository using `gh pr list`. The list SHALL show PR number, title, author login, head branch name, and draft status. Results SHALL be limited to 50 PRs per fetch.

#### Scenario: Display PR list for current repository
- **WHEN** the user launches the application without a `--repo` argument
- **THEN** the system SHALL detect the current repository from the working directory via `gh` and display open PRs in a selectable list, with each entry showing `#number title (author) branch [DRAFT]`

#### Scenario: Display PR list for explicit repository
- **WHEN** the user launches the application with `--repo owner/repo`
- **THEN** the system SHALL fetch and display open PRs for the specified repository, regardless of the current working directory

#### Scenario: Navigate PR list
- **WHEN** the PR list is displayed
- **THEN** the user SHALL navigate with `j` (down) and `k` (up) to move the selection cursor one item at a time, and `C-d`/`C-u` to move one page down/up

#### Scenario: Select a PR for review
- **WHEN** the user presses `Enter` on a selected PR
- **THEN** the system SHALL transition to the review screen for that PR, fetching the diff and PR metadata

### Requirement: Handle missing gh CLI
The system SHALL verify `gh` CLI availability and authentication at startup before displaying any UI.

#### Scenario: gh not installed
- **WHEN** the application starts and `gh` is not found in PATH
- **THEN** the system SHALL exit with a clear error message indicating `gh` CLI is required and linking to installation instructions

#### Scenario: gh not authenticated
- **WHEN** the application starts and `gh auth status` reports no active authentication
- **THEN** the system SHALL exit with a clear error message instructing the user to run `gh auth login`

### Requirement: Handle API errors in PR list
The system SHALL handle failures when fetching the PR list without crashing.

#### Scenario: Network error during fetch
- **WHEN** the `gh pr list` command fails due to network error or non-zero exit code
- **THEN** the system SHALL display the error message from `gh` stderr in the UI and allow the user to retry

#### Scenario: Empty repository or no open PRs
- **WHEN** the repository has no open pull requests
- **THEN** the system SHALL display an empty state message ("No open pull requests") instead of a blank screen
