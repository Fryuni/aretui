## Why

There is no terminal-native tool for reviewing GitHub Pull Requests with Vim-style ergonomics. Existing options (`gh pr diff`, web UI) either lack interactivity or require leaving the terminal. A Ratatui-based TUI can provide a fast, keyboard-driven review workflow that keeps developers in their terminal — navigating diffs, selecting lines, and submitting reviews with inline comments without touching a browser.

## What Changes

- Initialize a new Rust binary crate with Ratatui, crossterm, tokio, serde, and color-eyre
- Implement a PR listing screen that fetches open PRs via `gh` CLI for the current repo (or `--repo` argument)
- Implement a split-pane review screen: changed files list on the left, unified diff on the right
- Add Vim-style navigation: `j`/`k` (line), `C-d`/`C-u` (page), `{`/`}` (prev/next file)
- Add line-level cursor highlighting in the diff, with `V` for multi-line visual selection
- Add comment popup windows triggered by keybindings:
  - `c` — add a pending inline comment on selected line(s)
  - `a` — complete review with approval
  - `r` — complete review with change request
  - `C` — complete review as comment (no approval/rejection)
  - `p` — view existing comments for the selected file
- Comment windows submit on `C-Return`; review-completing windows include the review body and submit the review with the appropriate event
- All GitHub API calls go through `gh api` for authentication, targeting the REST v3 endpoints for pulls, reviews, and review comments

## Capabilities

### New Capabilities
- `pr-list`: Fetching open PRs from GitHub via `gh` CLI, displaying them in a selectable list, and accepting a `--repo` argument to target a specific repository
- `diff-viewer`: Rendering a split-pane view with the changed files list and unified diff, supporting line-level cursor, Vim-style navigation (`j`/`k`/`C-d`/`C-u`), visual line selection (`V`), and file switching (`{`/`}`)
- `review-comments`: Creating pending inline comments on single or multi-line selections, viewing existing review comments per file (`p`), and submitting completed reviews with a status (approve/request-changes/comment) — all via the GitHub REST API through `gh api`

### Modified Capabilities
<!-- No existing capabilities — this is a greenfield project -->

## Impact

- **New binary crate**: `Cargo.toml`, `src/main.rs`, and module structure created from scratch
- **External dependency**: Requires `gh` CLI installed and authenticated (`gh auth login`)
- **GitHub API surface**: Uses `gh pr list`, `gh pr diff`, `gh api repos/{owner}/{repo}/pulls/{n}/reviews` (POST), `gh api repos/{owner}/{repo}/pulls/{n}/comments` (GET/POST), and `gh api repos/{owner}/{repo}/pulls/{n}/files` (GET)
- **Key crate dependencies**: `ratatui`, `crossterm`, `tokio`, `serde`/`serde_json`, `color-eyre`, `clap` (for `--repo` arg)
