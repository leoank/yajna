//! A notebook on disk: its configuration, its pages under `notes/`, their IDs and frontmatter.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use jiff::tz::TimeZone;
use jiff::Zoned;
use regex::Regex;
use rust_embed::Embed;
use serde::Deserialize;
use serde_json::{Map, Value};

pub const CONFIG_NAME: &str = "yajna.toml";

pub type Res<T> = Result<T, String>;

/// An io error with the path it is about, which the system's own message leaves out.
pub trait At<T> {
    fn at(self, path: &(impl AsRef<Path> + ?Sized)) -> Res<T>;
}

impl<T> At<T> for std::io::Result<T> {
    fn at(self, path: &(impl AsRef<Path> + ?Sized)) -> Res<T> {
        self.map_err(|e| format!("{}: {e}", path.as_ref().display()))
    }
}

#[derive(Embed)]
#[folder = "../../templates"]
pub struct Templates;

#[derive(Embed)]
#[folder = "../../schema"]
pub struct Schemas;

#[derive(Embed)]
#[folder = "../../plugins/yajna/skills"]
pub struct Skills;

/// How a page type's IDs are made.
#[derive(Clone, Copy, PartialEq)]
pub enum Ids {
    /// `PRO-0012`, from `counters.yaml`: made on `main`
    Counter,
    /// `RUN-20261021-0k3m9x`: made on any branch
    Dated,
    /// dated since ADR-0022; an ID from before (`EXP-0012`) is still read
    DatedOnceCounter,
}

/// Where a page type lives.
#[derive(Clone, Copy, PartialEq)]
pub enum Home {
    /// shared by a lab's projects, and in no project repo
    Lab,
    /// under its project's directory
    Project,
    /// in a lab or a project repo, under no project's directory of necessity
    Any,
}

/// A page type. Its schema and its template have its name.
pub struct Entity {
    pub name: &'static str,
    pub prefix: &'static str,
    /// its directory, in the project's or the notebook's
    pub subdir: &'static str,
    pub ids: Ids,
    pub home: Home,
}

const fn entity_of(
    name: &'static str,
    prefix: &'static str,
    subdir: &'static str,
    ids: Ids,
    home: Home,
) -> Entity {
    Entity {
        name,
        prefix,
        subdir,
        ids,
        home,
    }
}

/// Every page type, and the one place these facts are written: the ID pattern, the lists of
/// types below and the checks derive from it, and tests hold the schemas and templates to it.
pub const ENTITIES: &[Entity] = &[
    entity_of("project", "PRJ", "projects", Ids::Counter, Home::Any),
    entity_of(
        "experiment",
        "EXP",
        "experiments",
        Ids::DatedOnceCounter,
        Home::Project,
    ),
    // a project's phase, listed on one line of its Progress (ADR-0034)
    entity_of("phase", "PHS", "phases", Ids::Dated, Home::Project),
    entity_of("run", "RUN", "runs", Ids::Dated, Home::Project),
    entity_of(
        "analysis",
        "ANA",
        "analyses",
        Ids::DatedOnceCounter,
        Home::Project,
    ),
    entity_of("artifact", "ART", "artifacts", Ids::Dated, Home::Project),
    entity_of("protocol", "PRO", "protocols", Ids::Counter, Home::Lab),
    entity_of("material", "MAT", "materials", Ids::Counter, Home::Lab),
    entity_of("equipment", "EQP", "equipment", Ids::Counter, Home::Lab),
    entity_of("build", "BLD", "builds", Ids::Counter, Home::Lab),
    entity_of("agent_session", "AGS", "agents", Ids::Dated, Home::Any),
    entity_of("doc", "DOC", "docs", Ids::Dated, Home::Any),
    // opened with `yajna review open`, not `yajna new` (ADR-0030)
    entity_of("review", "REV", "reviews", Ids::Dated, Home::Any),
    // started with `yajna learn start`, not `yajna new` (ADR-0062)
    entity_of("lesson", "LSN", "lessons", Ids::Dated, Home::Any),
];

/// What makes a page of a type that `yajna new` does not make.
pub fn made_by(name: &str) -> Option<&'static str> {
    match name {
        "review" => Some("a review is opened with yajna review open <branch | A..B | ID>"),
        "lesson" => Some("a lesson is started with yajna learn start \"<goal>\""),
        _ => None,
    }
}

/// Whether pages of the type `name` live as `home` says.
pub fn lives(name: &str, home: Home) -> bool {
    entity(name).is_some_and(|e| e.home == home)
}

/// Whether new IDs with this prefix are date IDs.
pub fn is_dated(prefix: &str) -> bool {
    ENTITIES
        .iter()
        .any(|e| e.prefix == prefix && e.ids != Ids::Counter)
}

/// The prefixes `keep` accepts, as a regex alternation: `PRJ|PRO`.
pub fn prefixes(keep: impl Fn(&Entity) -> bool) -> String {
    let kept: Vec<&str> = ENTITIES
        .iter()
        .filter(|e| keep(e))
        .map(|e| e.prefix)
        .collect();
    kept.join("|")
}

/// Frontmatter fields whose IDs are not links: paths (an ID there is a directory name), a
/// run's `env` and `outputs`, which hold paths, and `previous_id`, the counter ID a page had
/// before `yajna migrate-ids`.
pub const PATH_FIELDS: &[&str] = &[
    "code",
    "script",
    "env",
    "outputs",
    "path",
    "paths",
    "previous_id",
    "bibliography",
];

/// Whether frontmatter field `key` of a page of `page_type` holds a path, not links: the
/// `PATH_FIELDS`, a protocol's `source`, its code (`notes/protocols/PRO-0012/protocol.py`), and a
/// lesson's `sources`.
pub fn is_path_field(page_type: Option<&str>, key: &str) -> bool {
    PATH_FIELDS.contains(&key)
        || matches!(
            (page_type, key),
            (Some("protocol"), "source") | (Some("lesson"), "sources")
        )
}
pub fn entity(name: &str) -> Option<&'static Entity> {
    ENTITIES.iter().find(|e| e.name == name)
}

/// The types `yajna new` creates, as its help, its errors and the menu name them: every
/// type but those another command makes ([`made_by`]); a session is `agent`.
pub fn new_types() -> Vec<&'static str> {
    ENTITIES
        .iter()
        .map(|e| e.name)
        .filter(|n| made_by(n).is_none())
        .map(|n| if n == "agent_session" { "agent" } else { n })
        .collect()
}

/// `1 page`, `2 pages`: a count as it is said. A word that is not made plural by an `s` is
/// given with its plural, `copy|copies`.
pub fn plural(n: usize, word: &str) -> String {
    let (one, many) = word.split_once('|').unwrap_or((word, ""));
    match (n, many) {
        (1, _) => format!("1 {one}"),
        (_, "") => format!("{n} {one}s"),
        (_, many) => format!("{n} {many}"),
    }
}

/// A page type with its article, for messages: "an experiment", "a run".
pub fn a(etype: &str) -> String {
    let said = etype.replace('_', " ");
    let an = said.starts_with(['a', 'e', 'i', 'o', 'u']);
    format!("{} {said}", if an { "an" } else { "a" })
}

/// The allowed values of an enum field in a page type's schema, such as a run's `kind`;
/// empty when the type has no such field.
pub fn enum_values(schema: &str, field: &str) -> Vec<String> {
    let Some(file) = Schemas::get(&format!("{schema}.json")) else {
        return Vec::new();
    };
    let Ok(data) = serde_json::from_slice::<Value>(&file.data) else {
        return Vec::new();
    };
    data["properties"][field]["enum"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// A value given on the command line for an enum field must be one the schema allows, so
/// a typo fails here rather than in the next `yajna validate`.
pub fn check_enum(schema: &str, field: &str, value: &str, flag: &str) -> Res<()> {
    let allowed = enum_values(schema, field);
    if allowed.is_empty() || allowed.iter().any(|a| a == value) {
        return Ok(());
    }
    Err(crate::out::usage(format!(
        "{flag} {value}: {schema} {field} must be one of {}",
        allowed.join(", ")
    )))
}

pub fn prefix_to_type(prefix: &str) -> Option<&'static str> {
    ENTITIES.iter().find(|e| e.prefix == prefix).map(|e| e.name)
}

/// Canonical entity type for a user-typed name: lowercased, aliases resolved.
pub fn canonical_type(name: &str) -> String {
    let lower = name.to_lowercase();
    if lower == "agent" {
        return "agent_session".to_string();
    }
    ENTITIES
        .iter()
        .find(|e| e.prefix.eq_ignore_ascii_case(&lower))
        .map(|e| e.name.to_string())
        .unwrap_or(lower)
}

pub fn is_type(name: &str) -> bool {
    entity(&canonical_type(name)).is_some()
}

// Date IDs first, so `EXP-20261021-0k3m9x` is never read as the counter ID `EXP-20261021`.
// A date ID's suffix is 4 characters (older IDs) or 6 (time-sortable, ADR-0022).
pub static ID_PATTERN: LazyLock<String> = LazyLock::new(|| {
    format!(
        r"\b(?:{})-\d{{8}}-[0-9a-z]{{4}}(?:[0-9a-z]{{2}})?\b|\b(?:{})-\d{{4,}}\b",
        prefixes(|e| e.ids != Ids::Counter),
        prefixes(|e| e.ids != Ids::Dated)
    )
});
pub static ID_FULL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!("^(?:{})$", *ID_PATTERN)).unwrap());
/// An ID with an optional `namespace/` in front, as it appears in frontmatter and links.
pub static NS_ID_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"(?:\b([a-z][a-z0-9_-]*)/)?({})", *ID_PATTERN)).unwrap());
pub static LINK_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[\[([^\]|]+)(?:\|[^\]]*)?\]\]").unwrap());
/// Base 32 in ASCII order (Crockford's letters, lowercase), so suffixes sort as they read.
const SORTABLE32: &[u8] = b"0123456789abcdefghjkmnpqrstvwxyz";

/// A date ID: the UTC date, then the time of day in tenths of a second as 4 sortable base-32
/// characters, then 2 characters that tell apart IDs made in the same tenth. `tail` is
/// those 2 characters' value (random for new IDs, the old number when migrating).
pub fn date_id(prefix: &str, utc: &Zoned, tail: u32) -> String {
    let secs = (utc.hour() as u32) * 3600 + (utc.minute() as u32) * 60 + utc.second() as u32;
    let tenths = secs * 10 + (utc.subsec_nanosecond() as u32 / 100_000_000).min(9);
    let mut suffix = String::new();
    for shift in [15, 10, 5, 0] {
        suffix.push(SORTABLE32[(tenths >> shift & 31) as usize] as char);
    }
    for shift in [5, 0] {
        suffix.push(SORTABLE32[(tail >> shift & 31) as usize] as char);
    }
    format!("{prefix}-{}-{suffix}", utc.strftime("%Y%m%d"))
}

/// Take an ID for oneself: no other process that asks here is given it. Where it cannot be asked it is
/// given all the same.
fn take_id(dir: &Path, id: &str) -> bool {
    let made = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dir.join(id));
    !made.is_err_and(|e| e.kind() == std::io::ErrorKind::AlreadyExists)
}

/// Write a page that is not there yet; one that is there is left as it is.
pub(crate) fn write_new(path: &Path, text: &str) -> Res<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .at(path)?;
    file.write_all(text.as_bytes()).at(path)
}

/// `text` cut into (is_code, piece): fenced blocks and inline code spans are code. A link or
/// citation inside code is literal text, not a reference.
fn code_segments(text: &str) -> Vec<(bool, &str)> {
    static INLINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"``[^`]*``|`[^`\n]*`").unwrap());
    let mut out = Vec::new();
    let mut fence = false;
    for line in text.split_inclusive('\n') {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
            out.push((true, line));
            continue;
        }
        if fence {
            out.push((true, line));
            continue;
        }
        let mut last = 0;
        for m in INLINE.find_iter(line) {
            out.push((false, &line[last..m.start()]));
            out.push((true, m.as_str()));
            last = m.end();
        }
        out.push((false, &line[last..]));
    }
    out
}

/// The text with code blanked to spaces (newlines kept, so line numbers hold).
pub fn without_code(text: &str) -> String {
    code_segments(text)
        .into_iter()
        .map(|(code, s)| {
            if code {
                s.chars()
                    .map(|c| if c == '\n' { '\n' } else { ' ' })
                    .collect()
            } else {
                s.to_string()
            }
        })
        .collect()
}

/// Apply `f` to the prose of `text`, leaving code as written.
pub fn map_outside_code(text: &str, f: impl Fn(&str) -> String) -> String {
    code_segments(text)
        .into_iter()
        .map(|(code, s)| if code { s.to_string() } else { f(s) })
        .collect()
}

pub fn load_yaml(text: &str) -> Res<Value> {
    serde_norway::from_str::<Value>(text).map_err(|e| e.to_string())
}

/// (frontmatter mapping or None, body). Frontmatter must start on line 1.
/// A page's text with LF line endings: one checked out on Windows (core.autocrlf) has CRLF,
/// and is the same page. What yajna writes back is LF.
pub fn read_text(path: impl AsRef<Path>) -> std::io::Result<String> {
    let text = fs::read_to_string(path)?;
    Ok(if text.contains('\r') {
        text.replace("\r\n", "\n")
    } else {
        text
    })
}

pub fn split_frontmatter(text: &str) -> (Option<Map<String, Value>>, String) {
    // a page checked out on Windows (core.autocrlf) has CRLF line endings; it is the same page
    let lf;
    let text = if text.contains('\r') {
        lf = text.replace("\r\n", "\n");
        lf.as_str()
    } else {
        text
    };
    if !text.starts_with("---\n") {
        return (None, text.to_string());
    }
    let Some(end) = text[4..].find("\n---\n").map(|i| i + 4) else {
        return (None, text.to_string());
    };
    match load_yaml(&text[4..end]) {
        Ok(Value::Object(m)) => (Some(m), text[end + 5..].to_string()),
        _ => (None, text.to_string()),
    }
}

pub fn slugify(title: &str) -> String {
    static NON_ALNUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^a-z0-9]+").unwrap());
    let s = NON_ALNUM
        .replace_all(&title.to_lowercase(), "-")
        .trim_matches('-')
        .to_string();
    let s: String = s.chars().take(60).collect();
    let s = s.trim_end_matches('-');
    if s.is_empty() {
        "untitled".to_string()
    } else {
        s.to_string()
    }
}

pub fn find_root() -> Res<PathBuf> {
    let here = std::env::current_dir().map_err(|e| e.to_string())?;
    let mut p: &Path = &here;
    loop {
        if p.join(CONFIG_NAME).is_file() {
            return Ok(p.to_path_buf());
        }
        match p.parent() {
            Some(parent) => p = parent,
            None => {
                return Err(format!(
                    "not in a notebook: no {CONFIG_NAME} here or above {}",
                    here.display()
                ))
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct Page {
    pub path: PathBuf,
    pub meta: Option<Map<String, Value>>,
    pub body: String,
}

impl Page {
    pub fn id(&self) -> Option<&str> {
        self.meta.as_ref()?.get("id")?.as_str()
    }

    pub fn field(&self, key: &str) -> Option<&str> {
        self.meta.as_ref()?.get(key)?.as_str()
    }
}

#[derive(Debug, Deserialize, Default)]
pub struct Config {
    pub author: Option<String>,
    pub vault: Option<String>,
    pub timezone: Option<String>,
    pub bibliography: Option<String>,
    pub shape: Option<String>,
    pub namespace: Option<String>,
    #[serde(default)]
    pub repos: BTreeMap<String, Repo>,
    #[serde(default)]
    pub sync: SyncConfig,
    #[serde(default)]
    pub docs: DocsConfig,
    #[serde(default)]
    pub files: FilesConfig,
    #[serde(default)]
    pub data: DataConfig,
    #[serde(default)]
    pub serve: ServeConfig,
    #[serde(default)]
    pub review: ReviewConfig,
}

/// What `sign` in `[review]` may name.
pub const SIGNABLE: &[&str] = &["conclusion", "experiment", "protocol", "material"];

/// `[review]` in yajna.toml: what of an agent's work waits for a human's signature
/// (ADR-0046). Everything else an agent does is recorded and checked, not signed.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewConfig {
    /// `conclusion` (an experiment an agent concluded), `experiment` (any experiment page
    /// an agent wrote), `protocol`, `material`; default: conclusion, protocol, material
    pub sign: Option<Vec<String>>,
}

impl ReviewConfig {
    /// Whether `what`, one of [`SIGNABLE`], waits for a human.
    pub fn signs(&self, what: &str) -> bool {
        match &self.sign {
            Some(list) => list.iter().any(|s| s == what),
            None => matches!(what, "conclusion" | "protocol" | "material"),
        }
    }
}

/// `[serve]` in yajna.toml: what `yajna serve` serves besides the checkout it runs in.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServeConfig {
    /// `all` (the default): every worktree of the notebook, under `/w/<branch>/`
    /// (ADR-0039); `this`: the checkout the server runs in only
    pub worktrees: Option<String>,
}

/// `[data]` in yajna.toml: how this notebook stores large files (docs/data.md).
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DataConfig {
    /// the stores `yajna data push` sends to when `--to` is left out
    #[serde(default)]
    pub push: Vec<String>,
    /// `lz4` (the default: Xet's own, readable by Hugging Face) or `zstd` (smaller for
    /// images and tables, readable by yajna only)
    pub compression: Option<String>,
    /// how many other stores must hold a file whole before `yajna data drop` frees it from
    /// one (default 1)
    pub copies: Option<usize>,
    /// files larger than this are refused by `yajna data check` and warned about by
    /// `yajna validate` (default "5 MB")
    pub git_max: Option<String>,
    /// run outputs at least this large are stored by `result --outputs` and `run record
    /// --outputs` (default "1 MB")
    pub outputs_min: Option<String>,
}

/// `[files]` in yajna.toml: what the app shows under *Files* (ADR-0028).
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilesConfig {
    /// names or globs excluded in every root, on top of `.git`
    #[serde(default)]
    pub exclude: Vec<String>,
    /// none: the vault and `code/` (the repository itself in a `project` repo)
    #[serde(default)]
    pub roots: Vec<RootConfig>,
}

/// One `[[files.roots]]` entry.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RootConfig {
    pub name: String,
    /// relative to the repo, or absolute; `~` and `$VARS` are expanded
    pub path: String,
    #[serde(default)]
    pub exclude: Vec<String>,
    /// auto (the default), poll or off
    pub watch: Option<String>,
}

/// `[docs]` in yajna.toml: directories outside the vault (a thesis folder, say) whose doc
/// pages belong to the notebook. Only files with a yajna `id` and `type` there count.
#[derive(Debug, Default, Deserialize)]
pub struct DocsConfig {
    #[serde(default)]
    pub dirs: Vec<String>,
}

/// `[sync]` in yajna.toml: where new Google Docs go, and where links to unsynced pages point.
#[derive(Debug, Default, Deserialize)]
pub struct SyncConfig {
    /// Drive folder ID that new docs are created in (shared with the readers)
    pub folder: Option<String>,
    /// base URL of the published static site
    pub site_url: Option<String>,
}

/// One `[repos]` entry: `ns = "github:owner/repo"` or `ns = { url = "...", path = "../repo" }`.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
#[allow(dead_code)] // `url` is read by the site and the server, not by the CLI yet
pub enum Repo {
    Location(String),
    Table {
        url: Option<String>,
        path: Option<String>,
    },
}

impl Repo {
    /// Where a checkout usually is, relative to the repo root.
    pub fn path(&self) -> Option<&str> {
        match self {
            Repo::Table { path, .. } => path.as_deref(),
            Repo::Location(_) => None,
        }
    }
}

pub struct Vault {
    pub root: PathBuf,
    pub cfg: Config,
    pub author: String,
    /// `--author`, for this command
    pub given_author: Option<String>,
    pub notes: PathBuf,
    pub tz: TimeZone,
    pub counters_file: PathBuf,
}

impl Vault {
    pub fn open(root: PathBuf) -> Res<Self> {
        let text = fs::read_to_string(root.join(CONFIG_NAME))
            .map_err(|e| format!("{}: {e}", root.join(CONFIG_NAME).display()))?;
        let cfg: Config = toml::from_str(&text).map_err(|e| format!("{CONFIG_NAME}: {e}"))?;
        let author = cfg.author.clone().unwrap_or_else(|| "unknown".to_string());
        let notes = root.join(cfg.vault.as_deref().unwrap_or("notes"));
        let tzname = cfg.timezone.clone().unwrap_or_else(|| "UTC".to_string());
        let tz =
            TimeZone::get(&tzname).map_err(|e| format!("{CONFIG_NAME}: timezone {tzname}: {e}"))?;
        let counters_file = notes.join("counters.yaml");
        Ok(Vault {
            given_author: None,
            root,
            cfg,
            author,
            notes,
            tz,
            counters_file,
        })
    }

    // --- shape -----------------------------------------------------------------------
    /// `lab` (the default) or `project` (ADR-0018).
    pub fn shape(&self) -> &str {
        self.cfg.shape.as_deref().unwrap_or("lab")
    }

    pub fn is_project(&self) -> bool {
        self.shape() == "project"
    }

    pub fn namespace(&self) -> Res<&str> {
        self.cfg
            .namespace
            .as_deref()
            .ok_or_else(|| format!("{CONFIG_NAME}: no namespace"))
    }

    /// The one project of a project-shaped repo: the ID on `notes/README.md`.
    pub fn single_project(&self) -> Res<String> {
        let page = self.read(&self.notes.join("README.md"))?;
        page.id().map(str::to_string).ok_or_else(|| {
            format!(
                "{}: no id in frontmatter",
                rel(&self.notes.join("README.md"), &self.root)
            )
        })
    }

    /// Root of another namespace's checkout, when `[repos]` gives a `path` that exists.
    pub fn repo_root(&self, ns: &str) -> Option<PathBuf> {
        let p = self.root.join(self.cfg.repos.get(ns)?.path()?);
        p.join(CONFIG_NAME).is_file().then_some(p)
    }

    /// The counter ID `allocate` would give next, without taking it.
    pub fn next_counter(&self, prefix: &str) -> Res<String> {
        let text = fs::read_to_string(&self.counters_file)
            .map_err(|e| format!("{}: {e}", self.counters_file.display()))?;
        let last = text
            .lines()
            .filter_map(|l| l.split_once(':'))
            .find(|(k, _)| k.trim() == prefix)
            .and_then(|(_, n)| n.trim().parse::<i64>().ok())
            .unwrap_or(0);
        Ok(format!("{prefix}-{:04}", last + 1))
    }

    /// These IDs as the pages that have them now, each once; an error when one is unknown.
    pub fn current_ids(&self, ids: &[String]) -> Res<Vec<String>> {
        let mut out: Vec<String> = Vec::new();
        for id in ids {
            let page = self.find(id)?;
            let id = page.id().unwrap_or(id).to_string();
            if !out.contains(&id) {
                out.push(id);
            }
        }
        Ok(out)
    }

    /// The author new pages and log lines get: `--author`, else `$YAJNA_AUTHOR` (how an agent names
    /// itself for a session), else `.yajna/author` (written by `yajna worktree` for the
    /// agent of that worktree, never committed), else the human handle in yajna.toml.
    pub fn default_author(&self) -> String {
        if let Some(given) = &self.given_author {
            return given.clone();
        }
        std::env::var("YAJNA_AUTHOR")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                fs::read_to_string(self.root.join(".yajna").join("author"))
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or_else(|| self.author.clone())
    }

    // --- time ------------------------------------------------------------------------
    pub fn now(&self) -> Zoned {
        clock().to_zoned(self.tz.clone())
    }

    pub fn today(&self) -> String {
        date_of(&self.now())
    }

    // --- pages -----------------------------------------------------------------------
    pub fn read(&self, path: &Path) -> Res<Page> {
        let text = read_text(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let (meta, body) = split_frontmatter(&text);
        Ok(Page {
            path: path.to_path_buf(),
            meta,
            body,
        })
    }

    /// Every markdown page under the vault, ordered by the parts of its path.
    pub fn pages(&self) -> Res<Vec<Page>> {
        let mut paths: Vec<PathBuf> = Vec::new();
        collect_md(&self.notes, &mut paths)?;
        let key = |p: &PathBuf| {
            p.components()
                .map(|c| c.as_os_str().to_os_string())
                .collect::<Vec<OsString>>()
        };
        paths.sort_by_key(key);
        let mut pages: Vec<Page> = paths.iter().map(|p| self.read(p)).collect::<Res<_>>()?;
        // doc pages in the registered directories outside the vault: only yajna pages, so a
        // thesis chapter or a pandoc file beside them is left alone
        let mut extra: Vec<PathBuf> = Vec::new();
        for d in &self.cfg.docs.dirs {
            let dir = self.root.join(d);
            if !dir.starts_with(&self.notes) {
                collect_md(&dir, &mut extra)?;
            }
        }
        extra.sort_by_key(key);
        for p in extra {
            let page = self.read(&p)?;
            let ours = page
                .meta
                .as_ref()
                .map(|m| m.contains_key("id") && m.contains_key("type"))
                .unwrap_or(false);
            if ours {
                pages.push(page);
            }
        }
        Ok(pages)
    }

    /// ID -> path for every page that has an id (first page wins on duplicates).
    pub fn index(&self) -> Res<BTreeMap<String, PathBuf>> {
        let mut out = BTreeMap::new();
        for page in self.pages()? {
            if let Some(id) = page.id() {
                out.entry(id.to_string()).or_insert(page.path.clone());
            }
        }
        Ok(out)
    }

    /// The page `ident` names: its ID in any case, a beginning of it that no other page
    /// shares, or the ID it had before `yajna migrate-ids`.
    pub fn find(&self, ident: &str) -> Res<Page> {
        // the index reads only what changed (ADR-0052)
        let ix = crate::index::Index::open(self, false)?;
        let (_, path) = ix.resolve(ident)?;
        self.read(&self.root.join(path))
    }

    /// `find`, for a command that takes one type of page.
    pub fn find_a(&self, etype: &str, ident: &str) -> Res<Page> {
        let page = self.find(ident)?;
        match page.field("type") {
            Some(t) if t == etype => Ok(page),
            t => Err(format!(
                "{} is {}, not {}",
                page.id().unwrap_or(ident),
                a(t.unwrap_or("page of no type")),
                a(etype)
            )),
        }
    }

    /// The current ID for `ident`: itself, or the date ID of the page it was migrated to.
    pub fn canonical_id(&self, ident: &str) -> String {
        crate::index::Index::open(self, false)
            .map(|ix| ix.canonical_id(ident))
            .unwrap_or_else(|_| ident.to_string())
    }

    /// Where a project's experiments, runs, analyses and artifacts live: `notes/projects/PRJ-*/`
    /// in a lab, the vault itself in a project repo.
    pub fn project_dir(&self, prj: &str) -> Res<PathBuf> {
        if self.is_project() {
            return Ok(self.notes.clone());
        }
        let projects = self.notes.join("projects");
        let mut dirs: Vec<PathBuf> = fs::read_dir(&projects)
            .map(|rd| {
                rd.flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_dir())
                    .collect()
            })
            .unwrap_or_default();
        dirs.sort();
        let name_of = |p: &PathBuf| {
            p.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default()
        };
        if let Some(d) = dirs
            .iter()
            .find(|p| name_of(p).starts_with(&format!("{prj}-")))
        {
            return Ok(d.clone());
        }
        if let Some(d) = dirs.iter().find(|p| name_of(p) == prj) {
            return Ok(d.clone());
        }
        Err(format!(
            "{prj}: no project directory under {}",
            projects.display()
        ))
    }

    // --- ids -------------------------------------------------------------------------
    /// The counters, read under a shared lock so a write in progress is never seen.
    pub fn read_counters(&self) -> Res<Vec<(String, i64)>> {
        if !self.counters_file.is_file() {
            return Ok(Vec::new());
        }
        let err = |e: std::io::Error| format!("{}: {e}", self.counters_file.display());
        let mut f = fs::File::open(&self.counters_file).map_err(err)?;
        f.lock_shared().map_err(err)?;
        let mut text = String::new();
        f.read_to_string(&mut text).map_err(err)?;
        self.parse_counters(&text)
    }

    fn parse_counters(&self, text: &str) -> Res<Vec<(String, i64)>> {
        match load_yaml(text)? {
            Value::Object(m) => Ok(m
                .into_iter()
                .map(|(k, v)| {
                    (
                        k,
                        v.as_i64()
                            .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
                            .unwrap_or(0),
                    )
                })
                .collect()),
            Value::Null => Ok(Vec::new()),
            _ => Err(format!("{}: not a mapping", self.counters_file.display())),
        }
    }

    /// Change the counters under an exclusive lock on `counters.yaml` itself, held from the
    /// read to the write, so two processes (two `yajna new`, the CLI and the service)
    /// never hand out the same number or write back a file read half-written (ADR-0044).
    /// The new text is written over the old and then the file is cut to it: counters only
    /// grow, so the file is never seen empty.
    pub fn update_counters<R>(&self, f: impl FnOnce(&mut Vec<(String, i64)>) -> R) -> Res<R> {
        let err = |e: std::io::Error| format!("{}: {e}", self.counters_file.display());
        let mut file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&self.counters_file)
            .map_err(err)?;
        file.lock().map_err(err)?;
        let mut text = String::new();
        file.read_to_string(&mut text).map_err(err)?;
        let mut counters = self.parse_counters(&text)?;
        let out = f(&mut counters);
        let new = counters_text(&counters);
        file.seek(SeekFrom::Start(0)).map_err(err)?;
        file.write_all(new.as_bytes()).map_err(err)?;
        file.set_len(new.len() as u64).map_err(err)?;
        Ok(out)
    }

    /// Where the date IDs given lately are, a file each: in git's own directory of the repository, which
    /// all its worktrees share and nobody commits, else in the notebook's `.yajna/`. None where nothing can
    /// be written. What is a day old is taken out: its tenth of a second does not come again.
    fn taken_ids(&self) -> Option<PathBuf> {
        let dir = match crate::history::common_dir(&self.root) {
            Some(git) => git.join("yajna-ids"),
            None => {
                let own = self.root.join(".yajna/ids");
                fs::create_dir_all(&own).ok()?;
                let ignore = own.join(".gitignore");
                if !ignore.exists() {
                    fs::write(ignore, "*\n").ok()?;
                }
                own
            }
        };
        fs::create_dir_all(&dir).ok()?;
        let old = |e: &fs::DirEntry| {
            let made = e.metadata().and_then(|m| m.modified()).ok()?;
            made.elapsed().ok().filter(|t| t.as_secs() > 86_400)
        };
        for e in fs::read_dir(&dir).ok()?.flatten() {
            if e.file_name() != ".gitignore" && old(&e).is_some() {
                let _ = fs::remove_file(e.path());
            }
        }
        Some(dir)
    }

    pub fn allocate(&self, prefix: &str) -> Res<String> {
        if is_dated(prefix) {
            // `YAJNA_FIXED_TIME` makes IDs reproducible (tests, examples): that time, and a
            // sequence per prefix in place of the random characters
            if let Some(fixed) = std::env::var("YAJNA_FIXED_TIME")
                .ok()
                .filter(|t| !t.is_empty())
                .and_then(|t| t.parse::<jiff::Timestamp>().ok())
            {
                let start = format!("{prefix}-");
                let n = self
                    .index()?
                    .keys()
                    .filter(|k| k.starts_with(&start))
                    .count() as u32
                    + 1;
                return Ok(date_id(prefix, &fixed.to_zoned(TimeZone::UTC), n));
            }
            // two in one tenth of a second may draw the same two characters
            let taken = self.taken_ids();
            loop {
                let now = clock().to_zoned(TimeZone::UTC);
                let id = date_id(prefix, &now, fastrand::u32(..1024));
                if taken.as_deref().is_none_or(|dir| take_id(dir, &id)) {
                    return Ok(id);
                }
            }
        }
        let n = self.update_counters(|counters| {
            match counters.iter_mut().find(|(k, _)| k == prefix) {
                Some((_, v)) => {
                    *v += 1;
                    *v
                }
                None => {
                    counters.push((prefix.to_string(), 1));
                    1
                }
            }
        })?;
        Ok(format!("{prefix}-{n:04}"))
    }

    // --- templates -------------------------------------------------------------------
    /// Template text: `.yajna/templates/<name>` in the repo overrides the embedded copy.
    pub fn template(&self, name: &str) -> Res<String> {
        let file = if name.contains('.') {
            name.to_string()
        } else {
            format!("{name}.md")
        };
        let local = self.root.join(".yajna").join("templates").join(&file);
        // pages are written with LF wherever the template was checked out
        if local.is_file() {
            return fs::read_to_string(&local)
                .map(|t| t.replace("\r\n", "\n"))
                .map_err(|e| format!("{}: {e}", local.display()));
        }
        match Templates::get(&file) {
            Some(f) => Ok(String::from_utf8_lossy(&f.data).replace("\r\n", "\n")),
            None => Err(format!("no template {file}")),
        }
    }

    /// Fill a template: `$name`, `${name}`,
    /// `$$` for a dollar; unknown placeholders are left as written.
    pub fn render(&self, name: &str, fields: &[(&str, &str)]) -> Res<String> {
        Ok(substitute(&self.template(name)?, fields))
    }

    // --- log -------------------------------------------------------------------------
    pub fn log_path(&self, date: &str, author: Option<&str>) -> PathBuf {
        let author = author.unwrap_or(&self.author);
        let name = if author == self.author {
            date.to_string()
        } else {
            format!("{date}.{}", author.replace(':', "-"))
        };
        self.notes
            .join("log")
            .join(&date[..4.min(date.len())])
            .join(format!("{name}.md"))
    }
}

/// The text of `counters.yaml` for these prefixes.
pub fn counters_text(counters: &[(String, i64)]) -> String {
    let mut text =
        String::from("# Last allocated number per curated ID prefix. Managed by `yajna new`.\n");
    for (k, v) in counters {
        text.push_str(&format!("{k}: {v}\n"));
    }
    text
}

pub fn substitute(text: &str, fields: &[(&str, &str)]) -> String {
    static TEMPLATE_RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\$(?:(?P<escaped>\$)|(?P<named>[_a-zA-Z][_a-zA-Z0-9]*)|\{(?P<braced>[_a-zA-Z][_a-zA-Z0-9]*)\}|(?P<invalid>))").unwrap()
    });
    TEMPLATE_RE
        .replace_all(text, |caps: &regex::Captures| {
            if caps.name("escaped").is_some() {
                return "$".to_string();
            }
            let name = caps
                .name("named")
                .or_else(|| caps.name("braced"))
                .map(|m| m.as_str());
            match name.and_then(|n| fields.iter().find(|(k, _)| *k == n)) {
                Some((_, v)) => v.to_string(),
                None => caps[0].to_string(),
            }
        })
        .into_owned()
}

/// An author handle as the schemas take it: a person's, or `agent:<name>`.
pub static AUTHOR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(agent:)?[a-z][a-z0-9_-]*$").unwrap());

pub fn date_of(z: &Zoned) -> String {
    z.strftime("%Y-%m-%d").to_string()
}

/// A line that is a checkbox: whether it is ticked, and what it says.
pub(crate) fn checkbox(line: &str) -> Option<(bool, &str)> {
    static BOX_RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^\s*- \[([ xX])\] (.*?)\s*$").unwrap());
    let m = BOX_RE.captures(line)?;
    Some((&m[1] != " ", m.get(2)?.as_str()))
}

/// A checkbox that says something: a task. An empty one waits to be filled in.
pub(crate) fn task(line: &str) -> Option<(bool, &str)> {
    checkbox(line).filter(|(_, text)| !text.is_empty())
}

/// Text with each `[[ID]]` as the ID and each `[[ID|label]]` as its label.
pub(crate) fn links_as_text(text: &str) -> String {
    static SHOWN_RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]").unwrap());
    SHOWN_RE.replace_all(text, "$1").into_owned()
}

/// Now, or `$YAJNA_NOW` when it is set (tests and examples that need a day long after
/// another, as for a stale session).
pub fn clock() -> jiff::Timestamp {
    std::env::var("YAJNA_NOW")
        .ok()
        .and_then(|t| t.parse::<jiff::Timestamp>().ok())
        .unwrap_or_else(jiff::Timestamp::now)
}

pub fn iso_minutes(z: &Zoned) -> String {
    z.strftime("%Y-%m-%dT%H:%M%:z").to_string()
}

pub(crate) fn collect_md(dir: &Path, out: &mut Vec<PathBuf>) -> Res<()> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Ok(());
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_md(&p, out)?;
        } else if p.extension().map(|e| e == "md").unwrap_or(false) {
            out.push(p);
        }
    }
    Ok(())
}

pub fn rel<'a>(path: &'a Path, root: &Path) -> std::borrow::Cow<'a, str> {
    path.strip_prefix(root).unwrap_or(path).to_string_lossy()
}

#[cfg(test)]
mod tests {
    #[test]
    fn article() {
        assert_eq!(super::a("experiment"), "an experiment");
        assert_eq!(super::a("agent_session"), "an agent session");
        assert_eq!(super::a("run"), "a run");
    }

    use super::*;

    fn schema(name: &str) -> Value {
        let file =
            Schemas::get(&format!("{name}.json")).unwrap_or_else(|| panic!("no schema {name}"));
        serde_json::from_slice(&file.data).unwrap()
    }

    #[test]
    fn every_page_type_has_a_schema_for_its_ids_and_a_template() {
        let date = r"\d{8}-[0-9a-z]{4}([0-9a-z]{2})?";
        for e in ENTITIES {
            let want = match e.ids {
                Ids::Counter => format!(r"^{}-\d{{4,}}$", e.prefix),
                Ids::Dated => format!("^{}-{date}$", e.prefix),
                Ids::DatedOnceCounter => format!(r"^{}-(\d{{4,}}|{date})$", e.prefix),
            };
            let schema = schema(e.name);
            assert_eq!(schema["properties"]["id"]["pattern"], want, "{}", e.name);
            assert_eq!(schema["properties"]["type"]["const"], e.name);
            let file = Templates::get(&format!("{}.md", e.name));
            assert!(file.is_some(), "no template for {}", e.name);
        }
    }

    /// The attributes `yajna-protocol` writes on a step are the ones the step schema has, in its order.
    #[test]
    fn the_step_schema_has_every_attribute_that_is_rendered() {
        let render = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../yajna-protocol/src/yajna_protocol/render.py");
        let source = fs::read_to_string(render).unwrap();
        let (_, order) = source.split_once("ATTR_ORDER = (").unwrap();
        let order = order.split(')').next().unwrap();
        let rendered: Vec<&str> = order.split('"').skip(1).step_by(2).collect();
        let step: Value = serde_json::from_slice(&Schemas::get("step.json").unwrap().data).unwrap();
        let known: Vec<&String> = step["properties"].as_object().unwrap().keys().collect();
        assert_eq!(rendered, known);
    }

    /// The values a template lists after a field (`status: open   # open | closed`) are the
    /// schema's, in its order.
    #[test]
    fn the_values_a_template_lists_are_the_schemas() {
        let listed =
            Regex::new(r"^( *)([a-z_]+):[^#]*# ([a-z][\w-]*(?: \| [a-z][\w-]*)+)").unwrap();
        let mut seen = 0;
        for file in Templates::iter().filter(|f| f.ends_with(".md") && !f.contains('/')) {
            let text = String::from_utf8(Templates::get(&file).unwrap().data.to_vec()).unwrap();
            let front = &text[..text[4..].find("\n---\n").unwrap() + 4];
            let field = |key: &str| front.lines().find_map(|l| l.strip_prefix(key));
            let schema = schema(field("type: ").unwrap());
            let mut parent = "";
            for line in front.lines() {
                if line.ends_with(':') && !line.starts_with(' ') {
                    parent = line.trim_end_matches(':');
                }
                let Some(m) = listed.captures(line) else {
                    continue;
                };
                let mut at = &schema["properties"];
                if !m[1].is_empty() {
                    at = &at[parent]["properties"];
                }
                let values = at[&m[2]]["enum"].as_array();
                let values = values.unwrap_or_else(|| panic!("{file}: {} has no enum", &m[2]));
                let values: Vec<&str> = values
                    .iter()
                    .map(|v| v.as_str().unwrap_or("null"))
                    .collect();
                assert_eq!(
                    m[3].split(" | ").collect::<Vec<_>>(),
                    values,
                    "{file}: {}",
                    &m[2]
                );
                seen += 1;
            }
        }
        assert!(
            seen > 15,
            "{seen} lists found: the pattern no longer reads the templates"
        );
    }

    #[test]
    fn ids_of_every_age_are_read_and_nothing_else_is() {
        for id in [
            "PRJ-0001",
            "EXP-0012",
            "ANA-0003",
            "PRO-0012",
            "MAT-12345",
            "EQP-0001",
            "BLD-0004",
            "RUN-20261016-abcd",
            "RUN-20261021-0k3m9x",
            "EXP-20261021-0k3m9x",
            "PHS-20261106-2m7gv6",
            "ART-20261021-0k3m",
            "AGS-20261021-0k3m9x",
            "ANA-20261021-0k3m9x",
            "DOC-20261021-0k3m9x",
            "REV-20261021-0k3m9x",
            "LSN-20261021-0k3m9x",
        ] {
            assert!(ID_FULL_RE.is_match(id), "{id}");
        }
        for not in [
            "RUN-0001",
            "PHS-0001",
            "DOC-0002",
            "PRJ-20261021-0k3m9x",
            "EXP-12",
            "XYZ-0001",
            "EXP-20261021-0k3",
        ] {
            assert!(!ID_FULL_RE.is_match(not), "{not}");
        }
        let found: Vec<&str> = NS_ID_RE
            .find_iter("see yajna/PRO-0012, EXP-20261021-0k3m9x.")
            .map(|m| m.as_str())
            .collect();
        assert_eq!(found, ["yajna/PRO-0012", "EXP-20261021-0k3m9x"]);
    }

    #[test]
    fn a_type_is_named_by_its_name_its_prefix_or_agent() {
        for (given, want) in [
            ("PHS", "phase"),
            ("doc", "doc"),
            ("rev", "review"),
            ("agent", "agent_session"),
            ("Exp", "experiment"),
        ] {
            assert_eq!(canonical_type(given), want);
        }
        assert!(!is_type("entry"));
    }

    /// Threads of one process (the service answering two writes at once) each with its own
    /// handle on the vault get distinct numbers too.
    #[test]
    fn threads_allocate_distinct_counter_ids() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        fs::create_dir_all(root.join("notes")).unwrap();
        fs::write(
            root.join("yajna.toml"),
            "shape = \"lab\"\nvault = \"notes\"\n",
        )
        .unwrap();
        fs::write(root.join("notes/counters.yaml"), "EQP: 3\n").unwrap();
        let mut ids: Vec<String> = std::thread::scope(|s| {
            let hs: Vec<_> = (0..8)
                .map(|_| {
                    s.spawn(|| {
                        let v = Vault::open(root.clone()).unwrap();
                        (0..25)
                            .map(|_| v.allocate("PRO").unwrap())
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 200);
        let v = Vault::open(root.clone()).unwrap();
        assert_eq!(
            v.read_counters().unwrap(),
            [("EQP".to_string(), 3), ("PRO".to_string(), 200)]
        );
    }

    #[test]
    fn no_id_is_given_twice_in_one_tenth_of_a_second() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(CONFIG_NAME), "").unwrap();
        fs::create_dir(dir.path().join("notes")).unwrap();
        let v = Vault::open(dir.path().to_path_buf()).unwrap();
        // some hundreds a tenth, of 1024 there are: without asking, two are the same nearly every time
        let many = || -> Vec<String> { (0..100).map(|_| v.allocate("EXP").unwrap()).collect() };
        let ids: Vec<String> = std::thread::scope(|s| {
            let all: Vec<_> = (0..8).map(|_| s.spawn(many)).collect();
            all.into_iter().flat_map(|t| t.join().unwrap()).collect()
        });
        let distinct: std::collections::BTreeSet<&String> = ids.iter().collect();
        assert_eq!(distinct.len(), 800);
        let kept = dir.path().join(".yajna/ids");
        assert_eq!(fs::read_to_string(kept.join(".gitignore")).unwrap(), "*\n");
    }

    #[test]
    fn date_ids_sort_by_time() {
        let at = |h: i8, m: i8, s: i8, ns: i32| {
            jiff::civil::date(2026, 10, 21)
                .at(h, m, s, ns)
                .to_zoned(TimeZone::UTC)
                .unwrap()
        };
        assert_eq!(date_id("EXP", &at(0, 0, 0, 0), 0), "EXP-20261021-000000");
        let ids = [
            date_id("EXP", &at(0, 0, 0, 0), 1023),
            date_id("EXP", &at(0, 0, 0, 100_000_000), 0),
            date_id("EXP", &at(9, 59, 59, 0), 5),
            date_id("EXP", &at(10, 0, 0, 0), 4),
            date_id("EXP", &at(23, 59, 59, 900_000_000), 1023),
        ];
        let mut sorted = ids.to_vec();
        sorted.sort();
        assert_eq!(sorted, ids, "lexical order is time order");
        assert!(ids.iter().all(|i| ID_FULL_RE.is_match(i)), "{ids:?}");
        // 23:59:59.9 is 863999 tenths: base-32 digits 26 11 23 31
        assert_eq!(&ids[4][13..], "tbqzzz");
        // the counter form is still an ID, and a date ID is never read as one
        assert!(ID_FULL_RE.is_match("EXP-0007") && ID_FULL_RE.is_match("RUN-20261016-k7f3"));
        let c = NS_ID_RE.captures("see EXP-20261021-0k3m9x.").unwrap();
        assert_eq!(&c[2], "EXP-20261021-0k3m9x");
    }

    #[test]
    fn code_is_not_prose() {
        let t =
            "See [[EXP-0001]] and `[[EXP-0002]]`.\n```\n[[EXP-0003]]\n```\n``a`[[EXP-0004]]``\n";
        let w = without_code(t);
        assert!(
            w.contains("[[EXP-0001]]")
                && !w.contains("EXP-0002")
                && !w.contains("EXP-0003")
                && !w.contains("EXP-0004")
        );
        assert_eq!(w.lines().count(), t.lines().count());
        assert_eq!(map_outside_code("x `y` z", |s| s.to_uppercase()), "X `y` Z");
    }

    #[test]
    fn slug() {
        assert_eq!(slugify("Archaeal division"), "archaeal-division");
        assert_eq!(slugify("  ???  "), "untitled");
        assert_eq!(
            slugify("rc2s2 - A remote command and control session server"),
            "rc2s2-a-remote-command-and-control-session-server"
        );
    }

    #[test]
    fn template_substitution() {
        assert_eq!(
            substitute(
                "id: $id ${id}x $$ ${system} $unknown",
                &[("id", "PRJ-0001")]
            ),
            "id: PRJ-0001 PRJ-0001x $ ${system} $unknown"
        );
    }

    #[test]
    fn frontmatter() {
        let (m, body) =
            split_frontmatter("---\nid: EXP-0001\ncreated: 2026-10-16\nouter: null\n---\nbody\n");
        let m = m.unwrap();
        assert_eq!(m["id"], "EXP-0001");
        assert_eq!(m["created"], "2026-10-16");
        assert!(m["outer"].is_null());
        assert_eq!(body, "body\n");
        assert!(split_frontmatter("no frontmatter").0.is_none());
    }
}
