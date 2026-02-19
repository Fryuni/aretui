use std::io::Write;
use std::process::{Command, Stdio};

use color_eyre::eyre::{eyre, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Default)]
pub struct PullRequest {
    #[serde(default)]
    pub number: u32,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub author: User,
    #[serde(default, rename = "headRefName")]
    pub head_ref_name: String,
    #[serde(default, rename = "isDraft")]
    pub is_draft: bool,
    #[serde(default, rename = "updatedAt")]
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct User {
    #[serde(default)]
    pub login: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct PrMeta {
    #[serde(default, rename = "headRefOid")]
    pub head_ref_oid: String,
    #[serde(default)]
    pub additions: u32,
    #[serde(default)]
    pub deletions: u32,
    #[serde(default, rename = "changedFiles")]
    pub changed_files: u32,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ReviewComment {
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub line: Option<u32>,
    #[serde(default)]
    pub side: Option<String>,
    #[serde(default, rename = "start_line")]
    pub start_line: Option<u32>,
    #[serde(default, rename = "start_side")]
    pub start_side: Option<String>,
    #[serde(default)]
    pub user: User,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PendingComment {
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub line: u32,
    #[serde(default)]
    pub side: String,
    #[serde(default)]
    pub start_line: Option<u32>,
    #[serde(default)]
    pub start_side: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReviewEvent {
    Approve,
    RequestChanges,
    Comment,
}

impl Default for ReviewEvent {
    fn default() -> Self {
        Self::Comment
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ReviewPayload {
    #[serde(default)]
    pub body: String,
    pub event: ReviewEvent,
    #[serde(default)]
    pub comments: Vec<PendingComment>,
    #[serde(default, rename = "commit_id")]
    pub commit_id: String,
}

pub fn check_gh_available() -> Result<()> {
    let out = Command::new("gh").arg("auth").arg("status").output();
    match out {
        Ok(output) if output.status.success() => Ok(()),
        Ok(output) => {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            if stderr.is_empty() {
                Err(eyre!("`gh` CLI is not authenticated. Run `gh auth login`."))
            } else {
                Err(eyre!(
                    "`gh` CLI unavailable or unauthenticated: {stderr}. Run `gh auth login`."
                ))
            }
        }
        Err(err) => Err(eyre!(
            "`gh` CLI is required but was not found: {err}. Install from https://cli.github.com/"
        )),
    }
}

pub fn list_prs(repo: &str) -> Result<Vec<PullRequest>> {
    let mut cmd = Command::new("gh");
    cmd.arg("pr")
        .arg("list")
        .arg("--json")
        .arg("number,title,author,headRefName,isDraft,updatedAt")
        .arg("--limit")
        .arg("50");
    if !repo.is_empty() {
        cmd.arg("-R").arg(repo);
    }
    let output = cmd.output()?;
    if !output.status.success() {
        return Err(eyre!(String::from_utf8_lossy(&output.stderr)
            .trim()
            .to_string()));
    }
    let prs: Vec<PullRequest> = serde_json::from_slice(&output.stdout)?;
    Ok(prs)
}

pub fn get_diff(repo: &str, number: u32) -> Result<String> {
    let mut cmd = Command::new("gh");
    cmd.arg("pr")
        .arg("diff")
        .arg(number.to_string())
        .arg("--color")
        .arg("never");
    if !repo.is_empty() {
        cmd.arg("-R").arg(repo);
    }
    let output = cmd.output()?;
    if !output.status.success() {
        return Err(eyre!(String::from_utf8_lossy(&output.stderr)
            .trim()
            .to_string()));
    }
    Ok(String::from_utf8(output.stdout)?)
}

pub fn get_pr_meta(repo: &str, number: u32) -> Result<PrMeta> {
    let mut cmd = Command::new("gh");
    cmd.arg("pr")
        .arg("view")
        .arg(number.to_string())
        .arg("--json")
        .arg("headRefOid,additions,deletions,changedFiles");
    if !repo.is_empty() {
        cmd.arg("-R").arg(repo);
    }
    let output = cmd.output()?;
    if !output.status.success() {
        return Err(eyre!(String::from_utf8_lossy(&output.stderr)
            .trim()
            .to_string()));
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

pub fn list_comments(repo: &str, number: u32) -> Result<Vec<ReviewComment>> {
    let target = if repo.is_empty() {
        return Ok(Vec::new());
    } else {
        format!("repos/{repo}/pulls/{number}/comments")
    };
    let output = Command::new("gh")
        .arg("api")
        .arg(target)
        .arg("--paginate")
        .arg("--slurp")
        .output()?;
    if !output.status.success() {
        return Err(eyre!(String::from_utf8_lossy(&output.stderr)
            .trim()
            .to_string()));
    }
    let value: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    let comments = match value {
        serde_json::Value::Array(items) if items.iter().all(|v| v.is_array()) => {
            let mut merged = Vec::new();
            for item in items {
                if let serde_json::Value::Array(page) = item {
                    for c in page {
                        merged.push(serde_json::from_value::<ReviewComment>(c)?);
                    }
                }
            }
            merged
        }
        serde_json::Value::Array(items) => {
            let mut out = Vec::new();
            for c in items {
                out.push(serde_json::from_value::<ReviewComment>(c)?);
            }
            out
        }
        _ => Vec::new(),
    };
    Ok(comments)
}

pub fn submit_review(repo: &str, number: u32, review: ReviewPayload) -> Result<()> {
    if repo.is_empty() {
        return Err(eyre!("`--repo owner/repo` is required to submit reviews"));
    }
    let endpoint = format!("repos/{repo}/pulls/{number}/reviews");
    let mut child = Command::new("gh")
        .arg("api")
        .arg("--method")
        .arg("POST")
        .arg(endpoint)
        .arg("--input")
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;

    let body = serde_json::to_vec(&review)?;
    if let Some(stdin) = child.stdin.as_mut() {
        stdin.write_all(&body)?;
    }
    let output = child.wait_with_output()?;
    if !output.status.success() {
        return Err(eyre!(String::from_utf8_lossy(&output.stderr)
            .trim()
            .to_string()));
    }
    Ok(())
}
