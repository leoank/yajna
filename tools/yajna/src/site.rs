//! The static site, rendered from the index only: a page per page, a project's
//! with the experiment tree, the log, and reading notes. And what of it the app shows too: markdown
//! and the tree, with the app's own links.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use pulldown_cmark::{html, CowStr, Event, LinkType, Options, Parser, Tag, TagEnd};
use serde_json::Value;

use crate::index::query::{Entity, LogEntry};
use crate::index::Index;
use crate::query;
use crate::vault::{Res, Vault, LINK_RE, NS_ID_RE};

/// The app's look (ADR-0041): its own tokens, so a published notebook reads like the one served,
/// and what a page of the static site is made of.
pub(crate) static TOKENS: LazyLock<String> = LazyLock::new(|| {
    let notes = regex::Regex::new(r"(?s)\s*/\*.*?\*/").unwrap();
    let css = include_str!("../../yajna-serve/web/src/tokens.css");
    notes.replace_all(css, "").into_owned()
});
pub(crate) const CSS: &str = r#"
*{box-sizing:border-box}
html,body{margin:0;background:var(--bg);color:var(--text)}
body{font:var(--t4)/1.55 var(--font);-webkit-font-smoothing:antialiased;text-rendering:optimizeLegibility}
a{color:var(--accent);text-decoration:none}a:hover{text-decoration:underline;text-underline-offset:2px}
code,pre{font-family:var(--mono);font-size:.92em}
::selection{background:var(--hover)}
header.top{position:sticky;top:0;z-index:1;display:flex;align-items:center;gap:16px;min-height:52px;padding:0 20px;background:var(--surface);border-bottom:1px solid var(--line)}
.brand{display:flex;align-items:center;gap:10px;color:var(--text);font-weight:var(--strong);letter-spacing:-.01em;min-width:0}
.brand:hover{text-decoration:none}
.mark{width:26px;height:26px;border-radius:var(--r1);background:var(--accent);color:var(--accent-text);display:grid;place-items:center;font-weight:var(--strong);font-size:var(--t3);flex:none}
nav{display:flex;gap:2px;margin-left:auto;overflow-x:auto}
nav a{color:var(--text-2);padding:6px 10px;border-radius:var(--r1);white-space:nowrap}
nav a:hover{background:var(--hover);color:var(--text);text-decoration:none}
main{max-width:1040px;margin:0 auto;padding:28px 32px 64px}
h1{margin:8px 0 20px;font-size:var(--t6);line-height:1.25;letter-spacing:-.02em;font-weight:var(--strong)}
h2{margin:30px 0 10px;font-size:var(--t2);font-weight:var(--strong);letter-spacing:.06em;text-transform:uppercase;color:var(--text-3)}
.head{display:flex;flex-wrap:wrap;gap:8px;align-items:center}
.id{font-family:var(--mono);font-size:var(--t2);color:var(--text-3);white-space:nowrap}
.chip{display:inline-flex;align-items:center;height:22px;padding:0 8px;border-radius:var(--round);font-size:var(--t2);font-weight:var(--mid);background:var(--tone-tint,var(--surface-2));color:var(--tone,var(--text-2));white-space:nowrap;vertical-align:middle}
.card{background:var(--surface);border:1px solid var(--line);border-radius:var(--r2);box-shadow:var(--shadow);margin:0 0 16px;overflow-x:auto}
.card.pad{padding:16px 18px}
table{border-collapse:collapse;font-size:var(--t3)}
.card>table{width:100%}
th{text-align:left;font-weight:var(--mid);color:var(--text-3);font-size:var(--t2);padding:8px 14px;border-bottom:1px solid var(--line);white-space:nowrap}
td{padding:8px 14px;border-bottom:1px solid var(--line);vertical-align:top}
tr:last-child td{border-bottom:0}
td:first-child a{white-space:nowrap}
.meta td:first-child{color:var(--text-3);white-space:nowrap;width:1%}
.tl td:first-child{white-space:nowrap;color:var(--text-3);font-family:var(--mono);font-size:var(--t2);width:1%}
.tl td:nth-child(2){white-space:nowrap;color:var(--text-3);width:1%}
.list{list-style:none;margin:0 0 16px;padding:0}
.list li{display:flex;flex-wrap:wrap;align-items:center;gap:10px;padding:10px 14px;border-bottom:1px solid var(--line)}
.list li:last-child{border-bottom:0}
.prose{font-size:var(--t4);line-height:1.68;overflow-wrap:anywhere}
.prose h1,.prose h2,.prose h3{color:var(--text);text-transform:none;letter-spacing:-.01em;line-height:1.3;margin:1.6em 0 .5em;font-weight:var(--strong)}
.prose h1{font-size:var(--t5)}.prose h2{font-size:var(--t5)}.prose h3{font-size:var(--t4)}
.prose>:first-child{margin-top:0}
.prose p{margin:.6em 0}
.prose ul,.prose ol{padding-left:1.4em}
.prose li{margin:.2em 0}
.prose li:has(>input[type=checkbox]){list-style:none;margin-left:-1.3em}
.prose input[type=checkbox]{accent-color:var(--accent);margin-right:6px}
.prose code{background:var(--surface-2);padding:1px 5px;border-radius:4px}
.prose pre{background:var(--surface-2);padding:12px 14px;border-radius:var(--r1);overflow:auto}
.prose pre code{background:none;padding:0}
.prose table{display:block;overflow:auto}
.prose th,.prose td{padding:6px 10px}
.prose blockquote{margin:.8em 0;padding:2px 14px;border-left:3px solid var(--line-strong);color:var(--text-2)}
.prose blockquote[class]::before{display:block;font-size:var(--t2);font-weight:var(--strong)}
.prose blockquote[class]{border-color:var(--accent);color:inherit}
.prose .markdown-alert-note::before{content:'Note'}.prose .markdown-alert-tip::before{content:'Tip'}.prose .markdown-alert-important::before{content:'Important'}.prose .markdown-alert-warning::before{content:'Warning'}.prose .markdown-alert-caution::before{content:'Caution'}
.prose img,.prose video{max-width:100%;height:auto;border-radius:var(--r1)}
.tree{overflow-x:auto;padding:8px}.tree svg{display:block}
svg text{font:var(--t1) var(--font);fill:var(--text-2);paint-order:stroke;stroke:var(--surface);stroke-width:3px;stroke-linejoin:round}
svg .edge{stroke:var(--line-strong);stroke-width:2}
svg .influence{stroke:var(--accent);stroke-width:1.5;stroke-dasharray:4 3}
svg circle{fill:var(--surface);stroke:var(--text-2);stroke-width:1.5}
svg circle[data-is]{fill:var(--tone)}
svg circle.draft{fill-opacity:.35;stroke-dasharray:3 2}
@media (max-width:640px){header.top{padding:0 12px;gap:8px}main{padding:18px 16px 48px}.brand span:last-child{display:none}}
"#;

pub(crate) fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Who a page is rendered for, which decides how its links are written.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum For {
    /// the web app (ADR-0041), at its own routes: `p/<ID>`, `files/<root>/<path>`
    App,
    /// a static site or a snapshot, a file a page: `<ID>.html`
    Site,
}

/// The address of the page `id`; a reading note's ID is `@key`.
fn href(to: For, id: &str) -> String {
    match (to, id.strip_prefix('@')) {
        (For::App, _) => format!("p/{id}"),
        (For::Site, Some(key)) => format!("ref-{key}.html"),
        (For::Site, None) => format!("{id}.html"),
    }
}

/// A link someone wrote by hand to an address from before the app had one form, as the app's:
/// `<ID>.html`, `files/#<root>/<path>`.
fn in_app(ix: Option<&Index>, link: &str) -> Option<String> {
    let link = link.strip_prefix("./").unwrap_or(link);
    if let Some(path) = link.strip_prefix("files/#") {
        return Some(format!("files/{path}"));
    }
    let id = link.split('#').next()?.strip_suffix(".html")?;
    let id = match id.strip_prefix("ref-") {
        Some(key) => format!("@{key}"),
        None => id.to_string(),
    };
    ix?.entity(&id).map(|e| href(For::App, &e.id))
}

/// A link written by hand to a file beside the page, `files/data.csv`, that reads as one of the
/// app's own addresses: with `./` before it, which none of those has.
fn beside(ix: Option<&Index>, link: &str) -> Option<String> {
    let (first, rest) = link.split_once('/')?;
    let page = first == "p" && ix.is_some_and(|ix| ix.entity(rest).is_some());
    (["p", "c", "files", "reviews"].contains(&first) && !page).then(|| format!("./{link}"))
}

/// `[[ID]]`, `[[ID@3|label]]`, `[[ns/ID]]` and `@citekey` in markdown become links.
fn linkify(ix: &Index, md: &str, to: For) -> String {
    crate::vault::map_outside_code(md, |prose| linkify_prose(ix, prose, to))
}

fn linkify_prose(ix: &Index, md: &str, to: For) -> String {
    let out = LINK_RE.replace_all(md, |c: &regex::Captures| {
        let inner = c[0].trim_start_matches("[[").trim_end_matches("]]");
        let (target, label) = match inner.split_once('|') {
            Some((t, l)) => (t.trim(), Some(l.trim())),
            None => (inner.trim(), None),
        };
        let (id_part, version) = match target.split_once('@') {
            Some((t, v)) => (t, Some(v)),
            None => (target, None),
        };
        let Some(m) = NS_ID_RE.captures(id_part) else {
            return c[0].to_string();
        };
        let text = label.map(str::to_string).unwrap_or_else(|| {
            format!(
                "{target}{}",
                version.map(|v| format!("@{v}")).unwrap_or_default()
            )
        });
        if m.get(1).is_some() {
            // another repo: no page here, keep it readable
            return format!("`{text}`");
        }
        let id = &m[2];
        if ix.entity(id).is_some() {
            format!("[{text}]({})", href(to, id))
        } else {
            format!("`{text}`")
        }
    });
    let cite = regex::Regex::new(r"(^|[^\w/.`])-?@([A-Za-z][A-Za-z0-9:_-]*[A-Za-z0-9])").unwrap();
    cite.replace_all(&out, |c: &regex::Captures| {
        let key = &c[2];
        if ix.entity(&format!("@{key}")).is_some() {
            format!("{}[@{key}]({})", &c[1], href(to, &format!("@{key}")))
        } else {
            c[0].to_string()
        }
    })
    .into_owned()
}

/// Markdown as HTML. Each image's source is what `img` gives for it, or as it is written. For the
/// app, raw HTML is shown as text: a file a run wrote must not run as part of it.
fn markdown_with(
    ix: Option<&Index>,
    md: &str,
    to: For,
    img: &dyn Fn(&str) -> Option<String>,
) -> String {
    let text = match ix {
        Some(ix) => linkify(ix, md, to),
        None => md.to_string(),
    };
    let mut out = String::new();
    html::push_html(&mut out, events(ix, &text, to, img));
    videos(&out)
}

/// Markdown whose links are made, as what is drawn of it.
fn events<'a>(
    ix: Option<&'a Index>,
    text: &'a str,
    to: For,
    img: &'a dyn Fn(&str) -> Option<String>,
) -> impl Iterator<Item = Event<'a>> {
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_TASKLISTS);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    // `> [!IMPORTANT]` and its kin
    opts.insert(Options::ENABLE_GFM);
    Parser::new_ext(text, opts).map(move |mut ev| {
        match &mut ev {
            Event::Start(Tag::Image { dest_url, .. }) => {
                if let Some(src) = img(dest_url) {
                    *dest_url = CowStr::from(src);
                }
            }
            Event::Start(Tag::Link { dest_url, .. }) if to == For::App => {
                if let Some(at) = in_app(ix, dest_url).or_else(|| beside(ix, dest_url)) {
                    *dest_url = CowStr::from(at);
                }
            }
            _ => {}
        }
        match ev {
            Event::Html(h) | Event::InlineHtml(h) if to == For::App => Event::Text(h),
            ev => ev,
        }
    })
}

/// Markdown for the app in which a file of the repository and a decision record are links too: `file`
/// says where a code span leads, `record` where an `ADR-0007` in the prose does.
pub(crate) fn markdown_with_files(
    ix: &Index,
    md: &str,
    file: &dyn Fn(&str) -> Option<String>,
    record: &dyn Fn(&str) -> Option<String>,
) -> String {
    static ADR_RE: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\bADR-\d{4}\b").unwrap());
    fn link<'a>(to: String, what: Event<'a>) -> [Event<'a>; 3] {
        let start = Tag::Link {
            link_type: LinkType::Inline,
            dest_url: to.into(),
            title: "".into(),
            id: "".into(),
        };
        [Event::Start(start), what, Event::End(TagEnd::Link)]
    }
    let text = linkify(ix, md, For::App);
    let mut out = Vec::new();
    // inside a link or a block of code a name is what it is
    let mut inside = 0;
    for ev in events(Some(ix), &text, For::App, &|_| None) {
        match ev {
            Event::Start(Tag::Link { .. } | Tag::CodeBlock(_)) => inside += 1,
            Event::End(TagEnd::Link | TagEnd::CodeBlock) => inside -= 1,
            _ => {}
        }
        match ev {
            Event::Code(ref code) if inside == 0 => match file(code) {
                Some(to) => out.extend(link(to, ev)),
                None => out.push(ev),
            },
            Event::Text(ref said) if inside == 0 && ADR_RE.is_match(said) => {
                let mut last = 0;
                for m in ADR_RE.find_iter(said) {
                    let Some(to) = record(m.as_str()) else {
                        continue;
                    };
                    out.push(Event::Text(said[last..m.start()].to_string().into()));
                    out.extend(link(to, Event::Text(m.as_str().to_string().into())));
                    last = m.end();
                }
                out.push(Event::Text(said[last..].to_string().into()));
            }
            ev => out.push(ev),
        }
    }
    let mut html = String::new();
    html::push_html(&mut html, out.into_iter());
    videos(&html)
}

/// A line of markdown for the static site, the paragraph around it dropped.
fn inline(ix: &Index, md: &str) -> String {
    let html = markdown_with(Some(ix), md, For::Site, &|_| None);
    let html = html.trim().trim_start_matches("<p>");
    html.trim_end_matches("</p>").to_string()
}

/// Markdown for the app and its files view: links and citations when the index is at hand.
pub(crate) fn markdown_for_app(ix: Option<&Index>, md: &str) -> String {
    markdown_with(ix, md, For::App, &|_| None)
}

/// The extensions a browser plays in `<video>`.
const VIDEO: &[&str] = &["mp4", "m4v", "webm", "mov", "ogv"];

/// `![caption](clip.mp4)` as a player: an image whose file is a video becomes `<video>`
/// with controls, its alt text as the label. Raw HTML never reaches here as tags (the
/// viewer shows it as text), so only markdown's own images are turned.
fn videos(html: &str) -> String {
    static IMG: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r#"<img src="(?P<src>[^"]*)" alt="(?P<alt>[^"]*)"(?: title="[^"]*")? />"#)
            .unwrap()
    });
    IMG.replace_all(html, |c: &regex::Captures| {
        let src = &c["src"];
        // the file's own name: a served page's src is the files API with it in `path=`
        let target = src.split('#').next().unwrap_or("");
        let path = match target.split_once("?path=") {
            Some((_, p)) => p.split('&').next().unwrap_or(""),
            None => target.split('?').next().unwrap_or(""),
        };
        let ext = path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
        if VIDEO.contains(&ext.as_str()) {
            format!("<video controls playsinline preload=\"metadata\" src=\"{src}\" aria-label=\"{0}\" title=\"{0}\"></video>", &c["alt"])
        } else {
            c[0].to_string()
        }
    })
    .into_owned()
}

pub(crate) fn page(site: &Site, title: &str, nav: &str, body: &str) -> String {
    let mark: String = site
        .name
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default();
    format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{} · {}</title><style>{}{CSS}</style></head>\n<body><header class=\"top\"><a class=\"brand\" href=\"index.html\"><span class=\"mark\">{}</span><span>{}</span></a><nav><a href=\"index.html\">home</a><a href=\"log.html\">log</a><a href=\"tasks.html\">tasks</a>{nav}</nav></header>\n<main>{body}</main>\n</body></html>\n",
        esc(title),
        esc(&site.name),
        *TOKENS,
        esc(&mark),
        esc(&site.name)
    )
}

/// What every page of one render shares: the notebook's name, and where its images come from and
/// go to.
pub(crate) struct Site<'a> {
    pub(crate) name: String,
    pub(crate) repo: &'a Path,
    pub(crate) out: &'a Path,
}

impl Site<'_> {
    /// The source of an image a page at `dir` (relative to the repo) gives as `src`: a copy under
    /// `media/`, so the site carries its pictures and videos. None leaves `src` as written: a URL,
    /// an absolute path, or a file that is not there.
    pub(crate) fn image(&self, dir: &Path, src: &str) -> Option<String> {
        let rel = repo_relative(dir, src)?;
        let ext = rel.rsplit_once('.')?.1.to_ascii_lowercase();
        if !["png", "jpg", "jpeg", "gif", "svg", "webp", "avif"].contains(&ext.as_str())
            && !VIDEO.contains(&ext.as_str())
        {
            return None;
        }
        let from = self.repo.join(&rel);
        let meta = fs::metadata(&from).ok().filter(|m| m.is_file())?;
        let to = self.out.join("media").join(&rel);
        let stale = match fs::metadata(&to) {
            Ok(t) => t.len() != meta.len() || t.modified().ok() < meta.modified().ok(),
            Err(_) => true,
        };
        if stale {
            fs::create_dir_all(to.parent()?).ok()?;
            fs::copy(&from, &to).ok()?;
        }
        Some(format!("media/{}", url_escape(&rel)))
    }
}

/// `src` (relative, as markdown wrote it, percent-escapes and all) from `dir`, as a path
/// relative to the repo with `/` between its parts; None for a URL, an absolute path, an
/// anchor, or one that climbs out of the repo.
fn repo_relative(dir: &Path, src: &str) -> Option<String> {
    let first = src.split(['/', '?', '#']).next().unwrap_or("");
    if src.is_empty() || src.starts_with(['/', '#', '?', '\\']) || first.contains(':') {
        return None;
    }
    let mut parts: Vec<String> = dir
        .iter()
        .map(|c| c.to_string_lossy().into_owned())
        .collect();
    for seg in src.split(['?', '#']).next()?.split('/') {
        match url_unescape(seg)?.as_str() {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            s if s.contains(['\\', '\0']) => return None,
            s => parts.push(s.to_string()),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn url_unescape(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Percent-escapes for a path in a URL: everything but letters, digits, `-._~/`.
pub(crate) fn url_escape(s: &str) -> String {
    s.bytes()
        .map(|c| match c {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                (c as char).to_string()
            }
            _ => format!("%{c:02X}"),
        })
        .collect()
}

/// A page's outcome as lists show it: a stale session's `pending` reads `stale` (ADR-0057).
pub(crate) fn shown_outcome(e: &Entity) -> Option<String> {
    crate::session::shown_outcome(
        &e.etype,
        &e.meta,
        e.outcome.as_deref(),
        crate::vault::clock(),
    )
}

/// A word as a chip, coloured by what it means (`data-is`, tokens.css).
fn chip(is: &str, title: &str) -> String {
    let title = match title {
        "" => String::new(),
        t => format!(" title=\"{}\"", esc(t)),
    };
    let (is, said) = (esc(is), esc(&is.replace('_', " ")));
    format!("<span class=\"chip\" data-is=\"{is}\"{title}>{said}</span>")
}

fn status_span(e: &Entity) -> String {
    let words = [e.status.clone(), shown_outcome(e)];
    let mut chips: Vec<String> = words.iter().flatten().map(|w| chip(w, "")).collect();
    if e.draft_conclusion() {
        chips.push(chip("draft", "an agent's conclusion, awaiting approval"));
    }
    chips.join(" ")
}

fn link_to(ix: &Index, id: &str) -> String {
    match ix.entity(id) {
        Some(e) => format!(
            "<a href=\"{}\" title=\"{}\">{}</a>",
            href(For::Site, id),
            esc(&e.title),
            esc(id)
        ),
        None => format!("<code>{}</code>", esc(id)),
    }
}

/// The folders `yajna serve` shows under Files, by name and directory (ADR-0028).
#[derive(Default)]
pub(crate) struct Folders {
    pub repo: PathBuf,
    pub roots: Vec<(String, PathBuf)>,
}

impl Folders {
    /// Where the files view has a path (as frontmatter gives it, relative to the repo, or
    /// absolute): `<root>/<rest>`; none under no root.
    pub(crate) fn at(&self, value: &str) -> Option<String> {
        let path = Path::new(value.trim_end_matches('/'));
        let abs = if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.repo.join(path)
        };
        let abs: PathBuf = abs.components().collect();
        self.roots.iter().find_map(|(name, root)| {
            let rest = abs.strip_prefix(root).ok()?;
            let rest = rest.to_string_lossy();
            Some(if rest.is_empty() {
                name.clone()
            } else {
                format!("{name}/{rest}")
            })
        })
    }
}

/// Frontmatter as a table; IDs inside values become links.
fn meta_table(ix: &Index, e: &Entity) -> String {
    let mut rows = String::new();
    if let Some(obj) = e.meta.as_object() {
        for (k, v) in obj {
            if ["id", "type", "title", "schema_version"].contains(&k.as_str()) {
                continue;
            }
            let shown = match v {
                Value::Null => continue,
                Value::Array(a) if a.is_empty() => continue,
                Value::String(s) => s.clone(),
                Value::Array(a) => a
                    .iter()
                    .map(|x| match x {
                        Value::String(s) => s.clone(),
                        o => o.to_string(),
                    })
                    .collect::<Vec<_>>()
                    .join(", "),
                other => other.to_string(),
            };
            let shown = NS_ID_RE
                .replace_all(&esc(&shown), |c: &regex::Captures| {
                    if c.get(1).is_some() {
                        c[0].to_string()
                    } else {
                        link_to(ix, &c[2])
                    }
                })
                .into_owned();
            rows.push_str(&format!("<tr><td>{}</td><td>{shown}</td></tr>\n", esc(k)));
        }
    }
    if rows.is_empty() {
        return String::new();
    }
    format!("<div class=\"card\"><table class=\"meta\">{rows}</table></div>")
}

fn log_rows(ix: &Index, entries: &[LogEntry]) -> String {
    let mut out = String::from("<div class=\"card\"><table class=\"tl\">");
    for m in entries {
        out.push_str(&format!(
            "<tr><td title=\"{}:{}\">{} {}</td><td>{}</td><td>{}</td></tr>\n",
            esc(&m.path),
            m.line,
            esc(&m.date),
            esc(&m.time),
            esc(&m.author),
            inline(ix, &m.text)
        ));
    }
    out.push_str("</table></div>");
    out
}

/// A node's label: a date ID on two lines (`EXP-20261016` over `rq1407`), so neighbouring
/// labels fit between nodes; a counter ID on one.
fn node_label(id: &str, x: f64) -> String {
    match id.rsplit_once('-') {
        Some((head, tail)) if head.contains('-') => format!(
            "<tspan x=\"{x}\">{}</tspan><tspan x=\"{x}\" dy=\"12\">{}</tspan>",
            esc(head),
            esc(tail)
        ),
        _ => esc(id),
    }
}

/// The AutoGo-style experiment tree: themes as rows, experiments in creation order,
/// outcome as colour, a solid line along each theme and dotted lines for `influenced_by`.
pub(crate) fn tree_svg(ix: &Index, project: &str, to: For) -> String {
    let themes = query::tree(ix, project);
    if themes.is_empty() {
        return String::new();
    }
    let (x0, dx, dy, r) = (140.0, 120.0, 60.0, 9.0);
    let mut pos: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    let mut nodes = String::new();
    let mut lines = String::new();
    let mut widest = 0usize;
    for (row, (theme, exps)) in themes.iter().enumerate() {
        let y = 30.0 + row as f64 * dy;
        nodes.push_str(&format!(
            "<text x=\"8\" y=\"{}\">{}</text>\n",
            y + 4.0,
            esc(if theme.is_empty() {
                "(no theme)"
            } else {
                theme
            })
        ));
        for (col, e) in exps.iter().enumerate() {
            let x = x0 + col as f64 * dx;
            pos.insert(e.id.clone(), (x, y));
            if col > 0 {
                lines.push_str(&format!(
                    "<line class=\"edge\" x1=\"{}\" y1=\"{y}\" x2=\"{}\" y2=\"{y}\"/>\n",
                    x - dx + r,
                    x - r
                ));
            }
            // the outcome says its colour (`data-is`); a conclusion no human has approved yet is
            // drawn as a draft (ADR-0042)
            let is = match e.outcome.as_deref() {
                Some(o) => format!(" data-is=\"{}\"", esc(o)),
                None => String::new(),
            };
            let (class, state) = if e.draft_conclusion() {
                let outcome = e.outcome.as_deref().unwrap_or("no outcome");
                (
                    " class=\"draft\"",
                    format!("concluded, {outcome}; draft conclusion, awaiting approval"),
                )
            } else {
                ("", e.status.clone().unwrap_or_default())
            };
            nodes.push_str(&format!(
                "<a href=\"{}\"><circle{class}{is} cx=\"{x}\" cy=\"{y}\" r=\"{r}\"><title>{}: {} ({})</title></circle><text x=\"{x}\" y=\"{}\" text-anchor=\"middle\">{}</text></a>\n",
                href(to, &e.id),
                esc(&e.id),
                esc(&e.title),
                esc(&state),
                y + r + 14.0,
                node_label(&e.id, x)
            ));
        }
        widest = widest.max(exps.len());
    }
    for exps in themes.values() {
        for e in exps {
            for (dst, _, ctx) in ix.links(&e.id) {
                if ctx != "influenced_by" {
                    continue;
                }
                if let (Some((x1, y1)), Some((x2, y2))) = (pos.get(&dst), pos.get(&e.id)) {
                    lines.push_str(&format!(
                        "<line class=\"influence\" x1=\"{x1}\" y1=\"{y1}\" x2=\"{x2}\" y2=\"{y2}\"/>\n"
                    ));
                }
            }
        }
    }
    let width = x0 + widest as f64 * dx;
    let height = 30.0 + themes.len() as f64 * dy;
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\">\n{lines}{nodes}</svg>"
    )
}

/// A project's experiments with the one-line description the project page gives each.
fn experiments_table(ix: &Index, project: &str) -> String {
    let exps = ix.entities(
        "WHERE type = 'experiment' AND project = ?1",
        &[&project.to_string()],
    );
    if exps.is_empty() {
        return String::new();
    }
    let mut out = String::from(
        "<h2>Experiments</h2><div class=\"card\"><table><tr><th>id</th><th>status</th><th>title</th><th>in short</th></tr>\n",
    );
    for e in exps {
        out.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
            link_to(ix, &e.id),
            status_span(&e),
            esc(&e.title),
            inline(ix, &ix.note(project, &e.id).unwrap_or_default())
        ));
    }
    out.push_str("</table></div>");
    out
}

fn runs_table(ix: &Index, experiment: &str) -> String {
    let rows = ix.results(experiment);
    let runs = ix.entities(
        "WHERE type = 'run' AND experiment = ?1",
        &[&experiment.to_string()],
    );
    if rows.is_empty() && runs.is_empty() {
        return String::new();
    }
    let mut columns: Vec<String> = Vec::new();
    for r in &rows {
        for (k, _, _) in &r.metrics {
            if !columns.contains(k) {
                columns.push(k.clone());
            }
        }
    }
    let mut out = String::from(
        "<h2>Runs</h2><div class=\"card\"><table><tr><th>run</th><th>status</th><th>finished</th><th>in short</th>",
    );
    for c in &columns {
        out.push_str(&format!("<th>{}</th>", esc(c)));
    }
    out.push_str("</tr>\n");
    let mut seen = Vec::new();
    for run in &runs {
        seen.push(run.id.clone());
        let row = rows.iter().find(|r| r.run == run.id);
        out.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td>",
            link_to(ix, &run.id),
            status_span(run),
            esc(run
                .meta
                .get("finished")
                .and_then(|v| v.as_str())
                .unwrap_or("")),
            inline(ix, &ix.note(experiment, &run.id).unwrap_or_default())
        ));
        for c in &columns {
            let v = row
                .and_then(|r| r.metrics.iter().find(|(k, _, _)| k == c))
                .map(|(_, v, _)| v.clone())
                .unwrap_or_default();
            out.push_str(&format!("<td>{}</td>", esc(&v)));
        }
        out.push_str("</tr>\n");
    }
    for r in rows.iter().filter(|r| !seen.contains(&r.run)) {
        out.push_str(&format!(
            "<tr><td>{}</td><td></td><td>{}</td><td></td>",
            esc(&r.run),
            esc(&r.finished)
        ));
        for c in &columns {
            let v = r
                .metrics
                .iter()
                .find(|(k, _, _)| k == c)
                .map(|(_, v, _)| v.clone())
                .unwrap_or_default();
            out.push_str(&format!("<td>{}</td>", esc(&v)));
        }
        out.push_str("</tr>\n");
    }
    out.push_str("</table></div>");
    out
}

fn entity_page(ix: &Index, e: &Entity, site: &Site) -> String {
    let mut body = format!(
        "<div class=\"head\"><span class=\"id\">{}</span><span class=\"chip\">{}</span>{}</div><h1>{}</h1>\n{}\n",
        esc(&e.id),
        esc(&e.etype),
        status_span(e),
        esc(&e.title),
        meta_table(ix, e)
    );
    if e.etype == "project" {
        let svg = tree_svg(ix, &e.id, For::Site);
        if !svg.is_empty() {
            body.push_str(&format!(
                "<h2>Experiment tree</h2>\n<div class=\"card tree\">{svg}</div>\n"
            ));
        }
        body.push_str(&experiments_table(ix, &e.id));
    }
    // the page's own text, its images from beside its file
    let dir = Path::new(&e.path).parent().unwrap_or(Path::new(""));
    let text = markdown_with(Some(ix), &e.body, For::Site, &|src| site.image(dir, src));
    if !text.trim().is_empty() {
        body.push_str(&format!("<div class=\"card pad prose\">{text}</div>"));
    }
    if e.etype == "experiment" {
        body.push_str(&runs_table(ix, &e.id));
    }
    let back = ix.backlinks(&e.id);
    if !back.is_empty() {
        body.push_str("<h2>Linked from</h2><ul class=\"card list\">");
        let mut seen = Vec::new();
        for (src, ctx) in back {
            if seen.contains(&src) {
                continue;
            }
            seen.push(src.clone());
            let title = ix.entity(&src).map(|s| s.title).unwrap_or_default();
            body.push_str(&format!(
                "<li>{} {} <span class=\"chip\">{}</span></li>",
                link_to(ix, &src),
                esc(&title),
                esc(&ctx)
            ));
        }
        body.push_str("</ul>");
    }
    let mentions = ix.mentions(&e.id);
    if !mentions.is_empty() {
        body.push_str("<h2>Log</h2>");
        body.push_str(&log_rows(ix, &mentions));
    }
    let nav = match &e.project {
        Some(p) if p != &e.id => format!("<a href=\"{}\">{}</a>", href(For::Site, p), esc(p)),
        _ => String::new(),
    };
    page(site, &format!("{} {}", e.id, e.title), &nav, &body)
}

fn index_page(ix: &Index, site: &Site) -> String {
    let mut body = format!(
        "<h1>{}</h1>\n<h2>Projects</h2><div class=\"card\"><table>",
        esc(&site.name)
    );
    body.push_str("<tr><th>id</th><th>title</th><th>status</th><th>experiments</th></tr>");
    for p in ix.entities("WHERE type = 'project'", &[]) {
        let n = ix
            .entities("WHERE type = 'experiment' AND project = ?1", &[&p.id])
            .len();
        body.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{n}</td></tr>\n",
            link_to(ix, &p.id),
            esc(&p.title),
            status_span(&p)
        ));
    }
    body.push_str("</table></div>");
    for (etype, heading) in [
        ("protocol", "Protocols"),
        ("material", "Materials"),
        ("equipment", "Equipment"),
        ("build", "Builds"),
        ("analysis", "Analyses"),
        ("artifact", "Artifacts"),
        ("doc", "Docs"),
        ("review", "Review pages"),
        ("agent_session", "Agent sessions"),
        ("lesson", "Lessons"),
        ("reference", "Reading notes"),
    ] {
        let items = ix.entities("WHERE type = ?1", &[&etype.to_string()]);
        if items.is_empty() {
            continue;
        }
        body.push_str(&format!("<h2>{heading}</h2><ul class=\"card list\">"));
        for e in items {
            body.push_str(&format!(
                "<li>{} {} {}</li>",
                link_to(ix, &e.id),
                esc(&e.title),
                status_span(&e)
            ));
        }
        body.push_str("</ul>");
    }
    page(site, "Overview", "", &body)
}

fn log_page(ix: &Index, site: &Site) -> String {
    let mut entries = ix.log();
    entries.reverse();
    page(
        site,
        "Log",
        "",
        &format!("<h1>Log</h1>\n{}", log_rows(ix, &entries)),
    )
}

fn tasks_page(ix: &Index, site: &Site) -> String {
    let mut body = String::from("<h1>Tasks</h1><div class=\"card\"><table>");
    for t in ix.tasks(true) {
        let where_ = match &t.id {
            Some(id) => link_to(ix, id),
            None => esc(&t.path),
        };
        body.push_str(&format!(
            "<tr><td>{}</td><td title=\"{}:{}\">{where_}</td><td>{}</td><td>{}</td></tr>\n",
            if t.done { "&#x2611;" } else { "&#x2610;" },
            esc(&t.path),
            t.line,
            esc(t.section.as_deref().unwrap_or("")),
            inline(ix, &t.text)
        ));
    }
    body.push_str("</table></div>");
    page(site, "Tasks", "", &body)
}

pub fn site_dir(vault: &Vault) -> PathBuf {
    crate::index::checkout_path(vault).with_extension("site")
}

/// Write every page; returns the page count.
pub fn render(vault: &Vault, out: &Path) -> Res<usize> {
    let ix = Index::open(vault, false)?;
    fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut n = 0;
    let site = Site {
        name: vault.namespace().unwrap_or("notebook").to_string(),
        repo: &vault.root,
        out,
    };
    let mut put = |name: String, text: String| -> Res<()> {
        fs::write(out.join(&name), text).map_err(|e| format!("{name}: {e}"))?;
        n += 1;
        Ok(())
    };
    put("index.html".into(), index_page(&ix, &site))?;
    put("log.html".into(), log_page(&ix, &site))?;
    put("tasks.html".into(), tasks_page(&ix, &site))?;
    for e in ix.entities("", &[]) {
        put(href(For::Site, &e.id), entity_page(&ix, &e, &site))?;
    }
    Ok(n)
}

pub fn cmd_site(vault: &Vault, out: Option<&Path>) -> Res<i32> {
    let out = out
        .map(Path::to_path_buf)
        .unwrap_or_else(|| site_dir(vault));
    let n = render(vault, &out)?;
    println!("{}: {}", out.display(), crate::vault::plural(n, "page"));
    // an invalid vault is rendered too (ADR-0052); its problems are said, not hidden
    let (problems, _) = crate::validate::validate(vault)?;
    for p in &problems {
        eprintln!("{p}");
    }
    if !problems.is_empty() {
        crate::out::warn(format!(
            "{}; the site is rendered with them",
            problems.len()
        ));
    }
    Ok(0)
}
