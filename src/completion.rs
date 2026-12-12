//! Relative paths only. Resolve within the workspace and never launch language tools.
use std::path::Path;

pub struct Suggestions {
    pub start: usize,
    pub end: usize,
    pub items: Vec<String>,
}

pub fn paths(
    root: &Path,
    file: &Path,
    text: &str,
    cursor: usize,
    explicit: bool,
) -> Option<Suggestions> {
    let end = text
        .char_indices()
        .nth(cursor)
        .map(|(i, _)| i)
        .unwrap_or(text.len());
    let line = text[..end].rsplit('\n').next()?;
    let mut fragment = if let Some((_, tail)) = line.rsplit_once("](") {
        if tail.contains(')') {
            return None;
        }
        tail
    } else {
        let i = line.rfind(['"', '\'', '`'])?;
        let quote = line.as_bytes()[i];
        if line.bytes().filter(|c| *c == quote).count() % 2 == 0 {
            return None;
        }
        &line[i + 1..]
    };
    let separator = if fragment.contains('\\') { '\\' } else { '/' };
    if fragment.starts_with(['/', '\\']) || fragment.contains(':') {
        return None;
    }
    let mut parent = file.parent()?.to_path_buf();
    if let Some((dir, partial)) = fragment.rsplit_once(['/', '\\']) {
        for part in dir.split(['/', '\\']) {
            if part == ".." {
                parent.pop();
            } else {
                parent.push(part)
            }
        }
        fragment = partial;
    } else if !explicit {
        return None;
    }
    let parent = parent.canonicalize().ok()?;
    if !parent.starts_with(root) {
        return None;
    }
    let prefix = fragment.to_lowercase();
    let mut items = Vec::new();
    for item in std::fs::read_dir(parent).ok()?.flatten() {
        let Ok(kind) = item.file_type() else { continue };
        let Ok(mut name) = item.file_name().into_string() else {
            continue;
        };
        if (!kind.is_file() && !kind.is_dir())
            || name == ".git"
            || !name.to_lowercase().starts_with(&prefix)
        {
            continue;
        }
        if kind.is_dir() {
            name.push(separator)
        }
        items.push(name);
    }
    items.sort();
    items.truncate(8);
    if items.is_empty() {
        return None;
    }
    Some(Suggestions {
        start: end - fragment.len(),
        end,
        items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn completes_paths_without_leaving_the_workspace() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let file = root.join("readme.md");
        std::fs::create_dir(root.join("sub")).unwrap();
        std::fs::write(root.join("sub/a b.py"), "").unwrap();
        for line in ["α [link](sub/a", r#"import "./sub/a"#, r#"open("sub\a"#] {
            let s = paths(&root, &file, line, line.chars().count(), false).unwrap();
            assert_eq!(s.items, ["a b.py"]);
            assert_eq!(&line[s.start..s.end], "a");
        }
        for line in ["[x](../", "[x](/", "[x](https://", "print('sub/a')"] {
            assert!(paths(&root, &file, line, line.chars().count(), true).is_none());
        }
    }
}
