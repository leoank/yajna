//! Editing a page's frontmatter as text, so the order of its keys and its comments survive.

use crate::yamlfmt::dump_scalar;

/// (raw frontmatter text without the fences, rest), or (None, whole text).
pub(crate) fn split_raw(text: &str) -> (Option<&str>, &str) {
    if let Some(rest) = text.strip_prefix("---\n") {
        if let Some(end) = rest.find("\n---\n") {
            return (Some(&rest[..end]), &rest[end + 5..]);
        }
    }
    (None, text)
}

/// Apply line edits to the frontmatter of a page's text.
pub(crate) fn edit_frontmatter(text: &str, edit: impl FnOnce(&mut Vec<String>)) -> String {
    let (fm, body) = split_raw(text);
    let Some(fm) = fm else {
        return text.to_string();
    };
    let mut lines: Vec<String> = fm.lines().map(str::to_string).collect();
    edit(&mut lines);
    format!("---\n{}\n---\n{body}", lines.join("\n"))
}

pub(crate) fn set_field(lines: &mut Vec<String>, key: &str, value: &str) {
    let line = format!("{key}: {}", dump_scalar(value));
    match lines.iter().position(|l| l.starts_with(&format!("{key}:"))) {
        Some(i) => lines[i] = line,
        None => lines.push(line),
    }
}

pub(crate) fn insert_after(lines: &mut Vec<String>, key: &str, line: &str) {
    let i = lines
        .iter()
        .position(|l| l.starts_with(&format!("{key}:")))
        .map(|i| i + 1)
        .unwrap_or(lines.len());
    lines.insert(i, line.to_string());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frontmatter_edits() {
        let text = "---\nid: PRJ-0002\nstatus: active            # active | paused\ncode: code/x   # here\n---\n\n## Body\n";
        let out = edit_frontmatter(text, |l| {
            set_field(l, "status", "moved");
            set_field(l, "code", "github:leoank/x");
            insert_after(l, "code", "continued_in: x/PRJ-0001");
        });
        assert_eq!(
            out,
            "---\nid: PRJ-0002\nstatus: moved\ncode: github:leoank/x\ncontinued_in: x/PRJ-0001\n---\n\n## Body\n"
        );
    }
}
