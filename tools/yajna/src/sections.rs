//! A page's body by its sections: a `##` heading and what is under it. A heading in a code block is a
//! line of the code, not a heading.

use std::ops::Range;

use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag};

/// Which lines are in a fenced code block, its fences included, as the markdown parser that renders
/// pages has them, in a list or a quotation too. A fence that is never closed is taken for text: it
/// must not hide the rest of a page.
pub(crate) fn in_code(lines: &[impl AsRef<str>]) -> Vec<bool> {
    let mut out = vec![false; lines.len()];
    let line = |i: usize| lines[i].as_ref().trim_end();
    // a line that can close a fence, and with what
    let closing = |i: usize| {
        let mark = line(i).trim_start_matches([' ', '\t', '>']);
        let c = mark.chars().next().filter(|c| "`~".contains(*c))?;
        (mark.len() >= 3 && mark.chars().all(|x| x == c)).then_some(mark)
    };
    let Some(last) = (0..lines.len()).rev().find(|&i| closing(i).is_some()) else {
        return out;
    };
    let mut from = 0;
    while from <= last {
        let text: Vec<&str> = (from..lines.len()).map(line).collect();
        let text = text.join("\n");
        let ends: Vec<usize> = text.match_indices('\n').map(|(i, _)| i).collect();
        let line_at = |byte: usize| from + ends.partition_point(|&end| end < byte);
        let mut unclosed = None;
        for (event, at) in Parser::new(&text).into_offset_iter() {
            let Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(_))) = event else {
                continue;
            };
            let block = text[at.clone()].trim_end();
            let (first, end) = (line_at(at.start), line_at(at.start + block.len()));
            let opener = &block[..block.len() - block.trim_start_matches(['`', '~']).len()];
            if end > first && closing(end).is_some_and(|mark| mark.starts_with(opener)) {
                out[first..=end].fill(true);
            } else {
                unclosed = Some(first);
                break;
            }
        }
        match unclosed {
            Some(first) => from = first + 1,
            None => break,
        }
    }
    out
}

/// The lines of the first section whose heading `is` says yes to, trimmed at its end: the heading's
/// own line, and one past the section's last, which the next `#` or `##` ends.
pub(crate) fn section_range(
    lines: &[impl AsRef<str>],
    is: impl Fn(&str) -> bool,
) -> Option<Range<usize>> {
    let code = in_code(lines);
    let heading = |i: &usize| {
        let l = lines[*i].as_ref();
        !code[*i] && (l.starts_with("# ") || l.starts_with("## "))
    };
    let mut headings = (0..lines.len()).filter(heading);
    let start = headings.find(|&i| is(lines[i].as_ref().trim_end()))?;
    Some(start..headings.next().unwrap_or(lines.len()))
}

/// Whether `line` is the heading `## <name>`.
fn is_named(line: &str, name: &str) -> bool {
    line.strip_prefix("## ").is_some_and(|h| h.trim() == name)
}

/// The section `## <name>`.
pub(crate) fn section(lines: &[impl AsRef<str>], name: &str) -> Option<Range<usize>> {
    section_range(lines, |l| is_named(l, name))
}

/// What a page says under `## <name>`, wherever it has that heading: the number and text of each
/// line up to the next `##`. A `#` line does not end it, as in a protocol's steps by the day.
pub(crate) fn said_under<'a>(body: &'a str, name: &str) -> Vec<(usize, &'a str)> {
    let lines: Vec<&str> = body.lines().collect();
    let code = in_code(&lines);
    let mut inside = false;
    let mut out = Vec::new();
    for (i, line) in lines.into_iter().enumerate() {
        if !code[i] && line.starts_with("## ") {
            inside = is_named(line, name);
        } else if inside {
            out.push((i, line));
        }
    }
    out
}

/// The section `## <name>` as a range of bytes, its heading included.
pub(crate) fn section_bytes(body: &str, name: &str) -> Option<Range<usize>> {
    let lines: Vec<&str> = body.split_inclusive('\n').collect();
    let range = section(&lines, name)?;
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

    const BODY: &str = "\n## Plan\nfirst\n```md\n## Runs\nnot a heading\n```\n\n##  Runs  \n- one\n\n# End\n- two\n\n## Runs\n- three\n";

    #[test]
    fn a_section_ends_at_the_next_heading_outside_code() {
        let lines: Vec<&str> = BODY.lines().collect();
        assert_eq!(section(&lines, "Plan"), Some(1..8));
        assert_eq!(section(&lines, "Runs"), Some(8..11));
        assert_eq!(section(&lines, "Notes"), None);
        assert_eq!(last_in(&lines, &(1..8)), 7);
        assert_eq!(last_in(&["## Empty", ""], &(0..2)), 1);
        let bytes = section_bytes(BODY, "Runs").unwrap();
        assert_eq!(&BODY[bytes], "##  Runs  \n- one\n\n");
        // read, every section of the name counts, and a `#` line does not end one
        let said = said_under(BODY, "Runs");
        let said: Vec<&str> = said.into_iter().map(|(_, l)| l).collect();
        assert_eq!(said, ["- one", "", "# End", "- two", "", "- three"]);
        assert!(said_under(BODY, "Notes").is_empty());
    }

    #[test]
    fn only_a_closed_fence_is_code() {
        let code = |body: &str| {
            let lines: Vec<&str> = body.lines().collect();
            let code = in_code(&lines);
            lines.iter().zip(code).filter(|(_, c)| *c).count()
        };
        // a paragraph that begins with a code span, and a fence nobody closed
        assert_eq!(code("```x``` is code\n## Threads\n"), 0);
        assert_eq!(code("```\n## Threads\ntext"), 0);
        // four backticks quote three, and only as many or more close them
        assert_eq!(code("````md\n```\n## A\n````\n## Threads"), 4);
        assert_eq!(code("~~~\n```\n~~~\n## Threads\n```sh\nls\n  ```\n"), 6);
        // one that opens on a list item's own line, closed under it, before another block
        assert_eq!(code("- ```sh\n  ls\n  ```\n## Threads\n```\nx\n```\n"), 6);
        assert_eq!(
            code("1. do\n   ```\n   x\n   ```\n## A\n> ```\n> y\n> ```\n## B"),
            6
        );
        // four spaces are not a fence's indent, and one left open does not swallow the next block
        assert_eq!(code("text\n\n    ```\n\n## A\n```\nx\n```"), 3);
        assert_eq!(code("- ```sh\n  ls\n\n## A\n```\nx\n```"), 3);
        assert_eq!(code(&"```sh\n".repeat(5000)), 0);
        assert_eq!(code("```\r\nx\r\n```\r\n## A"), 3);
    }
}
