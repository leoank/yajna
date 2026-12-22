//! A page as the HTML Google Docs imports: citations through pandoc, figures and code embedded.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::LazyLock;

use pulldown_cmark::{html, Options, Parser};
use regex::Regex;
use sha2::{Digest, Sha256};

use crate::refs;
use crate::site::esc;
use crate::sync::oauth::base64;
use crate::sync::{doc_url, sync_field, REVIEW};
use crate::vault::{map_outside_code, without_code, Page, Res, Vault, LINK_RE, NS_ID_RE};

/// The body without its `## Review` section, which lives in the doc as comments already.
pub(crate) fn without_review(body: &str) -> String {
    match find_section(body) {
        Some((start, end)) => format!("{}{}", &body[..start], &body[end..]),
        None => body.to_string(),
    }
}

/// Byte range of the `## Review` section, heading included.
pub(crate) fn find_section(body: &str) -> Option<(usize, usize)> {
    let start = if body.starts_with(REVIEW) {
        0
    } else {
        body.find(&format!("\n{REVIEW}\n")).map(|i| i + 1)?
    };
    let after = start + REVIEW.len();
    let end = body[after..]
        .find("\n## ")
        .map(|i| after + i + 1)
        .unwrap_or(body.len());
    Some((start, end))
}

/// Whether a page cites papers, which sends it through pandoc.
pub(crate) fn cites(page: &Page) -> bool {
    !refs::citations(&without_code(&without_review(&page.body))).is_empty()
}

/// Markdown with citations to HTML through pandoc's citeproc, the reference list as the
/// last section. Pandoc's own markdown, with lists allowed straight after a paragraph as in
/// CommonMark; in-page citation links are left out because they do not survive the import.
fn pandoc_html(body: &str, bibs: &[PathBuf]) -> Res<String> {
    let mut cmd = Command::new(pandoc_on_path().ok_or_else(|| NO_PANDOC.to_string())?);
    cmd.args([
        "-f",
        "markdown+lists_without_preceding_blankline",
        "-t",
        "html5",
        "--wrap=none",
        "--citeproc",
    ]);
    // a .bib with Zotero's HTML marks goes to pandoc as a copy with LaTeX ones
    let mut copies = Vec::new();
    for (n, b) in bibs.iter().filter(|b| b.is_file()).enumerate() {
        let text = fs::read_to_string(b).map_err(|e| format!("{}: {e}", b.display()))?;
        let latex = latex_marks(&text);
        if latex == text {
            cmd.arg(format!("--bibliography={}", b.display()));
        } else {
            let copy = std::env::temp_dir().join(format!("yajna-{}-{n}.bib", std::process::id()));
            fs::write(&copy, latex).map_err(|e| e.to_string())?;
            cmd.arg(format!("--bibliography={}", copy.display()));
            copies.push(copy);
        }
    }
    let out = run_pandoc(cmd, body);
    for c in copies {
        let _ = fs::remove_file(c);
    }
    let html = out?
        .replace("<input type=\"checkbox\" checked=\"\" />", "☑ ")
        .replace("<input type=\"checkbox\" />", "☐ ");
    // Docs drops CSS classes on import, so the reference list's layout goes inline: each
    // entry a paragraph of its own with space after it. Docs also drops a negative
    // text-indent, so a hanging indent cannot be had; pandoc's wrapper div goes, because
    // Docs turns it into an empty paragraph.
    let html = CSL_ENTRY_RE.replace_all(
        &html,
        format!("<p style=\"{REFERENCE_STYLE}\">$entry</p>").as_str(),
    );
    Ok(REFS_DIV_RE.replace_all(&html, "$entries").into_owned())
}

const REFERENCE_STYLE: &str = "margin-top:0;margin-bottom:8pt;line-height:1.3;font-size:10pt";

static CSL_ENTRY_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)<div id="ref-[^"]*" class="csl-entry"[^>]*>\s*(?P<entry>.*?)\s*</div>"#)
        .unwrap()
});

static REFS_DIV_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)<div id="refs"[^>]*>\s*(?P<entries>.*?)\s*</div>"#).unwrap()
});

/// Zotero writes rich text in titles as HTML: `<i>`, `<b>`, `<sup>`, `<sub>`, and
/// `<span class="nocase">` for words title case must leave alone. pandoc reads BibTeX
/// fields as LaTeX, where those tags would print literally, so they become LaTeX commands.
/// Every word inside is braced and the group ends in `{}`, which is what keeps citeproc's
/// title case off species and gene names.
fn latex_marks(bib: &str) -> String {
    static MARKS: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
        [
            ("i", "\\emph"),
            ("b", "\\textbf"),
            ("sup", "\\textsuperscript"),
            ("sub", "\\textsubscript"),
        ]
        .into_iter()
        .map(|(tag, cmd)| {
            (
                Regex::new(&format!("(?s)<{tag}>(.*?)</{tag}>")).unwrap(),
                cmd,
            )
        })
        .chain([(
            Regex::new(r#"(?s)<span class="nocase">(.*?)</span>"#).unwrap(),
            "",
        )])
        .collect()
    });
    let protect = |s: &str| {
        let words: Vec<String> = s.split(' ').map(|w| format!("{{{w}}}")).collect();
        format!("{}{{}}", words.join(" "))
    };
    let mut out = bib.to_string();
    for (re, cmd) in MARKS.iter() {
        out = re
            .replace_all(&out, |c: &regex::Captures| {
                format!("{cmd}{{{}}}", protect(&c[1]))
            })
            .into_owned();
    }
    out
}

const NO_PANDOC: &str = "it cites papers, and rendering citations needs pandoc on PATH";

/// pandoc on PATH, looked up before spawning: under qemu-user a failed exec is not reported
/// to the parent, and the child exits 127 instead of the spawn failing as not found.
fn pandoc_on_path() -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join("pandoc"))
        .find(|p| p.is_file())
}

fn run_pandoc(mut cmd: Command, body: &str) -> Res<String> {
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => NO_PANDOC.to_string(),
            _ => format!("pandoc: {e}"),
        })?;
    let input = format!(
        "{}\n\n## References\n\n::: {{#refs}}\n:::\n",
        body.trim_end()
    );
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .map_err(|e| format!("pandoc: {e}"))?;
    let out = child
        .wait_with_output()
        .map_err(|e| format!("pandoc: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let why = match stderr.trim() {
            "" => out.status.to_string(),
            s => s.to_string(),
        };
        return Err(format!("pandoc: {why}"));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The HTML a doc is made from: a header with ID, title and status, then the body with
/// `[[links]]` to synced pages pointing at their docs, to the site when `[sync] site_url`
/// is set, and plain text otherwise. Citations are rendered when the page has any.
pub(crate) fn render(vault: &Vault, page: &Page, docs: &BTreeMap<String, String>) -> Res<String> {
    let site = vault.cfg.sync.site_url.clone();
    let body = map_outside_code(&without_review(&page.body), |prose| {
        LINK_RE
            .replace_all(prose, |c: &regex::Captures| {
                let inner = c[0].trim_start_matches("[[").trim_end_matches("]]");
                let (target, label) = match inner.split_once('|') {
                    Some((t, l)) => (t.trim(), Some(l.trim())),
                    None => (inner.trim(), None),
                };
                let text = label.unwrap_or(target).to_string();
                let id = target.split('@').next().unwrap_or("");
                match NS_ID_RE.captures(id) {
                    Some(m) if m.get(1).is_none() => {
                        if let Some(doc) = docs.get(&m[2]) {
                            format!("[{text}]({})", doc_url(doc))
                        } else if let Some(s) = &site {
                            format!("[{text}]({}/{}.html)", s.trim_end_matches('/'), &m[2])
                        } else {
                            text
                        }
                    }
                    _ => text,
                }
            })
            .into_owned()
    });
    // Docs drops <input> on import, so a task's state becomes a character
    let html_body = if cites(page) {
        pandoc_html(&body, &refs::page_bibliographies(vault, page))?
    } else {
        let mut opts = Options::empty();
        opts.insert(Options::ENABLE_TABLES);
        opts.insert(Options::ENABLE_TASKLISTS);
        let mut html_body = String::new();
        html::push_html(&mut html_body, Parser::new_ext(&body, opts));
        html_body
            .replace(
                "<input disabled=\"\" type=\"checkbox\" checked=\"\"/>\n",
                "☑ ",
            )
            .replace("<input disabled=\"\" type=\"checkbox\"/>\n", "☐ ")
    };
    let dir = page.path.parent().unwrap_or(&vault.root);
    let html_body = for_docs(&html_body, dir, &vault.root)?;
    // the upload is one multipart request, which Drive takes up to 5 MB
    if html_body.len() > 5 << 20 {
        return Err(format!(
            "{:.1} MB with its images inline, and Drive takes 5 MB in one upload; make the figures smaller",
            html_body.len() as f64 / (1 << 20) as f64
        ));
    }
    let id = page.id().unwrap_or("");
    let status = page.field("status").unwrap_or("");
    Ok(format!(
        "<html><head><meta charset=\"utf-8\"></head><body>\n<p><b>{}</b>{}{}</p>\n<h1>{}</h1>\n{html_body}</body></html>\n",
        esc(id),
        if status.is_empty() { String::new() } else { format!(" · {}", esc(status)) },
        if sync_field(page).map(|s| s.mode == "mirror").unwrap_or(false) {
            " · mirrored from the notebook; edits and comments here come back to it"
        } else {
            " · published from the notebook; comments here come back to it"
        },
        esc(page.field("title").unwrap_or(id))
    ))
}

static FIGURE_RE: LazyLock<Regex> = LazyLock::new(|| {
    // an image alone in its paragraph (pulldown-cmark), or pandoc's figure around one
    Regex::new(r#"(?s)<p>(?P<a><img [^>]*>)</p>|<figure>\s*(?P<b><img [^>]*>)\s*(?:<figcaption[^>]*>.*?</figcaption>\s*)?</figure>"#).unwrap()
});

static IMG_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<img [^>]*>"#).unwrap());

static ATTR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?P<k>[a-z]+)="(?P<v>[^"]*)""#).unwrap());

static PRE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?s)<pre[^>]*><code[^>]*>(?P<code>.*?)</code></pre>"#).unwrap());

const CODE_STYLE: &str =
    "font-size:9pt;line-height:1.2;background-color:#f3f3f3;margin-top:0;margin-bottom:8pt";

/// Docs keeps a font named alone, in double quotes, on a span; given a fallback list
/// (`'Roboto Mono',monospace`), or on the paragraph, it sets the text in Arial.
const CODE_FONT: &str = "font-family:&quot;Roboto Mono&quot;";

/// A caption with space under it, so the next paragraph does not run into it.
const CAPTION_STYLE: &str = "text-align:center;margin-bottom:12pt";

/// What Docs cannot take from the HTML as it is (issue #1). Its import cannot reach a local
/// file, so an image of the repo goes inline as a `data:` URI, and an image on its own
/// becomes a centred figure with its alt text as the caption under it. It drops `<pre>`,
/// so a fenced block becomes a paragraph set in a monospaced font, its lines and spaces kept.
fn for_docs(html: &str, dir: &Path, root: &Path) -> Res<String> {
    let mut failed = None;
    let mut inline = |img: &str| -> String {
        match embed(img, dir, root) {
            Ok(i) => i,
            Err(e) => {
                failed.get_or_insert(e);
                String::new()
            }
        }
    };
    let html = FIGURE_RE.replace_all(html, |c: &regex::Captures| {
        let img = c
            .name("a")
            .or(c.name("b"))
            .map(|m| m.as_str())
            .unwrap_or("");
        let alt = attr(img, "alt").unwrap_or_default();
        let mut out = format!("<p style=\"text-align:center\">{}</p>\n", inline(img));
        if !alt.is_empty() {
            out.push_str(&format!("<p style=\"{CAPTION_STYLE}\"><i>{alt}</i></p>\n"));
        }
        out
    });
    let html = IMG_RE.replace_all(&html, |c: &regex::Captures| {
        if c[0].contains("src=\"data:") {
            c[0].to_string()
        } else {
            inline(&c[0])
        }
    });
    if let Some(e) = failed {
        return Err(e);
    }
    let html = PRE_RE.replace_all(&html, |c: &regex::Captures| {
        let lines: Vec<String> = c["code"]
            .trim_end_matches('\n')
            .split('\n')
            .map(|l| l.replace(' ', "&nbsp;"))
            .collect();
        format!(
            "<p style=\"{CODE_STYLE}\"><span style=\"{CODE_FONT}\">{}</span></p>",
            lines.join("<br>")
        )
    });
    Ok(html.into_owned())
}

fn attr(tag: &str, key: &str) -> Option<String> {
    ATTR_RE
        .captures_iter(tag)
        .find(|c| &c["k"] == key)
        .map(|c| c["v"].to_string())
}

/// An `<img>` whose `src` is a file of the repo, with that file inline; one on the web is
/// left for Docs to fetch.
fn embed(img: &str, dir: &Path, root: &Path) -> Res<String> {
    let src = attr(img, "src").unwrap_or_default();
    if src.is_empty() || src.contains("://") || src.starts_with("data:") {
        return Ok(img.to_string());
    }
    let rel = percent_decode(&src.replace("&amp;", "&"));
    let path = if let Some(r) = rel.strip_prefix('/') {
        root.join(r)
    } else {
        dir.join(&rel)
    };
    let inside = path
        .canonicalize()
        .ok()
        .filter(|p| root.canonicalize().is_ok_and(|r| p.starts_with(r)));
    let Some(path) = inside.filter(|p| p.is_file()) else {
        return Err(format!("image {rel}: no such file in the repo"));
    };
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        _ => {
            return Err(format!(
                "image {rel}: Google Docs takes PNG, JPEG or GIF images"
            ))
        }
    };
    let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let data = base64(
        &bytes,
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/",
        true,
    );
    Ok(img.replacen(
        &format!("src=\"{src}\""),
        &format!("src=\"data:{mime};base64,{data}\""),
        1,
    ))
}

/// `%20` and the like back to bytes, as in a link's path; a `+` stays a `+`.
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match (
            b[i],
            s.get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok()),
        ) {
            (b'%', Some(x)) => {
                out.push(x);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(crate) fn hash(html: &str) -> String {
    format!("{:x}", Sha256::digest(html.as_bytes()))[..16].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pandoc_figures_become_a_picture_and_its_caption() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("a.gif"), b"GIF").unwrap();
        let html = "<figure>\n<img src=\"a.gif\" alt=\"Figure 1. A.\" />\n<figcaption aria-hidden=\"true\">Figure 1. A.</figcaption>\n</figure>\n<pre class=\"mermaid\"><code>a\n  b</code></pre>";
        assert_eq!(
            for_docs(html, root, root).unwrap(),
            format!(
                "<p style=\"text-align:center\"><img src=\"data:image/gif;base64,R0lG\" alt=\"Figure 1. A.\" /></p>\n<p style=\"{CAPTION_STYLE}\"><i>Figure 1. A.</i></p>\n\n<p style=\"{CODE_STYLE}\"><span style=\"{CODE_FONT}\">a<br>&nbsp;&nbsp;b</span></p>"
            )
        );
        // a picture on the web is left for Docs to fetch, inline with the text
        let web = "<p>see <img src=\"https://x.org/a.png\" alt=\"\" /> here</p>";
        assert_eq!(for_docs(web, root, root).unwrap(), web);
    }

    #[test]
    fn zotero_html_marks_become_case_protected_latex() {
        assert_eq!(
            latex_marks("title={Stalks in <i>Caulobacter crescentus</i> and Ca<sup>2+</sup>},"),
            "title={Stalks in \\emph{{Caulobacter} {crescentus}{}} and Ca\\textsuperscript{{2+}{}}},"
        );
        assert_eq!(
            latex_marks(r#"title={A <span class="nocase">pH</span> sensor},"#),
            "title={A {{pH}{}} sensor},"
        );
        assert_eq!(latex_marks("title={Plain},"), "title={Plain},");
    }
}
