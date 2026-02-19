#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineKind {
    Context,
    Addition,
    Deletion,
    HunkHeader,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: LineKind,
    pub content: String,
    pub old_line: Option<u32>,
    pub new_line: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    pub header: String,
    pub old_start: u32,
    pub new_start: u32,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDiff {
    pub path: String,
    pub old_path: Option<String>,
    pub hunks: Vec<Hunk>,
    pub is_binary: bool,
}

pub fn parse_diff(input: &str) -> Vec<FileDiff> {
    let mut files = Vec::new();
    let mut current: Option<FileDiff> = None;
    let mut current_hunk: Option<Hunk> = None;
    let mut old_ln = 0u32;
    let mut new_ln = 0u32;

    for raw_line in input.lines() {
        if raw_line.starts_with("diff --git ") {
            flush_hunk_into_file(&mut current, &mut current_hunk);
            if let Some(file) = current.take() {
                files.push(file);
            }
            current = Some(FileDiff {
                path: String::new(),
                old_path: None,
                hunks: Vec::new(),
                is_binary: false,
            });
            continue;
        }

        if let Some(file) = current.as_mut() {
            if let Some(rest) = raw_line.strip_prefix("rename from ") {
                file.old_path = Some(rest.to_string());
                continue;
            }
            if let Some(rest) = raw_line.strip_prefix("rename to ") {
                file.path = rest.to_string();
                continue;
            }
            if raw_line.starts_with("Binary files ") {
                file.is_binary = true;
                continue;
            }
            if let Some(rest) = raw_line.strip_prefix("--- a/") {
                file.old_path = Some(rest.to_string());
                continue;
            }
            if let Some(rest) = raw_line.strip_prefix("+++ b/") {
                file.path = rest.to_string();
                continue;
            }

            if raw_line.starts_with("@@ ") {
                flush_hunk_into_file(&mut current, &mut current_hunk);
                let (old_start, new_start) = parse_hunk_header(raw_line);
                old_ln = old_start;
                new_ln = new_start;
                current_hunk = Some(Hunk {
                    header: raw_line.to_string(),
                    old_start,
                    new_start,
                    lines: vec![DiffLine {
                        kind: LineKind::HunkHeader,
                        content: raw_line.to_string(),
                        old_line: None,
                        new_line: None,
                    }],
                });
                continue;
            }

            if let Some(hunk) = current_hunk.as_mut() {
                if raw_line == "\\ No newline at end of file" {
                    continue;
                }
                if let Some(content) = raw_line.strip_prefix('+') {
                    hunk.lines.push(DiffLine {
                        kind: LineKind::Addition,
                        content: content.to_string(),
                        old_line: None,
                        new_line: Some(new_ln),
                    });
                    new_ln = new_ln.saturating_add(1);
                } else if let Some(content) = raw_line.strip_prefix('-') {
                    hunk.lines.push(DiffLine {
                        kind: LineKind::Deletion,
                        content: content.to_string(),
                        old_line: Some(old_ln),
                        new_line: None,
                    });
                    old_ln = old_ln.saturating_add(1);
                } else if let Some(content) = raw_line.strip_prefix(' ') {
                    hunk.lines.push(DiffLine {
                        kind: LineKind::Context,
                        content: content.to_string(),
                        old_line: Some(old_ln),
                        new_line: Some(new_ln),
                    });
                    old_ln = old_ln.saturating_add(1);
                    new_ln = new_ln.saturating_add(1);
                }
            }
        }
    }

    flush_hunk_into_file(&mut current, &mut current_hunk);
    if let Some(file) = current {
        files.push(file);
    }

    for file in &mut files {
        if file.path.is_empty() {
            if let Some(old) = &file.old_path {
                file.path = old.clone();
            }
        }
    }
    files
}

fn flush_hunk_into_file(current: &mut Option<FileDiff>, current_hunk: &mut Option<Hunk>) {
    if let Some(file) = current.as_mut() {
        if let Some(hunk) = current_hunk.take() {
            file.hunks.push(hunk);
        }
    }
}

fn parse_hunk_header(line: &str) -> (u32, u32) {
    let mut old_start = 0u32;
    let mut new_start = 0u32;
    let trimmed = line.trim_matches('@').trim();
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    if let Some(old) = parts.first().and_then(|s| s.strip_prefix('-')) {
        old_start = old
            .split(',')
            .next()
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(0);
    }
    if let Some(new) = parts.get(1).and_then(|s| s.strip_prefix('+')) {
        new_start = new
            .split(',')
            .next()
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(0);
    }
    (old_start, new_start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multi_file_multi_hunk() {
        let input = "diff --git a/a.txt b/a.txt\n--- a/a.txt\n+++ b/a.txt\n@@ -1,2 +1,3 @@\n line1\n-line2\n+line2b\n+line3\ndiff --git a/b.txt b/b.txt\n--- a/b.txt\n+++ b/b.txt\n@@ -10,1 +10,1 @@\n-old\n+new\n";
        let files = parse_diff(input);
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].path, "a.txt");
        assert!(!files[0].hunks.is_empty());
        assert_eq!(files[1].path, "b.txt");
    }

    #[test]
    fn handles_binary_file() {
        let input = "diff --git a/img.png b/img.png\nBinary files a/img.png and b/img.png differ\n";
        let files = parse_diff(input);
        assert_eq!(files.len(), 1);
        assert!(files[0].is_binary);
        assert!(files[0].hunks.is_empty());
    }

    #[test]
    fn handles_rename_only() {
        let input = "diff --git a/old.rs b/new.rs\nrename from old.rs\nrename to new.rs\n";
        let files = parse_diff(input);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].old_path.as_deref(), Some("old.rs"));
        assert_eq!(files[0].path, "new.rs");
        assert!(files[0].hunks.is_empty());
    }

    #[test]
    fn handles_empty_diff() {
        let files = parse_diff("");
        assert!(files.is_empty());
    }

    #[test]
    fn tracks_line_numbers() {
        let input = "diff --git a/a.txt b/a.txt\n--- a/a.txt\n+++ b/a.txt\n@@ -100,3 +200,4 @@\n a\n-b\n+c\n d\n+e\n";
        let files = parse_diff(input);
        let h = &files[0].hunks[0];
        let add = h
            .lines
            .iter()
            .find(|l| l.kind == LineKind::Addition && l.content == "c")
            .expect("missing addition line");
        assert_eq!(add.new_line, Some(201));
    }
}
