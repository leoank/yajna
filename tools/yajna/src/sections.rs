//! A page's body by its sections: a `##` heading and what is under it, up to the next `#` or `##`.
//! A heading in a code block is a line of the code, not a heading.

use std::ops::Range;

/// The lines of the first section whose heading `is` says yes to, trimmed at its end: the heading's
/// own line, and one past the section's last.
pub(crate) fn section_range(
    lines: &[impl AsRef<str>],
    is: impl Fn(&str) -> bool,
) -> Option<Range<usize>> {
    let mut fence: Option<&str> = None;
    let mut start = None;
    for (i, line) in lines.iter().enumerate() {
        let (l, t) = (line.as_ref(), line.as_ref().trim_start());
        match fence {
            Some(f) if t.starts_with(f) => fence = None,
            Some(_) => {}
            None if t.starts_with("```") => fence = Some("```"),
            None if t.starts_with("~~~") => fence = Some("~~~"),
            None if l.starts_with("# ") || l.starts_with("## ") => match start {
                Some(start) => return Some(start..i),
                None if is(l.trim_end()) => start = Some(i),
                None => {}
            },
            None => {}
        }
    }
    start.map(|start| start..lines.len())
}

/// The section under `heading`, `## Notes`.
pub(crate) fn section(lines: &[impl AsRef<str>], heading: &str) -> Option<Range<usize>> {
    section_range(lines, |l| l == heading)
}

/// What is under `heading`, without the heading; empty when there is no such section.
pub(crate) fn section_text<'a>(body: &'a str, heading: &str) -> Vec<&'a str> {
    let lines: Vec<&str> = body.lines().collect();
    let range = section(&lines, heading).unwrap_or(0..0);
    lines
        .get(range.start + 1..range.end)
        .unwrap_or(&[])
        .to_vec()
}

/// The section under `heading` as a range of bytes, its heading included.
pub(crate) fn section_bytes(body: &str, heading: &str) -> Option<Range<usize>> {
    let lines: Vec<&str> = body.split_inclusive('\n').collect();
    let range = section(&lines, heading)?;
    let upto = |n: usize| lines[..n].iter().map(|l| l.len()).sum();
    Some(upto(range.start)..upto(range.end))
}

/// Where a line goes to be the last of `range`: after its last line that is not blank, or after
/// the heading.
pub(crate) fn last_in(lines: &[impl AsRef<str>], range: &Range<usize>) -> usize {
    let blank = |i: &usize| lines[*i].as_ref().trim().is_empty();
    let last = (range.start + 1..range.end).rev().find(|i| !blank(i));
    last.unwrap_or(range.start) + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str =
        "\n## Plan\nfirst\n```md\n## Runs\nnot a heading\n```\n\n## Runs  \n- one\n\n# End\n";

    #[test]
    fn a_section_ends_at_the_next_heading_outside_code() {
        let lines: Vec<&str> = BODY.lines().collect();
        assert_eq!(section(&lines, "## Plan"), Some(1..8));
        assert_eq!(section(&lines, "## Runs"), Some(8..11));
        assert_eq!(section(&lines, "## Notes"), None);
        assert_eq!(last_in(&lines, &(1..8)), 7);
        assert_eq!(last_in(&["## Empty", ""], &(0..2)), 1);
        assert_eq!(section_text(BODY, "## Runs"), ["- one", ""]);
        assert!(section_text(BODY, "## Notes").is_empty());
        let bytes = section_bytes(BODY, "## Runs").unwrap();
        assert_eq!(&BODY[bytes], "## Runs  \n- one\n\n");
    }
}
