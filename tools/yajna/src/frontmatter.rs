//! Editing a page's frontmatter as text, so the order of its keys and its comments survive.

use std::fs;
use std::ops::Range;
use std::path::Path;

use crate::vault::{read_text, At, Res};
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

/// A page's text as its frontmatter, fences included, and its body.
pub(crate) fn split(text: &str) -> (&str, &str) {
    let (fm, body) = split_raw(text);
    let head = fm.map_or(0, |_| text.len() - body.len());
    (&text[..head], body)
}

/// Apply line edits to the frontmatter of the page at `path`.
pub(crate) fn edit_page(path: &Path, edit: impl FnOnce(&mut Vec<String>)) -> Res<()> {
    let text = read_text(path).at(&path)?;
    fs::write(path, edit_frontmatter(&text, edit)).at(&path)
}

/// Set fields of the page at `path`, each quoted when it must be.
pub(crate) fn set_fields(path: &Path, fields: &[(&str, &str)]) -> Res<()> {
    edit_page(path, |fm| {
        for (k, v) in fields {
            set_field(fm, k, v);
        }
    })
}

/// The line of a top-level key.
pub(crate) fn line_of(lines: &[String], key: &str) -> Option<usize> {
    let is = |l: &String| {
        l.strip_prefix(key)
            .is_some_and(|rest| rest.starts_with(':'))
    };
    lines.iter().position(is)
}

pub(crate) fn set_field(lines: &mut Vec<String>, key: &str, value: &str) {
    let line = format!("{key}: {}", dump_scalar(value));
    match line_of(lines, key) {
        Some(i) => lines[i] = line,
        None => lines.push(line),
    }
}

/// Put `line` after the key's own lines, or at the end.
pub(crate) fn insert_after(lines: &mut Vec<String>, key: &str, line: &str) {
    let i = block_of(lines, key).map_or(lines.len(), |at| at.end);
    lines.insert(i, line.to_string());
}

/// Where a key's own lines are: its line, and those indented under it or in a list.
fn block_of(lines: &[String], key: &str) -> Option<Range<usize>> {
    let start = line_of(lines, key)?;
    let under = |l: &String| l.starts_with([' ', '\t']) || l.starts_with("- ");
    let n = lines[start + 1..].iter().take_while(|l| under(l)).count();
    Some(start..start + 1 + n)
}

/// Put `block`, the lines of `key` with its value, where the key is, or at the end.
pub(crate) fn replace_block(lines: &mut Vec<String>, key: &str, block: Vec<String>) {
    let at = block_of(lines, key).unwrap_or(lines.len()..lines.len());
    lines.splice(at, block);
}

/// Put `line`, a key with its value, where the key is, or after the key `after`.
pub(crate) fn set_line(lines: &mut Vec<String>, line: &str, after: &str) {
    let key = line.split(':').next().unwrap_or(line);
    match block_of(lines, key) {
        Some(at) => {
            lines.splice(at, [line.to_string()]);
        }
        None => insert_after(lines, after, line),
    }
}

pub(crate) fn remove_key(lines: &mut Vec<String>, key: &str) {
    if let Some(at) = block_of(lines, key) {
        lines.drain(at);
    }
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
    #[test]
    fn a_key_with_its_block() {
        let lines = |t: &str| t.lines().map(str::to_string).collect::<Vec<_>>();
        let mut l = lines("env:\n  A: 1\n  B: 2\noutputs:\n- path: x\nstatus: done");
        assert_eq!(line_of(&l, "stat"), None);
        replace_block(&mut l, "env", lines("env:\n  C: 3"));
        set_line(&mut l, "commits: [a]", "outputs");
        remove_key(&mut l, "outputs");
        remove_key(&mut l, "none");
        assert_eq!(l, lines("env:\n  C: 3\ncommits: [a]\nstatus: done"));
        assert_eq!(
            split("---\nid: x\n---\nbody"),
            ("---\nid: x\n---\n", "body")
        );
        assert_eq!(split("body"), ("", "body"));
    }
}
