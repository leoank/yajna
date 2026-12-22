//! The static site (architecture 6.5), rendered from the index only: a page per entity,
//! a project page with the experiment tree, the log, and reading notes.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use pulldown_cmark::{html, CowStr, Event, Options, Parser, Tag};
use serde_json::Value;

use crate::index::{Entity, Index, LogEntry, LogKey};
use crate::query;
use crate::scope::Membership;
use crate::vault::{Res, Vault, LINK_RE, NS_ID_RE};
use yajna_serve::pages::Elsewhere;
use yajna_serve::pages::Window;

/// The app's look (ADR-0041): its colour tokens, light and dark from the system, its type,
/// cards, chips and tables, so a published notebook reads like the one served.
pub(crate) const CSS: &str = r#"
:root{--bg:#f7f7f8;--surface:#fff;--surface-2:#f1f1f3;--hover:#ececef;--line:#e4e4e8;--line-strong:#d3d3da;--text:#1d1d22;--text-2:#55555f;--text-3:#8a8a95;--accent:#5b5bd6;--accent-text:#fff;--ok:#1f8a4c;--ok-tint:rgba(31,138,76,.1);--run:#2b6fd6;--run-tint:rgba(43,111,214,.1);--warn:#b26a00;--warn-tint:rgba(178,106,0,.11);--bad:#c9322b;--bad-tint:rgba(201,50,43,.1);--shadow:0 1px 2px rgba(20,20,30,.04),0 4px 16px rgba(20,20,30,.05);--radius:10px;--radius-s:6px;--font:'Inter var',Inter,ui-sans-serif,system-ui,-apple-system,'Segoe UI',Roboto,sans-serif;--mono:ui-monospace,'SF Mono',SFMono-Regular,Menlo,'JetBrains Mono',monospace;color-scheme:light}
@media (prefers-color-scheme:dark){:root{--bg:#111114;--surface:#18181c;--surface-2:#1f1f24;--hover:#26262c;--line:#2a2a31;--line-strong:#393941;--text:#e8e8ec;--text-2:#a8a8b3;--text-3:#75757f;--accent:#8b8cf6;--accent-text:#111114;--ok:#4fc483;--ok-tint:rgba(79,196,131,.13);--run:#6aa3f5;--run-tint:rgba(106,163,245,.13);--warn:#e2a33c;--warn-tint:rgba(226,163,60,.13);--bad:#f0716a;--bad-tint:rgba(240,113,106,.13);--shadow:0 1px 2px rgba(0,0,0,.3),0 4px 16px rgba(0,0,0,.25);color-scheme:dark}}
*{box-sizing:border-box}
html,body{margin:0;background:var(--bg);color:var(--text)}
body{font:14px/1.55 var(--font);-webkit-font-smoothing:antialiased;text-rendering:optimizeLegibility}
a{color:var(--accent);text-decoration:none}a:hover{text-decoration:underline;text-underline-offset:2px}
code,pre{font-family:var(--mono);font-size:.92em}
::selection{background:var(--hover)}
header.top{position:sticky;top:0;z-index:1;display:flex;align-items:center;gap:16px;min-height:52px;padding:0 20px;background:var(--surface);border-bottom:1px solid var(--line)}
.brand{display:flex;align-items:center;gap:10px;color:var(--text);font-weight:650;letter-spacing:-.01em;min-width:0}
.brand:hover{text-decoration:none}
.mark{width:26px;height:26px;border-radius:7px;background:var(--accent);color:var(--accent-text);display:grid;place-items:center;font-weight:700;font-size:13px;flex:none}
nav{display:flex;gap:2px;margin-left:auto;overflow-x:auto}
nav a{color:var(--text-2);padding:6px 10px;border-radius:var(--radius-s);white-space:nowrap}
nav a:hover{background:var(--hover);color:var(--text);text-decoration:none}
main{max-width:1040px;margin:0 auto;padding:28px 32px 64px}
h1{margin:8px 0 20px;font-size:26px;line-height:1.25;letter-spacing:-.02em;font-weight:680}
h2{margin:30px 0 10px;font-size:12px;font-weight:600;letter-spacing:.06em;text-transform:uppercase;color:var(--text-3)}
.head{display:flex;flex-wrap:wrap;gap:8px;align-items:center}
.id{font-family:var(--mono);font-size:12px;color:var(--text-3);white-space:nowrap}
.chip{display:inline-flex;align-items:center;height:22px;padding:0 8px;border-radius:999px;font-size:12px;font-weight:550;background:var(--surface-2);color:var(--text-2);white-space:nowrap;vertical-align:middle}
.chip.ok{background:var(--ok-tint);color:var(--ok)}.chip.run{background:var(--run-tint);color:var(--run)}.chip.warn{background:var(--warn-tint);color:var(--warn)}.chip.bad{background:var(--bad-tint);color:var(--bad)}
.card{background:var(--surface);border:1px solid var(--line);border-radius:var(--radius);box-shadow:var(--shadow);margin:0 0 16px;overflow-x:auto}
.card.pad{padding:16px 18px}
table{border-collapse:collapse;font-size:13.5px}
.card>table{width:100%}
th{text-align:left;font-weight:550;color:var(--text-3);font-size:12px;padding:8px 14px;border-bottom:1px solid var(--line);white-space:nowrap}
td{padding:8px 14px;border-bottom:1px solid var(--line);vertical-align:top}
tr:last-child td{border-bottom:0}
td:first-child a{white-space:nowrap}
.meta td:first-child{color:var(--text-3);white-space:nowrap;width:1%}
.tl td:first-child{white-space:nowrap;color:var(--text-3);font-family:var(--mono);font-size:12px;width:1%}
.tl td:nth-child(2){white-space:nowrap;color:var(--text-3);width:1%}
.list{list-style:none;margin:0 0 16px;padding:0}
.list li{display:flex;flex-wrap:wrap;align-items:center;gap:10px;padding:10px 14px;border-bottom:1px solid var(--line)}
.list li:last-child{border-bottom:0}
.prose{font-size:15px;line-height:1.68;overflow-wrap:anywhere}
.prose h1,.prose h2,.prose h3{color:var(--text);text-transform:none;letter-spacing:-.01em;line-height:1.3;margin:1.6em 0 .5em;font-weight:650}
.prose h1{font-size:21px}.prose h2{font-size:18px}.prose h3{font-size:15.5px}
.prose>:first-child{margin-top:0}
.prose p{margin:.6em 0}
.prose ul,.prose ol{padding-left:1.4em}
.prose li{margin:.2em 0}
.prose li:has(>input[type=checkbox]){list-style:none;margin-left:-1.3em}
.prose input[type=checkbox]{accent-color:var(--accent);margin-right:6px}
.prose code{background:var(--surface-2);padding:1px 5px;border-radius:4px}
.prose pre{background:var(--surface-2);padding:12px 14px;border-radius:var(--radius-s);overflow:auto}
.prose pre code{background:none;padding:0}
.prose table{display:block;overflow:auto}
.prose th,.prose td{padding:6px 10px}
.prose blockquote{margin:.8em 0;padding:2px 14px;border-left:3px solid var(--line-strong);color:var(--text-2)}
.prose img,.prose video{max-width:100%;height:auto;border-radius:var(--radius-s)}
.tree{overflow-x:auto;padding:8px}.tree svg{display:block}
svg text{font:11px var(--font);fill:var(--text-2);paint-order:stroke;stroke:var(--surface);stroke-width:3px;stroke-linejoin:round}
svg .edge{stroke:var(--line-strong);stroke-width:2}
svg .influence{stroke:var(--accent);stroke-width:1.5;stroke-dasharray:4 3}
svg circle{fill:var(--surface);stroke:var(--text-2);stroke-width:1.5}
svg circle.positive{fill:var(--ok)}svg circle.negative{fill:var(--bad)}svg circle.inconclusive{fill:var(--warn)}svg circle.infra{fill:var(--text-3)}
svg circle.draft{fill-opacity:.35;stroke-dasharray:3 2}
@media (max-width:640px){header.top{padding:0 12px;gap:8px}main{padding:18px 16px 48px}h1{font-size:22px}.brand span:last-child{display:none}}
"#;

pub(crate) fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// `ID.html`, `@key` -> `ref-key.html`.
fn href(id: &str) -> String {
    match id.strip_prefix('@') {
        Some(key) => format!("ref-{key}.html"),
        None => format!("{id}.html"),
    }
}

/// `[[ID]]`, `[[ID@3|label]]`, `[[ns/ID]]` and `@citekey` in markdown become links.
fn linkify(ix: &Index, md: &str) -> String {
    crate::vault::map_outside_code(md, |prose| linkify_prose(ix, prose))
}

fn linkify_prose(ix: &Index, md: &str) -> String {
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
            format!("[{text}]({})", href(id))
        } else {
            format!("`{text}`")
        }
    });
    let cite = regex::Regex::new(r"(^|[^\w/.`])-?@([A-Za-z][A-Za-z0-9:_-]*[A-Za-z0-9])").unwrap();
    cite.replace_all(&out, |c: &regex::Captures| {
        let key = &c[2];
        if ix.entity(&format!("@{key}")).is_some() {
            format!("{}[@{key}](ref-{key}.html)", &c[1])
        } else {
            c[0].to_string()
        }
    })
    .into_owned()
}

fn markdown(ix: &Index, md: &str) -> String {
    markdown_with(ix, md, &|_| None)
}

/// Markdown with each image's source given by `img` when it has one for it.
fn markdown_with(ix: &Index, md: &str, img: &dyn Fn(&str) -> Option<String>) -> String {
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_TASKLISTS);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    let text = linkify(ix, md);
    let parser = Parser::new_ext(&text, opts).map(|ev| match ev {
        Event::Start(Tag::Image {
            link_type,
            dest_url,
            title,
            id,
        }) => {
            let dest_url = img(&dest_url).map(CowStr::from).unwrap_or(dest_url);
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                title,
                id,
            })
        }
        ev => ev,
    });
    let mut out = String::new();
    html::push_html(&mut out, parser);
    videos(&out)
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

/// Markdown for the files viewer (ADR-0029): the site's links and citations when the index
/// is at hand, and raw HTML shown as text, because a file a run wrote must not run as
/// part of the viewer. Links to pages stay relative (`ID.html`); the viewer points them
/// at the site.
pub(crate) fn markdown_for_viewer(ix: Option<&Index>, md: &str) -> String {
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_TASKLISTS);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    let text = match ix {
        Some(ix) => linkify(ix, md),
        None => md.to_string(),
    };
    let parser = Parser::new_ext(&text, opts).map(|ev| match ev {
        Event::Html(h) | Event::InlineHtml(h) => Event::Text(h),
        ev => ev,
    });
    let mut out = String::new();
    html::push_html(&mut out, parser);
    videos(&out)
}

fn page(site: &Site, title: &str, nav: &str, body: &str) -> String {
    let mark: String = site
        .name
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default();
    format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{} · {}</title><style>{CSS}</style></head>\n<body><header class=\"top\"><a class=\"brand\" href=\"index.html\"><span class=\"mark\">{}</span><span>{}</span></a><nav><a href=\"index.html\">home</a><a href=\"log.html\">log</a><a href=\"tasks.html\">tasks</a>{nav}</nav></header>\n<main>{body}</main>\n</body></html>\n",
        esc(title),
        esc(&site.name),
        esc(&mark),
        esc(&site.name)
    )
}

/// What every page of one render shares: the notebook's name, where its links into files
/// go, and where its images come from.
pub(crate) struct Site<'a> {
    name: String,
    files: &'a FileLinks,
    repo: &'a Path,
    out: &'a Path,
}

impl Site<'_> {
    /// The source of an image a page at `dir` (relative to the repo) gives as `src`: when
    /// served, the files API for a path under a root; when exported, a copy under
    /// `media/`, so the site carries its pictures and videos. None leaves `src` as written: a URL,
    /// an absolute path, or a file that is not there.
    fn image(&self, dir: &Path, src: &str) -> Option<String> {
        let rel = repo_relative(dir, src)?;
        let ext = rel.rsplit_once('.')?.1.to_ascii_lowercase();
        if !["png", "jpg", "jpeg", "gif", "svg", "webp", "avif"].contains(&ext.as_str())
            && !VIDEO.contains(&ext.as_str())
        {
            return None;
        }
        let from = self.repo.join(&rel);
        let meta = fs::metadata(&from).ok().filter(|m| m.is_file())?;
        if !self.files.roots.is_empty() {
            let at = self.files.href(&rel)?;
            return Some(format!(
                "api/files/raw?path={}",
                url_escape(at.trim_start_matches("files/#"), false)
            ));
        }
        let to = self.out.join("media").join(&rel);
        let stale = match fs::metadata(&to) {
            Ok(t) => t.len() != meta.len() || t.modified().ok() < meta.modified().ok(),
            Err(_) => true,
        };
        if stale {
            fs::create_dir_all(to.parent()?).ok()?;
            fs::copy(&from, &to).ok()?;
        }
        Some(format!("media/{}", url_escape(&rel, true)))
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

/// Percent-escapes for a URL: everything but letters, digits, `-._~`, and `/` when
/// `slash`.
fn url_escape(s: &str, slash: bool) -> String {
    s.bytes()
        .map(|c| match c {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (c as char).to_string()
            }
            b'/' if slash => "/".to_string(),
            _ => format!("%{c:02X}"),
        })
        .collect()
}

/// How a status reads, as the app colours it: done, running, waiting, failed.
fn tone(s: &str) -> &'static str {
    match s.to_ascii_lowercase().as_str() {
        "done" | "complete" | "completed" | "supported" | "approved" | "merged" | "success"
        | "positive" => "ok",
        "active" | "running" | "in_progress" | "open" => "run",
        "planned" | "pending" | "changes_requested" | "inconclusive" | "paused" => "warn",
        "failed" | "aborted" | "refuted" | "abandoned" | "closed" | "negative" | "stale" => "bad",
        _ => "",
    }
}

/// A page's outcome as lists show it: a stale session's `pending` reads `stale` (ADR-0057).
fn shown_outcome(e: &Entity) -> Option<String> {
    crate::session::shown_outcome(
        &e.etype,
        &e.meta,
        e.outcome.as_deref(),
        crate::vault::clock(),
    )
}

fn status_span(e: &Entity) -> String {
    let mut s = e.status.clone().unwrap_or_default();
    let outcome = shown_outcome(e).unwrap_or_default();
    // the outcome, when there is one, says more than the status
    let class = tone(if outcome.is_empty() { &s } else { &outcome });
    if !outcome.is_empty() {
        s = format!("{s} / {outcome}");
    }
    if s.is_empty() {
        return String::new();
    }
    let draft = if e.draft_conclusion() {
        " <span class=\"chip warn\" title=\"an agent's conclusion, awaiting approval\">draft</span>"
    } else {
        ""
    };
    format!("<span class=\"chip {class}\">{}</span>{draft}", esc(&s))
}

fn link_to(ix: &Index, id: &str) -> String {
    match ix.entity(id) {
        Some(e) => format!(
            "<a href=\"{}\" title=\"{}\">{}</a>",
            href(id),
            esc(&e.title),
            esc(id)
        ),
        None => format!("<code>{}</code>", esc(id)),
    }
}

/// Frontmatter as a table; IDs inside values become links.
/// Where the files viewer shows a path, when the site is served by `yajna serve`
/// (ADR-0028): the roots by name and directory. Empty for a static export.
#[derive(Default)]
pub(crate) struct FileLinks {
    pub repo: PathBuf,
    pub roots: Vec<(String, PathBuf)>,
}

impl FileLinks {
    /// `files/#<root>/<rest>` for a path in a page's frontmatter (relative to the repo, or
    /// absolute) that lies under a root.
    pub(crate) fn href(&self, value: &str) -> Option<String> {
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
                format!("files/#{name}")
            } else {
                format!("files/#{name}/{rest}")
            })
        })
    }
}

fn meta_table(ix: &Index, e: &Entity, files: &FileLinks) -> String {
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
            if let (true, Value::String(s)) = (["script", "code", "path"].contains(&k.as_str()), v)
            {
                if let Some(link) = files.href(s) {
                    rows.push_str(&format!(
                        "<tr><td>{}</td><td><a href=\"{}\">{}</a></td></tr>\n",
                        esc(k),
                        esc(&link),
                        esc(s)
                    ));
                    continue;
                }
            }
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
            markdown(ix, &m.text)
                .trim()
                .trim_start_matches("<p>")
                .trim_end_matches("</p>")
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
fn tree_svg(ix: &Index, project: &str) -> String {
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
            // the outcome as the class its colour comes from; a conclusion no human has
            // approved yet is drawn as a draft (ADR-0042)
            let fill = e
                .outcome
                .as_deref()
                .filter(|o| ["positive", "negative", "inconclusive", "infra"].contains(o))
                .unwrap_or_default();
            let (class, state) = if e.draft_conclusion() {
                (
                    format!("{fill} draft").trim().to_string(),
                    format!(
                        "concluded, {}; draft conclusion, awaiting approval",
                        e.outcome.as_deref().unwrap_or("no outcome")
                    ),
                )
            } else {
                (fill.to_string(), e.status.clone().unwrap_or_default())
            };
            nodes.push_str(&format!(
                "<a href=\"{}\"><circle class=\"{class}\" cx=\"{x}\" cy=\"{y}\" r=\"{r}\"><title>{}: {} ({})</title></circle><text x=\"{x}\" y=\"{}\" text-anchor=\"middle\">{}</text></a>\n",
                href(&e.id),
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
            esc(&ix.note(project, &e.id).unwrap_or_default())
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
            esc(&ix.note(experiment, &run.id).unwrap_or_default())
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
        meta_table(ix, e, site.files)
    );
    if e.etype == "project" {
        let svg = tree_svg(ix, &e.id);
        if !svg.is_empty() {
            body.push_str(&format!(
                "<h2>Experiment tree</h2>\n<div class=\"card tree\">{svg}</div>\n"
            ));
        }
        body.push_str(&experiments_table(ix, &e.id));
    }
    // the page's own text, its images from beside its file
    let dir = Path::new(&e.path).parent().unwrap_or(Path::new(""));
    let text = markdown_with(ix, &e.body, &|src| site.image(dir, src));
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
        Some(p) if p != &e.id => format!("<a href=\"{}\">{}</a>", href(p), esc(p)),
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
        ("review", "Reviews"),
        ("agent_session", "Agent sessions"),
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
            markdown(ix, &t.text)
                .trim()
                .trim_start_matches("<p>")
                .trim_end_matches("</p>")
        ));
    }
    body.push_str("</table></div>");
    page(site, "Tasks", "", &body)
}

pub fn site_dir(vault: &Vault) -> PathBuf {
    crate::index::checkout_path(vault).with_extension("site")
}

/// Write every page; returns the output directory and the page count.
/// Write every page; returns the page count. With roots in `files`, the site is being
/// served: the nav links the files viewer and paths in frontmatter link into it.
pub fn render(vault: &Vault, out: &Path, files: &FileLinks) -> Res<usize> {
    let ix = Index::open(vault, false)?;
    fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut n = 0;
    let site = Site {
        name: vault.namespace().unwrap_or("notebook").to_string(),
        files,
        repo: &vault.root,
        out,
    };
    let mut put = |name: String, text: String| -> Res<()> {
        fs::write(out.join(&name), served_nav(text, files)).map_err(|e| format!("{name}: {e}"))?;
        n += 1;
        Ok(())
    };
    put("index.html".into(), index_page(&ix, &site))?;
    put("log.html".into(), log_page(&ix, &site))?;
    put("tasks.html".into(), tasks_page(&ix, &site))?;
    for e in ix.entities("", &[]) {
        put(href(&e.id), entity_page(&ix, &e, &site))?;
    }
    Ok(n)
}

/// A served site's navigation also links the files viewer.
fn served_nav(text: String, files: &FileLinks) -> String {
    if files.roots.is_empty() {
        return text;
    }
    text.replacen(
        "<a href=\"tasks.html\">tasks</a>",
        "<a href=\"tasks.html\">tasks</a><a href=\"files/\">files</a>",
        1,
    )
}

/// One page of the site by its file name, rendered now: what `yajna serve` answers instead of
/// rendering every page first (ADR-0054). `None` when no page has that name.
pub fn render_page(
    vault: &Vault,
    ix: &Index,
    out: &Path,
    files: &FileLinks,
    name: &str,
) -> Option<String> {
    let site = Site {
        name: vault.namespace().unwrap_or("notebook").to_string(),
        files,
        repo: &vault.root,
        out,
    };
    let text = match name {
        "index.html" => index_page(ix, &site),
        "log.html" => log_page(ix, &site),
        "tasks.html" => tasks_page(ix, &site),
        _ => {
            let stem = name.strip_suffix(".html")?;
            let id = match stem.strip_prefix("ref-") {
                Some(key) => format!("@{key}"),
                None => stem.to_string(),
            };
            let e = ix.entity(&id).filter(|e| href(&e.id) == name)?;
            entity_page(ix, &e, &site)
        }
    };
    Some(served_nav(text, files))
}

pub fn cmd_site(vault: &Vault, out: Option<&Path>) -> Res<i32> {
    let out = out
        .map(Path::to_path_buf)
        .unwrap_or_else(|| site_dir(vault));
    let n = render(vault, &out, &FileLinks::default())?;
    println!("{}: {n} page(s)", out.display());
    // an invalid vault is rendered too (ADR-0052); its problems are said, not hidden
    let (problems, _) = crate::validate::validate(vault)?;
    for p in &problems {
        eprintln!("{p}");
    }
    if !problems.is_empty() {
        eprintln!(
            "{} problem(s); the site is rendered with them",
            problems.len()
        );
    }
    Ok(0)
}

// --- the JSON API of pages for the web app (ADR-0041) ---------------------------------

/// What the web app is told about a page wherever it is listed.
fn summary(e: &Entity) -> Value {
    serde_json::json!({
        "id": e.id,
        "type": e.etype,
        "title": e.title,
        "status": e.status,
        "outcome": shown_outcome(e),
        "draft": e.draft_conclusion(),
        "kind": e.kind,
        "project": e.project,
        "experiment": e.experiment,
        "created": e.created,
        "author": e.author,
        "tags": e.tags,
    })
}

/// A line of markdown rendered for the app, the outer paragraph dropped.
fn inline(ix: &Index, text: &str) -> String {
    markdown_for_viewer(Some(ix), text)
        .trim()
        .trim_start_matches("<p>")
        .trim_end_matches("</p>")
        .to_string()
}

fn log_json(ix: &Index, entries: &[LogEntry]) -> Value {
    entries
        .iter()
        .map(|m| serde_json::json!({ "date": m.date, "time": m.time, "author": m.author, "html": inline(ix, &m.text), "path": m.path, "line": m.line }))
        .collect()
}

/// How far a search's `total` is counted (ADR-0053): beyond it the answer says "at least".
const SEARCH_CAP: usize = 1000;

/// `q` as an FTS5 query: every word, each as the start of a word; None when it has none.
fn fts_query(q: &str) -> Option<String> {
    let words: Vec<String> = q
        .split_whitespace()
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .map(|w| format!("\"{}\"*", w.replace('"', "\"\"")))
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// Search (ADR-0041, ADR-0053): the pages with every word of `q` in their ID, title, tags or
/// text, from the index's FTS5 table; newest first, or the best first with `rank`; a page
/// whose ID is the whole query first. With `log`, the log lines with every word, newest
/// first. In a project's scope (ADR-0043), its pages and the lab-wide ones, and its lines;
/// `outside` says how many matches were left out, counted up to the cap.
fn search(ix: &Index, q: &str, log: bool, rank: bool, w: &Window, scope: Option<&str>) -> Value {
    let Some(query) = fts_query(q) else {
        return serde_json::json!({ "items": [], "next": null, "total": 0, "exact": true });
    };
    let exact_of = |n: usize| n < SEARCH_CAP;
    if log {
        let after: Option<LogKey> = key_of(w.cursor.as_deref()).and_then(|k| {
            Some((
                k[0].as_str()?.to_string(),
                k[1].as_str()?.to_string(),
                k[2].as_str()?.to_string(),
                k[3].as_i64()?,
            ))
        });
        let (lines, next) = windowed(
            w.limit,
            after,
            |a, n| ix.search_log(&query, a, n, 0).0,
            LogEntry::key,
            |l| scope.is_none_or(|p| crate::scope::line_projects(ix, &l.text).contains(p)),
        );
        let (_, total) = ix.search_log(&query, None, 0, SEARCH_CAP);
        let mut v = window_json(
            log_json(ix, &lines).as_array().cloned().unwrap_or_default(),
            next.map(|(d, t, p, l)| cursor_of(&serde_json::json!([d, t, p, l]))),
            Some(total),
        );
        v["exact"] = exact_of(total).into();
        return v;
    }
    let words = q
        .split_whitespace()
        .map(regex::escape)
        .collect::<Vec<_>>()
        .join("|");
    let any = regex::RegexBuilder::new(&words)
        .case_insensitive(true)
        .build()
        .expect("escaped words");
    let keep = |e: &Entity| {
        scope.is_none_or(|p| {
            crate::scope::owner_of(ix, e).as_deref() == Some(p) || crate::scope::lab_wide(e)
        })
    };
    let cursor = key_of(w.cursor.as_deref());
    // the page the query names, first and once
    let named = ix.entity(q.trim()).filter(|e| cursor.is_none() && keep(e));
    let (found, next): (Vec<Entity>, Option<String>) = if rank {
        let from = cursor.as_ref().and_then(|k| k[0].as_u64()).unwrap_or(0) as usize;
        let (rows, more) = windowed(
            w.limit,
            Some(from),
            |a, n| {
                let at = a.copied().unwrap_or(0);
                ix.search_pages(&query, Some(at), None, n)
                    .into_iter()
                    .enumerate()
                    .map(|(i, e)| (at + i + 1, e))
                    .collect()
            },
            |(i, _)| *i,
            |(_, e)| keep(e),
        );
        (
            rows.into_iter().map(|(_, e)| e).collect(),
            more.map(|i| cursor_of(&serde_json::json!([i]))),
        )
    } else {
        let after =
            cursor.and_then(|k| Some((k[0].as_str()?.to_string(), k[1].as_str()?.to_string())));
        let (rows, more) = windowed(
            w.limit,
            after,
            |a, n| ix.search_pages(&query, None, a.map(|(c, i)| (c.as_str(), i.as_str())), n),
            |e| (e.created.clone().unwrap_or_default(), e.id.clone()),
            keep,
        );
        (
            rows,
            more.map(|(c, i)| cursor_of(&serde_json::json!([c, i]))),
        )
    };
    let mut pages: Vec<&Entity> = named.iter().collect();
    pages.extend(
        found
            .iter()
            .filter(|e| named.as_ref().is_none_or(|n| n.id != e.id)),
    );
    let items: Vec<Value> = pages
        .iter()
        .map(|e| {
            let mut v = summary(e);
            let parent = e.experiment.as_ref().or(e.project.as_ref());
            if let Some(note) = parent.and_then(|p| ix.note(p, &e.id)) {
                v["note"] = note.into();
            }
            v["snippet"] = passage(&e.body, &any).into();
            v
        })
        .collect();
    let total = ix.search_count(&query, SEARCH_CAP);
    let mut v = window_json(items, next, Some(total));
    v["exact"] = exact_of(total).into();
    if let Some(p) = scope {
        // of the matches counted, those in the scope
        let inside = ix
            .search_pages(&query, None, None, SEARCH_CAP)
            .iter()
            .filter(|e| {
                crate::scope::owner_of(ix, e).as_deref() == Some(p) || crate::scope::lab_wide(e)
            })
            .count();
        v["total"] = inside.into();
        v["outside"] = (total - inside.min(total)).into();
    }
    v
}

/// The passage of `text` around the first match of `re`, on one line, about 200
/// characters, cut at spaces, as plain text: `[[ID|label]]` as its label, headings,
/// emphasis and code marks dropped; None when nothing in it matches.
fn passage(text: &str, re: &regex::Regex) -> Option<String> {
    static MARKS: std::sync::LazyLock<[regex::Regex; 2]> = std::sync::LazyLock::new(|| {
        [
            regex::Regex::new(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]").unwrap(),
            regex::Regex::new(r"(?m)^#{1,6}\s+|\*\*|__|`").unwrap(),
        ]
    });
    let plain = MARKS[0].replace_all(text, "$1");
    let plain = MARKS[1].replace_all(&plain, "");
    let flat = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let m = re.find(&flat)?;
    let mut from = m.start().saturating_sub(60);
    while !flat.is_char_boundary(from) {
        from -= 1;
    }
    if from > 0 {
        from = flat[from..m.start()]
            .find(' ')
            .map(|i| from + i + 1)
            .unwrap_or(m.start());
    }
    let mut to = (m.end() + 160).min(flat.len());
    while !flat.is_char_boundary(to) {
        to -= 1;
    }
    if to < flat.len() {
        to = flat[m.end()..to]
            .rfind(' ')
            .map(|i| m.end() + i)
            .unwrap_or(to);
    }
    Some(format!(
        "{}{}{}",
        if from > 0 { "…" } else { "" },
        &flat[from..to],
        if to < flat.len() { "…" } else { "" }
    ))
}

/// Ticked and all checkboxes of a page's body: a phase's progress.
fn checkboxes(body: &str) -> (usize, usize) {
    let mut done = 0;
    let mut all = 0;
    for l in body.lines() {
        let t = l.trim_start();
        if t.starts_with("- [x]") || t.starts_with("- [X]") {
            done += 1;
            all += 1;
        } else if t.starts_with("- [ ]") {
            all += 1;
        }
    }
    (done, all)
}

/// The notebook's pages as `yajna serve` gives them to the web app, all of them or, in a
/// project's scope, the project's (ADR-0043).
pub(crate) struct ServedPages {
    root: PathBuf,
    links: std::sync::Arc<FileLinks>,
    project: Option<String>,
}

impl ServedPages {
    pub(crate) fn new(
        root: PathBuf,
        links: std::sync::Arc<FileLinks>,
        project: Option<String>,
    ) -> Self {
        ServedPages {
            root,
            links,
            project,
        }
    }

    fn index(&self) -> Result<(Vault, Index), String> {
        let vault = Vault::open(self.root.clone())?;
        let ix = Index::open(&vault, false)?;
        Ok((vault, ix))
    }

    /// A project's home (ADR-0043): the project, what of it waits for a human, its pages by
    /// type (lab-wide ones apart), its latest lines, its open tasks and its folders.
    fn scoped_overview(&self, vault: &Vault, ix: &Index, p: &str) -> Result<Value, String> {
        let prj = ix
            .entity(p)
            .ok_or_else(|| format!("{p}: no such project in this worktree"))?;
        let m = Membership::of(ix);
        let all = ix.entities("", &[]);
        let collections: Vec<Value> = COLLECTIONS
            .iter()
            .filter(|(t, _)| *t != "project")
            .map(|(t, label)| {
                let of_type = all.iter().filter(|e| e.etype == *t);
                let shared = all
                    .iter()
                    .any(|e| e.etype == *t && crate::scope::lab_wide(e));
                let count = of_type
                    .filter(|e| m.belongs(&e.id, p) || crate::scope::lab_wide(e))
                    .count();
                serde_json::json!({ "type": t, "label": label, "count": count, "lab_wide": shared })
            })
            .filter(|c| c["count"].as_u64().unwrap_or(0) > 0)
            .collect();
        let (recent, _) = log_merged(
            ix,
            |ix, l| crate::scope::line_projects(ix, &l.text).contains(p),
            &[],
            None,
            12,
        );
        let tasks_open = ix
            .tasks(false)
            .iter()
            .filter(|t| t.id.as_deref().is_some_and(|id| m.belongs(id, p)))
            .count();
        Ok(serde_json::json!({
            "namespace": vault.namespace().ok(),
            "shape": vault.shape(),
            "scope": {
                "id": prj.id,
                "slug": project_slug(vault, p),
                "title": prj.title,
                "folders": project_folders(vault, &self.links, &prj),
            },
            "projects": [project_card(ix, &prj)],
            "needs": needs(ix, p),
            "collections": collections,
            "recent": recent,
            "tasks_open": tasks_open,
        }))
    }
}

/// A project's directory name less its ID: `g2a` for `PRJ-0004-g2a`, the prefix of its
/// branches (`yajna worktree`).
fn project_slug(vault: &Vault, id: &str) -> Option<String> {
    let dir = vault.project_dir(id).ok()?;
    let name = dir.file_name()?.to_string_lossy().to_string();
    Some(
        name.strip_prefix(&format!("{id}-"))
            .unwrap_or(&name)
            .to_string(),
    )
}

/// A project's folders in the files view: its code (`code`, when it is a path here), its
/// notes, and the roots that lie inside them; each `{label, path}`.
fn project_folders(vault: &Vault, links: &FileLinks, p: &Entity) -> Vec<Value> {
    let mut dirs: Vec<(&str, PathBuf)> = Vec::new();
    if let Some(code) = p.meta.get("code").and_then(Value::as_str) {
        if !code.contains(':') {
            dirs.push(("Code", vault.root.join(code)));
        }
    }
    if let Ok(d) = vault.project_dir(&p.id) {
        dirs.push(("Notes", d));
    }
    let mut out = Vec::new();
    for (label, d) in &dirs {
        if let Some(h) = d
            .is_dir()
            .then(|| links.href(&d.to_string_lossy()))
            .flatten()
        {
            out.push(
                serde_json::json!({ "label": label, "path": h.trim_start_matches("files/#") }),
            );
        }
    }
    for (name, root) in &links.roots {
        let root: PathBuf = root.components().collect();
        if dirs.iter().any(|(_, d)| {
            let d: PathBuf = d.components().collect();
            root != d && root.starts_with(&d)
        }) {
            out.push(serde_json::json!({ "label": name, "path": name }));
        }
    }
    out
}

/// A project's card on the overview: its counts, its phases, and how many of its pages
/// wait for a human (drafts and `review: pending`).
fn project_card(ix: &Index, p: &Entity) -> Value {
    // from the counts kept per worktree (ADR-0053)
    let phases = ix.status_counts("phase", &p.id);
    let active = ix
        .entities_window(
            "WHERE type = 'phase' AND project = ?1 AND status = 'active'",
            &[&p.id],
            None,
            1,
        )
        .first()
        .map(summary);
    let mut v = summary(p);
    v["experiments"] = ix.kept_count("experiment", Some(&p.id)).into();
    v["runs"] = ix.kept_count("run", Some(&p.id)).into();
    v["phases"] = serde_json::json!({
        "done": phases.get("done").copied().unwrap_or(0),
        "total": phases.values().sum::<usize>(),
        "active": active,
    });
    v["needs"] = needs(ix, &p.id).len().into();
    v
}

/// The project's pages waiting for a human: draft conclusions (ADR-0042) and other pages
/// under `review: pending`, each with `why`.
fn needs(ix: &Index, project: &str) -> Vec<Value> {
    ix.pending()
        .iter()
        .filter(|e| crate::scope::owner_of(ix, e).as_deref() == Some(project))
        .filter_map(|e| {
            let why = if e.draft_conclusion() {
                "draft conclusion"
            } else if e.meta.get("review").and_then(Value::as_str) == Some("pending") {
                "review pending"
            } else {
                return None;
            };
            let mut v = summary(e);
            v["why"] = why.into();
            Some(v)
        })
        .collect()
}

/// A log line as the app gets it, from another worktree when `from` names it.
fn line_json(ix: &Index, m: &LogEntry, from: Option<&Elsewhere>) -> Value {
    let mut v = serde_json::json!({ "date": m.date, "time": m.time, "author": m.author, "html": inline(ix, &m.text), "path": m.path, "line": m.line });
    if let Some(e) = from {
        v["scope"] = e.slug.clone().into();
        v["worktree"] = e.worktree.clone().into();
    }
    v
}

/// A project worked on in a worktree of its own: its card, counted there, since pages made
/// on its branch are known only there.
fn cards_elsewhere(elsewhere: &[Elsewhere]) -> Vec<Option<Value>> {
    std::thread::scope(|s| {
        let handles: Vec<_> = elsewhere
            .iter()
            .map(|e| {
                s.spawn(move || -> Option<Value> {
                    let vault = Vault::open(e.root.clone()).ok()?;
                    let ix = Index::open(&vault, false).ok()?;
                    ix.entity(&e.project).map(|p| {
                        let mut v = project_card(&ix, &p);
                        v["worktree"] = e.worktree.clone().into();
                        v
                    })
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().ok().flatten())
            .collect()
    })
}

/// A list's window as the API answers it (ADR-0053).
fn window_json(items: Vec<Value>, next: Option<String>, total: Option<usize>) -> Value {
    let mut v = serde_json::json!({ "items": items, "next": next });
    if let Some(n) = total {
        v["total"] = n.into();
    }
    v
}

/// A cursor: the last item's sort key, opaque to the client.
fn cursor_of(key: &Value) -> String {
    key.to_string()
        .bytes()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn key_of(cursor: Option<&str>) -> Option<Value> {
    let c = cursor?;
    let bytes: Option<Vec<u8>> = (0..c.len())
        .step_by(2)
        .map(|i| c.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()))
        .collect();
    serde_json::from_slice(&bytes?).ok()
}

/// Up to `limit` of the rows `fetch` gives after a key that `keep` accepts, and the key of
/// the last one when more follow. `fetch` is asked in batches, so a filter that keeps few
/// rows reads on until the window is full or the rows end.
fn windowed<T, K>(
    limit: usize,
    mut after: Option<K>,
    fetch: impl Fn(Option<&K>, usize) -> Vec<T>,
    key: impl Fn(&T) -> K,
    keep: impl Fn(&T) -> bool,
) -> (Vec<T>, Option<K>) {
    let batch = (limit + 1).max(64);
    let mut out: Vec<T> = Vec::new();
    loop {
        let rows = fetch(after.as_ref(), batch);
        let n = rows.len();
        for r in rows {
            after = Some(key(&r));
            if !keep(&r) {
                continue;
            }
            if out.len() == limit {
                let last = out.last().map(&key);
                return (out, last);
            }
            out.push(r);
        }
        if n < batch {
            return (out, None);
        }
    }
}

/// The log newest first: the served checkout's lines that `keep` accepts, with those of
/// each project worked on elsewhere that name its pages and that it has not got; `limit`
/// of them after `after`, and the key of the last when more follow.
fn log_merged(
    ix: &Index,
    keep: impl Fn(&Index, &LogEntry) -> bool,
    elsewhere: &[Elsewhere],
    after: Option<LogKey>,
    limit: usize,
) -> (Vec<Value>, Option<LogKey>) {
    let (own, mut more) = windowed(
        limit,
        after.clone(),
        |a, n| ix.log_window(a, n),
        LogEntry::key,
        |l| keep(ix, l),
    );
    let mut lines: Vec<(LogEntry, Value)> = own
        .into_iter()
        .map(|l| {
            let v = line_json(ix, &l, None);
            (l, v)
        })
        .collect();
    let their: Vec<(Vec<(LogEntry, Value)>, bool)> = std::thread::scope(|s| {
        let handles: Vec<_> = elsewhere
            .iter()
            .map(|e| {
                let after = after.clone();
                s.spawn(move || -> Option<(Vec<(LogEntry, Value)>, bool)> {
                    let vault = Vault::open(e.root.clone()).ok()?;
                    let theirs = Index::open(&vault, false).ok()?;
                    let (rows, more) = windowed(
                        limit,
                        after,
                        |a, n| theirs.log_window(a, n),
                        LogEntry::key,
                        |l| crate::scope::line_projects(&theirs, &l.text).contains(&e.project),
                    );
                    Some((
                        rows.into_iter()
                            .map(|l| {
                                let v = line_json(&theirs, &l, Some(e));
                                (l, v)
                            })
                            .collect(),
                        more.is_some(),
                    ))
                })
            })
            .collect();
        handles
            .into_iter()
            .filter_map(|h| h.join().ok().flatten())
            .collect()
    });
    let same = |l: &LogEntry| {
        (
            l.date.clone(),
            l.time.clone(),
            l.author.clone(),
            l.text.clone(),
        )
    };
    let seen: std::collections::HashSet<_> = lines.iter().map(|(l, _)| same(l)).collect();
    let mut any_more = more.is_some();
    for (rows, m) in their {
        any_more |= m;
        lines.extend(rows.into_iter().filter(|(l, _)| !seen.contains(&same(l))));
    }
    lines.sort_by(|(a, _), (b, _)| {
        (&b.date, &b.time)
            .cmp(&(&a.date, &a.time))
            .then_with(|| (&a.path, a.line).cmp(&(&b.path, b.line)))
    });
    if lines.len() > limit {
        lines.truncate(limit);
        any_more = true;
    }
    more = (any_more)
        .then(|| lines.last().map(|(l, _)| l.key()))
        .flatten();
    (lines.into_iter().map(|(_, v)| v).collect(), more)
}

/// How many of each list a page shows in it: its experiments, phases and runs (the newest),
/// the pages linking to it and the log lines naming it (the latest); the rest through the
/// lists (ADR-0053).
const IN_PAGE: usize = 50;

/// The page types the overview counts, in the order the app lists them.
const COLLECTIONS: [(&str, &str); 12] = [
    ("project", "Projects"),
    ("experiment", "Experiments"),
    ("run", "Runs"),
    ("protocol", "Protocols"),
    ("material", "Materials"),
    ("equipment", "Equipment"),
    ("build", "Builds"),
    ("analysis", "Analyses"),
    ("artifact", "Artifacts"),
    ("doc", "Docs"),
    ("review", "Reviews"),
    ("agent_session", "Agent sessions"),
];

impl yajna_serve::pages::Pages for ServedPages {
    fn overview(&self, elsewhere: &[Elsewhere]) -> Result<Value, String> {
        let (vault, ix) = self.index()?;
        if let Some(p) = &self.project {
            return self.scoped_overview(&vault, &ix, p);
        }
        let theirs = cards_elsewhere(elsewhere);
        let projects: Vec<Value> = ix
            .entities("WHERE type = 'project'", &[])
            .iter()
            .map(|p| {
                // a project worked on in a worktree of its own is counted there
                let there = elsewhere
                    .iter()
                    .zip(&theirs)
                    .find(|(e, _)| e.project == p.id);
                there
                    .and_then(|(_, t)| t.clone())
                    .unwrap_or_else(|| project_card(&ix, p))
            })
            .collect();
        let counts = ix.type_counts();
        let collections: Vec<Value> = COLLECTIONS
            .iter()
            .map(|(t, label)| serde_json::json!({ "type": t, "label": label, "count": counts.get(*t).copied().unwrap_or(0) }))
            .filter(|c| c["count"].as_u64().unwrap_or(0) > 0)
            .collect();
        let (recent, _) = log_merged(&ix, |_, _| true, elsewhere, None, 12);
        Ok(serde_json::json!({
            "namespace": vault.namespace().ok(),
            "shape": vault.shape(),
            "projects": projects,
            "collections": collections,
            "recent": recent,
            "tasks_open": ix.task_counts().0,
        }))
    }

    fn list(
        &self,
        kind: Option<&str>,
        project: Option<&str>,
        experiment: Option<&str>,
        w: &Window,
    ) -> Result<Value, String> {
        let (_, ix) = self.index()?;
        let mut conds: Vec<String> = Vec::new();
        let mut args: Vec<String> = Vec::new();
        for (col, v) in [
            ("type", kind),
            ("project", project),
            ("experiment", experiment),
        ] {
            if let Some(v) = v {
                args.push(v.to_string());
                conds.push(format!("{col} = ?{}", args.len()));
            }
        }
        let clause = if conds.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", conds.join(" AND "))
        };
        let params: Vec<&dyn rusqlite::ToSql> =
            args.iter().map(|a| a as &dyn rusqlite::ToSql).collect();
        let after = key_of(w.cursor.as_deref())
            .and_then(|k| Some((k[0].as_str()?.to_string(), k[1].as_str()?.to_string())));
        let scope = self.project.as_deref();
        let (found, next) = windowed(
            w.limit,
            after,
            |a, n| {
                ix.entities_window(
                    &clause,
                    &params,
                    a.map(|(c, i)| (c.as_str(), i.as_str())),
                    n,
                )
            },
            |e| (e.created.clone().unwrap_or_default(), e.id.clone()),
            // in a project's scope, its pages and the lab-wide ones (ADR-0043)
            |e| {
                scope.is_none_or(|p| {
                    crate::scope::owner_of(&ix, e).as_deref() == Some(p)
                        || crate::scope::lab_wide(e)
                })
            },
        );
        let items = found
            .iter()
            .map(|e| {
                let mut v = summary(e);
                // the one line the parent gives it: a project for an experiment, an
                // experiment for a run
                let parent = e.experiment.as_ref().or(e.project.as_ref());
                if let Some(note) = parent.and_then(|p| ix.note(p, &e.id)) {
                    v["note"] = note.into();
                }
                v
            })
            .collect();
        let total = scope.is_none().then(|| match (kind, experiment) {
            (Some(k), None) => ix.kept_count(k, project),
            _ => ix.count_where(&clause, &params),
        });
        Ok(window_json(
            items,
            next.map(|(c, i)| cursor_of(&serde_json::json!([c, i]))),
            total,
        ))
    }

    fn page(&self, id: &str) -> Result<Option<Value>, String> {
        let (vault, ix) = self.index()?;
        let Some(e) = ix.entity(id) else {
            return Ok(None);
        };
        let mut v = summary(&e);
        v["path"] = e.path.clone().into();
        // what `validate` says is wrong with it, shown on the page (ADR-0052)
        v["problems"] = crate::validate::page_problems(&vault, &ix, id).into();
        v["html"] = markdown_for_viewer(Some(&ix), &e.body).into();
        // where the files view has the page's directory, which its relative images and
        // links are relative to
        if let Some(dir) = Path::new(&e.path)
            .parent()
            .and_then(|d| self.links.href(&d.to_string_lossy()))
        {
            v["dir"] = dir.trim_start_matches("files/#").into();
        }
        // the frontmatter beyond the summary, each value with the IDs in it that are pages
        // and, for a path, where the files view shows it
        let mut fields = Vec::new();
        if let Some(obj) = e.meta.as_object() {
            for (k, val) in obj {
                if ["id", "type", "title", "schema_version"].contains(&k.as_str()) {
                    continue;
                }
                let shown = match val {
                    Value::Null => continue,
                    Value::Array(a) if a.is_empty() => continue,
                    Value::String(s) => s.clone(),
                    Value::Array(a) => a
                        .iter()
                        .map(|x| {
                            x.as_str()
                                .map(str::to_string)
                                .unwrap_or_else(|| x.to_string())
                        })
                        .collect::<Vec<_>>()
                        .join(", "),
                    other => other.to_string(),
                };
                let ids: Vec<String> = NS_ID_RE
                    .captures_iter(&shown)
                    .filter(|c| c.get(1).is_none() && ix.entity(&c[2]).is_some())
                    .map(|c| c[2].to_string())
                    .collect();
                let file = match val {
                    Value::String(s)
                        if ["script", "code", "path", "source"].contains(&k.as_str()) =>
                    {
                        self.links
                            .href(s)
                            .map(|h| h.trim_start_matches("files/#").to_string())
                    }
                    _ => None,
                };
                fields.push(
                    serde_json::json!({ "key": k, "value": shown, "ids": ids, "file": file }),
                );
            }
        }
        v["fields"] = fields.into();
        let note = |parent: &str, e: &Entity| {
            let mut s = summary(e);
            if let Some(n) = ix.note(parent, &e.id) {
                s["note"] = n.into();
            }
            s
        };
        match e.etype.as_str() {
            "project" => {
                let phases: Vec<Value> = ix
                    .entities_window(
                        "WHERE type = 'phase' AND project = ?1",
                        &[&e.id],
                        None,
                        IN_PAGE,
                    )
                    .iter()
                    .rev()
                    .map(|ph| {
                        let (done, all) = checkboxes(&ph.body);
                        let mut s = summary(ph);
                        s["items"] = serde_json::json!({ "done": done, "total": all });
                        s
                    })
                    .collect();
                // the newest, in the order they were made; the rest through the list (ADR-0053)
                let exps: Vec<Value> = ix
                    .entities_window(
                        "WHERE type = 'experiment' AND project = ?1",
                        &[&e.id],
                        None,
                        IN_PAGE,
                    )
                    .iter()
                    .rev()
                    .map(|x| note(&e.id, x))
                    .collect();
                v["phases"] = phases.into();
                v["phases_total"] = ix
                    .count_where("WHERE type = 'phase' AND project = ?1", &[&e.id])
                    .into();
                v["experiments"] = exps.into();
                v["experiments_total"] = ix
                    .count_where("WHERE type = 'experiment' AND project = ?1", &[&e.id])
                    .into();
                let svg = tree_svg(&ix, &e.id);
                if !svg.is_empty() {
                    v["tree"] = svg.into();
                }
            }
            "phase" => {
                let (done, all) = checkboxes(&e.body);
                v["items"] = serde_json::json!({ "done": done, "total": all });
            }
            "experiment" => {
                let results = ix.results(&e.id);
                let mut columns: Vec<String> = Vec::new();
                for r in &results {
                    for (k, _, _) in &r.metrics {
                        if !columns.contains(k) {
                            columns.push(k.clone());
                        }
                    }
                }
                let runs: Vec<Value> = ix
                    .entities_window(
                        "WHERE type = 'run' AND experiment = ?1",
                        &[&e.id],
                        None,
                        IN_PAGE,
                    )
                    .iter()
                    .rev()
                    .map(|r| {
                        let mut s = note(&e.id, r);
                        s["finished"] = r.meta.get("finished").cloned().unwrap_or(Value::Null);
                        let metrics: serde_json::Map<String, Value> = results
                            .iter()
                            .find(|x| x.run == r.id)
                            .map(|x| {
                                x.metrics
                                    .iter()
                                    .map(|(k, v, _)| (k.clone(), Value::String(v.clone())))
                                    .collect()
                            })
                            .unwrap_or_default();
                        s["metrics"] = metrics.into();
                        s
                    })
                    .collect();
                v["runs"] = serde_json::json!({ "columns": columns, "rows": runs });
                v["runs_total"] = ix
                    .count_where("WHERE type = 'run' AND experiment = ?1", &[&e.id])
                    .into();
            }
            _ => {}
        }
        let (back, back_total) = ix.backlinks_first(&e.id, IN_PAGE);
        let back: Vec<Value> = back
            .into_iter()
            .filter_map(|(src, ctx)| {
                ix.entity(&src).map(|s| {
                    let mut v = summary(&s);
                    v["context"] = ctx.into();
                    v
                })
            })
            .collect();
        v["backlinks"] = back.into();
        v["backlinks_total"] = back_total.into();
        let (mentions, mentions_total) = ix.mentions_latest(&e.id, IN_PAGE);
        v["log"] = log_json(&ix, &mentions);
        v["log_total"] = mentions_total.into();
        Ok(Some(v))
    }

    fn log(&self, w: &Window, elsewhere: &[Elsewhere]) -> Result<Value, String> {
        let (_, ix) = self.index()?;
        let after: Option<LogKey> = key_of(w.cursor.as_deref()).and_then(|k| {
            Some((
                k[0].as_str()?.to_string(),
                k[1].as_str()?.to_string(),
                k[2].as_str()?.to_string(),
                k[3].as_i64()?,
            ))
        });
        let (items, next) = match &self.project {
            Some(p) => log_merged(
                &ix,
                |ix, l| crate::scope::line_projects(ix, &l.text).contains(p),
                &[],
                after,
                w.limit,
            ),
            None => log_merged(&ix, |_, _| true, elsewhere, after, w.limit),
        };
        let total = (self.project.is_none() && elsewhere.is_empty()).then(|| ix.log_count());
        let next = next.map(|(d, t, p, l)| cursor_of(&serde_json::json!([d, t, p, l])));
        Ok(window_json(items, next, total))
    }

    fn search(&self, q: &str, log: bool, rank: bool, w: &Window) -> Result<Value, String> {
        let (_, ix) = self.index()?;
        Ok(search(&ix, q, log, rank, w, self.project.as_deref()))
    }

    fn projects(&self) -> Result<Value, String> {
        let (vault, ix) = self.index()?;
        if vault.is_project() {
            return Ok(Value::Array(Vec::new()));
        }
        Ok(ix
            .entities("WHERE type = 'project'", &[])
            .iter()
            .filter_map(|p| {
                Some(serde_json::json!({
                    "id": p.id,
                    "slug": project_slug(&vault, &p.id)?,
                    "title": p.title,
                    "status": p.status,
                    "folders": project_folders(&vault, &self.links, p),
                }))
            })
            .collect())
    }

    fn tasks(&self, done: bool, w: &Window) -> Result<Value, String> {
        let (_, ix) = self.index()?;
        let after = key_of(w.cursor.as_deref())
            .and_then(|k| Some((k[0].as_str()?.to_string(), k[1].as_i64()?)));
        let scope = self.project.as_deref();
        let (found, next) = windowed(
            w.limit,
            after,
            |a, n| ix.tasks_window(done, a.map(|(p, l)| (p.as_str(), *l)), n),
            |t| (t.path.clone(), t.line),
            |t| {
                scope.is_none_or(|p| {
                    t.id.as_deref()
                        .is_some_and(|id| crate::scope::belongs(&ix, id, p))
                })
            },
        );
        let items = found
            .iter()
            .map(|t| {
                let page = t.id.as_ref().and_then(|id| ix.entity(id)).map(|e| summary(&e));
                serde_json::json!({ "done": t.done, "page": page, "path": t.path, "line": t.line, "section": t.section, "html": inline(&ix, &t.text) })
            })
            .collect();
        let total = scope.is_none().then(|| {
            let (open, all) = ix.task_counts();
            if done {
                all
            } else {
                open
            }
        });
        Ok(window_json(
            items,
            next.map(|(p, l)| cursor_of(&serde_json::json!([p, l]))),
            total,
        ))
    }
}
