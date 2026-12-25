//! The command line as clap reads it, and how it is shown: every command's help, its group
//! in the top level's list and its examples follow `docs/style.md`, and the tests at the end
//! hold them to it. The menu reads what is typed through the same tree.

use std::ffi::OsString;
use std::path::PathBuf;

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};

/// The top level's commands by what they are for, in the order `yajna --help` lists them.
/// The menu offers the first two groups.
pub const GROUPS: &[(&str, &[&str])] = &[
    (
        "Every day",
        &[
            "new", "log", "todo", "tasks", "result", "show", "timeline", "tree", "runs", "validate",
        ],
    ),
    (
        "Working with agents",
        &[
            "agent", "phase", "review", "approve", "adr", "learn", "worktree",
        ],
    ),
    ("Runs and data", &["run", "data"]),
    (
        "The app and sharing",
        &["serve", "node", "hub", "site", "sync", "export", "import"],
    ),
    ("References", &["ref", "checkrefs"]),
    (
        "Setting up and upkeep",
        &[
            "init",
            "adopt",
            "skill",
            "repos",
            "index",
            "renumber",
            "graduate",
            "migrate-ids",
            "migrate-lines",
        ],
    ),
];

#[derive(Parser, Debug)]
#[command(
    name = "yajna",
    version,
    about = "A notebook for work done with coding agents, in plain markdown and git.",
    max_term_width = 100
)]
pub struct Cli {
    /// the notebook's directory (default: the nearest one with a yajna.toml, from here up)
    #[arg(long, global = true, value_name = "PATH")]
    pub root: Option<PathBuf>,
    /// who writes: a handle, or agent:<name> (default: $YAJNA_AUTHOR, else .yajna/author, else
    /// yajna.toml)
    #[arg(long, global = true, value_name = "HANDLE", value_parser = handle)]
    pub author: Option<String>,
    #[command(subcommand)]
    pub cmd: Option<Cmd>,
}

/// The command line read, from the program's name on.
pub fn read(words: impl IntoIterator<Item = OsString>) -> Result<Cli, clap::Error> {
    let words = global_first(words.into_iter().collect());
    Cli::from_arg_matches(&command().try_get_matches_from(words)?)
}

/// `todo` and `sync` take either words or a subcommand, and clap looks for no subcommand once
/// it has met an option: the global ones between the two (`todo --author ada done 3`) go to
/// the front, where they mean the same.
fn global_first(words: Vec<OsString>) -> Vec<OsString> {
    let (mut front, mut rest) = (Vec::new(), Vec::new());
    let mut words = words.into_iter();
    front.extend(words.next());
    while let Some(w) = words.next() {
        let s = w.to_str().unwrap_or("");
        if s == "--author" || s == "--root" {
            front.push(w);
            front.extend(words.next());
        } else if s.starts_with("--author=") || s.starts_with("--root=") {
            front.push(w);
        } else {
            let on = matches!(s, "todo" | "sync") && rest.is_empty();
            rest.push(w);
            if !on {
                break;
            }
        }
    }
    front.into_iter().chain(rest).chain(words).collect()
}

/// A page type `yajna new` makes, by its name or its ID's prefix.
fn page_type(s: &str) -> Result<String, String> {
    let t = crate::vault::canonical_type(s);
    if let Some(how) = crate::vault::made_by(&t) {
        return Err(how.to_string());
    }
    if crate::vault::is_type(&t) {
        return Ok(t);
    }
    Err(format!("one of {}", crate::vault::new_types().join(", ")))
}

/// The values a page type's schema gives a field, named by the parser when another is given.
fn one_of(schema: &str, field: &str) -> clap::builder::PossibleValuesParser {
    crate::vault::enum_values(schema, field).into()
}

fn day(s: &str) -> Result<String, String> {
    if s.len() == 10 && s.parse::<jiff::civil::Date>().is_ok() {
        return Ok(s.to_string());
    }
    Err("a day is YYYY-MM-DD".to_string())
}

fn clock(s: &str) -> Result<String, String> {
    if s.len() == 5 && jiff::civil::Time::strptime("%H:%M", s).is_ok() {
        return Ok(s.to_string());
    }
    Err("a time is HH:MM".to_string())
}

/// `today`, `fri`, `+3d` or a day: read again against the notebook's own today.
fn due(s: &str) -> Result<String, String> {
    crate::anywhere::parse_due(s, jiff::civil::date(2026, 1, 1)).map(|_| s.to_string())
}

/// A title, or anything else that is not left empty.
fn words(s: &str) -> Result<String, String> {
    if s.trim().is_empty() {
        return Err("it is empty".to_string());
    }
    Ok(s.trim().to_string())
}

/// An author handle, as the schemas take it.
fn handle(s: &str) -> Result<String, String> {
    if crate::vault::AUTHOR_RE.is_match(s) {
        return Ok(s.to_string());
    }
    Err("a handle is lowercase letters, digits, _ and -, with agent: before an agent's".to_string())
}

/// The parser, with the top level's commands listed by group: clap has one heading for all
/// of them.
pub fn command() -> clap::Command {
    let root = Cli::command();
    let mut list = String::new();
    for (group, names) in GROUPS {
        list.push_str(&format!("\n{group}:\n"));
        for name in *names {
            let about = root
                .find_subcommand(name)
                .and_then(|c| c.get_about())
                .map(|a| a.to_string())
                .unwrap_or_default();
            list.push_str(&format!("  {name:<14} {about}\n"));
        }
    }
    root.help_template(format!(
        "{{about}}\n\n{{usage-heading}} {{usage}}\n{list}\nOptions:\n{{options}}\n\n\
         `yajna help <command>` says more of one. Without a command yajna opens a menu.\n\
         Guide: https://leoank.github.io/yajna/\n"
    ))
}

#[derive(Subcommand, Debug, Clone)]
#[allow(clippy::enum_variant_names)] // `ResultCmd`: `Result` would shadow the std type
pub enum Cmd {
    /// the command tree and the page types as JSON, for this repo's own checks
    #[command(name = "__tree", hide = true)]
    CommandTree,
    /// create a notebook: a lab, or one project beside its code
    ///
    /// A lab holds many projects and the protocols, materials and equipment they share. A
    /// project notebook sits inside one code repo.
    #[command(
        after_help = "Examples:\n  yajna init lab mylab\n  yajna init project \"Growth model\"\n\nGuide: https://leoank.github.io/yajna/concepts/notebook.html"
    )]
    Init {
        #[command(subcommand)]
        shape: InitShape,
    },
    /// create a page from its template, with an ID of its own
    ///
    /// The page's path is printed last. Fill its sections; the lines under the headings say
    /// with what.
    #[command(
        after_help = "Examples:\n  yajna new project \"Yeast heat shock\"\n  yajna new experiment \"Does a 42C pulse slow growth?\" --project PRJ-0001\n  yajna new run --experiment EXP-20261022-cwr123 --kind bench\n\nGuide: https://leoank.github.io/yajna/concepts/notebook.html"
    )]
    New {
        #[arg(value_name = "TYPE", help = format!("{}; omit for an interactive prompt", crate::vault::new_types().join(", ")))]
        #[arg(value_parser = page_type, add = crate::complete::by(crate::complete::types))]
        etype: Option<String>,
        /// the page's title; a run needs none
        #[arg(value_parser = words)]
        title: Option<String>,
        /// the project it belongs to, PRJ-…; needed in a lab for an experiment, phase, run,
        /// analysis or artifact
        #[arg(long)]
        #[arg(add = crate::complete::by(crate::complete::projects))]
        project: Option<String>,
        /// the experiment a run belongs to, EXP-…; implies its project
        #[arg(long)]
        #[arg(add = crate::complete::by(crate::complete::experiments))]
        experiment: Option<String>,
        /// the kind of a run, material, protocol or doc, such as compute, plasmid, bench or
        /// meeting
        #[arg(long)]
        #[arg(add = crate::complete::by(crate::complete::kinds))]
        kind: Option<String>,
        /// for a project: also make code/<slug>/ with a flake, a README and design docs
        #[arg(long)]
        code: bool,
        /// for a doc: the directory to create it in, from the notebook's root (default:
        /// notes/docs)
        ///
        /// A directory outside the notebook's own is added to [docs] in yajna.toml.
        #[arg(long)]
        dir: Option<String>,
        /// for a run: the script that makes it again, from the notebook's root; a stub is
        /// written when there is none
        #[arg(long)]
        script: Option<String>,
    },
    /// make an existing markdown file a page, keeping its body
    ///
    /// The type's frontmatter goes on top and the file is renamed to start with its new ID. A
    /// doc stays in its directory; other types move to where they live.
    #[command(
        after_help = "Examples:\n  yajna adopt thesis/proposal.md --kind proposal --dry-run\n\nGuide: https://leoank.github.io/yajna/guides/docs-and-sync.html"
    )]
    Adopt {
        /// the markdown file, inside this notebook
        file: PathBuf,
        /// the page type
        #[arg(long = "type", value_name = "TYPE", default_value = "doc")]
        #[arg(value_parser = page_type, add = crate::complete::by(crate::complete::types))]
        etype: String,
        /// the title (default: the file's own, else its first heading, else its name)
        #[arg(long)]
        #[arg(value_parser = words)]
        title: Option<String>,
        /// the kind, as for `yajna new`
        #[arg(long)]
        #[arg(add = crate::complete::by(crate::complete::kinds))]
        kind: Option<String>,
        /// the project it belongs to, PRJ-…
        #[arg(long)]
        #[arg(add = crate::complete::by(crate::complete::projects))]
        project: Option<String>,
        /// the experiment a run belongs to, EXP-…
        #[arg(long)]
        #[arg(add = crate::complete::by(crate::complete::experiments))]
        experiment: Option<String>,
        /// say what would change, and change nothing
        #[arg(long)]
        dry_run: bool,
    },
    /// append a timestamped line to today's log
    ///
    /// In this notebook the change is yours to commit. Written from outside a notebook's
    /// directory, with --in, the line is committed there on its own.
    #[command(
        after_help = "Examples:\n  yajna log \"Streaked plates for [[EXP-20261022-cwr123]]. #bench\"\n  yajna log --in mylab/PRJ-0001 \"Plates are contaminated\"\n\nGuide: https://leoank.github.io/yajna/concepts/log.html"
    )]
    Log {
        /// the line; read from stdin when left out
        text: Vec<String>,
        /// another notebook, by name, or a project in it: <notebook>[/<PRJ-… or slug>]
        /// (default: this one, else `default` in the user config)
        #[arg(long = "in", value_name = "TARGET")]
        #[arg(add = crate::complete::by(crate::complete::notebooks))]
        target: Option<String>,
        /// choose the notebook from a list
        #[arg(long, conflicts_with = "target")]
        pick: bool,
        /// write the lines in $VISUAL or $EDITOR, one per paragraph
        #[arg(short = 'e', long)]
        edit: bool,
        /// the day it happened, YYYY-MM-DD (default: today)
        #[arg(long)]
        #[arg(value_parser = day)]
        date: Option<String>,
        /// the time it happened, HH:MM (default: now)
        #[arg(long)]
        #[arg(value_parser = clock)]
        time: Option<String>,
    },
    /// record a run from the ===RESULT=== line of its output
    ///
    /// Reads the output for a line that starts with ===RESULT=== and holds one JSON object.
    /// Writes a RUN page with the numbers, and a row in the experiment's results.tsv.
    #[command(
        after_help = "Examples:\n  ./grow.sh | yajna result --experiment EXP-20261022-cwr123 --script grow.sh\n\nGuide: https://leoank.github.io/yajna/guides/runs.html"
    )]
    #[command(name = "result")]
    ResultCmd {
        /// the experiment the run belongs to, EXP-…
        #[arg(long)]
        #[arg(add = crate::complete::by(crate::complete::experiments))]
        experiment: String,
        /// the output to read (default: stdin)
        file: Option<PathBuf>,
        /// the run's kind
        #[arg(long, default_value = "compute")]
        #[arg(value_parser = one_of("run", "kind"))]
        kind: String,
        /// text for the run's page
        #[arg(long)]
        note: Option<String>,
        /// the script that makes it again, from the notebook's root
        #[arg(long)]
        script: Option<String>,
        /// variables the run needed: NAME takes its value from here, NAME=VALUE gives it
        ///
        /// Data roots and offline flags, for example. A name that looks like a credential is
        /// refused.
        #[arg(long, num_args = 1.., value_name = "NAME[=VALUE]")]
        env: Vec<String>,
        /// files the result rests on, kept with their hashes: in the notebook, or under a
        /// variable given to --env
        #[arg(long, num_args = 1.., value_name = "PATH")]
        outputs: Vec<PathBuf>,
    },
    /// record, open, compare or repeat a compute run
    #[command(
        after_help = "Examples:\n  yajna run record RUN-20261022-cwx0rf --outputs figures/growth.png\n  yajna run reproduce RUN-20261022-cwx0rf\n\nGuide: https://leoank.github.io/yajna/guides/runs.html"
    )]
    Run {
        #[command(subcommand)]
        action: RunAction,
    },
    /// list open checkboxes, overdue first
    ///
    /// Then by priority (p:1 to p:3) and due date (due:YYYY-MM-DD). The numbers are for `yajna
    /// todo done`.
    #[command(
        after_help = "Examples:\n  yajna tasks\n  yajna tasks --all\n\nGuide: https://leoank.github.io/yajna/guides/queries.html"
    )]
    Tasks {
        /// also the ticked ones
        #[arg(long)]
        done: bool,
        /// another notebook, by name, or a project in it: <notebook>[/<PRJ-… or slug>]
        /// (default: this one, else `default` in the user config)
        #[arg(long = "in", value_name = "TARGET")]
        #[arg(add = crate::complete::by(crate::complete::notebooks))]
        target: Option<String>,
        /// every notebook `yajna repos` lists
        #[arg(long, conflicts_with = "target")]
        all: bool,
        /// print it as JSON
        #[arg(long)]
        json: bool,
    },
    /// add a loose todo, or tick one
    ///
    /// It goes to notes/tasks.md, under the project's heading when one is named. Written from
    /// outside a notebook's directory, with --in, it is committed there on its own.
    #[command(
        after_help = "Examples:\n  yajna todo \"Order YPD plates\" --due fri -p 1\n  yajna todo done 3\n\nGuide: https://leoank.github.io/yajna/guides/queries.html"
    )]
    #[command(args_conflicts_with_subcommands = true)]
    Todo {
        #[command(subcommand)]
        action: Option<TodoAction>,
        /// the todo
        text: Vec<String>,
        /// another notebook, by name, or a project in it: <notebook>[/<PRJ-… or slug>]
        /// (default: this one, else `default` in the user config)
        #[arg(long = "in", value_name = "TARGET")]
        #[arg(add = crate::complete::by(crate::complete::notebooks))]
        target: Option<String>,
        /// choose the notebook from a list
        #[arg(long, conflicts_with = "target")]
        pick: bool,
        /// write the todos in $VISUAL or $EDITOR, one per paragraph
        #[arg(short = 'e', long)]
        edit: bool,
        /// when it is due: YYYY-MM-DD, today, tomorrow, a weekday, +3d or +2w
        #[arg(long)]
        #[arg(value_parser = due)]
        due: Option<String>,
        /// priority, 1 (highest) to 3
        #[arg(short = 'p', long, value_parser = clap::value_parser!(u8).range(1..=3))]
        priority: Option<u8>,
    },
    /// list the notebooks this machine knows
    ///
    /// Those yajna has run in, and those pinned under [repos] in ~/.config/yajna/config.toml. A
    /// notebook in a temporary directory is not remembered.
    #[command(
        after_help = "Examples:\n  yajna repos\n  yajna repos forget oldlab\n\nGuide: https://leoank.github.io/yajna/guides/queries.html"
    )]
    Repos {
        #[command(subcommand)]
        action: Option<ReposAction>,
        /// print it as JSON
        #[arg(long)]
        json: bool,
    },
    /// show a reference by its citation key
    #[command(
        after_help = "Examples:\n  yajna ref shih2015cloning --note\n\nGuide: https://leoank.github.io/yajna/guides/references.html"
    )]
    Ref {
        /// the citation key, as in @key
        key: String,
        /// create the reading note, notes/references/<key>.md
        #[arg(long)]
        note: bool,
    },
    /// check that cited references are real
    ///
    /// Each entry's DOI is resolved at doi.org, or its title searched on Crossref, and compared
    /// with what the entry says. Needs the network.
    #[command(
        after_help = "Examples:\n  yajna checkrefs\n  yajna checkrefs references/library.bib --update\n\nGuide: https://leoank.github.io/yajna/guides/references.html"
    )]
    Checkrefs {
        /// pages, by ID or path, or directories to check, or one .bib to check whole (default: every
        /// page)
        targets: Vec<PathBuf>,
        /// how alike the titles must be, 0 to 1
        #[arg(long, default_value_t = crate::checkrefs::THRESHOLD)]
        threshold: f64,
        /// with a .bib: rewrite each entry that checks out from its DOI, keeping its key
        #[arg(long)]
        update: bool,
        /// print the report as JSON
        #[arg(long)]
        json: bool,
        /// an address to send with each request, for Crossref's faster queue
        #[arg(long)]
        mailto: Option<String>,
    },
    /// check every page, link and convention
    ///
    /// Notes on what waits to be closed go to stderr and fail nothing.
    #[command(
        after_help = "Examples:\n  yajna validate\n  yajna validate --against main\n\nGuide: https://leoank.github.io/yajna/concepts/notebook.html"
    )]
    Validate {
        /// also check this branch against another, such as main: a counter ID made on both is a
        /// collision
        #[arg(long, value_name = "REF")]
        against: Option<String>,
        /// hold only pages created and logs dated from this day on to the conventions,
        /// YYYY-MM-DD
        ///
        /// For a notebook still being filled in from before. The form of every page is checked
        /// regardless.
        #[arg(long, value_name = "YYYY-MM-DD")]
        #[arg(value_parser = day)]
        since: Option<String>,
        /// print it as JSON
        #[arg(long)]
        json: bool,
    },
    /// bundle changed pages, read-only, for an institution's ELN
    ///
    /// By default every page changed since the last export recorded in notes/exports.tsv.
    #[command(
        after_help = "Examples:\n  yajna export --dry-run\n  yajna export EXP-20261022-cwr123\n\nGuide: https://leoank.github.io/yajna/guides/export-import.html"
    )]
    Export {
        /// only these pages
        #[arg(add = crate::complete::by(crate::complete::any))]
        ids: Vec<String>,
        /// every page
        #[arg(long)]
        all: bool,
        /// pages changed since this commit, not since the last export
        #[arg(long, value_name = "REV")]
        since: Option<String>,
        /// where to write the bundle (default: exports/ in yajna's cache)
        #[arg(long)]
        out: Option<PathBuf>,
        /// list what would be exported, and write nothing
        #[arg(long)]
        dry_run: bool,
        /// export with uncommitted changes too; the manifest says so
        #[arg(long)]
        allow_dirty: bool,
    },
    /// write pages from another tool's exported files
    #[command(after_help = "Guide: https://leoank.github.io/yajna/guides/export-import.html")]
    Import {
        #[command(subcommand)]
        source: ImportSource,
    },
    /// publish marked pages to Google Docs and bring comments back
    ///
    /// Pages with `sync: {provider: gdoc, mode: publish}` or `mode: mirror`. Comments arrive
    /// under the page's Review heading; `yajna sync pull` brings edits made in mirror docs
    /// back.
    #[command(
        after_help = "Examples:\n  yajna sync --dry-run\n  yajna sync DOC-20261022-cwz8k1\n\nGuide: https://leoank.github.io/yajna/guides/docs-and-sync.html"
    )]
    #[command(args_conflicts_with_subcommands = true)]
    Sync {
        #[command(subcommand)]
        action: Option<SyncAction>,
        /// only these pages
        #[arg(add = crate::complete::by(crate::complete::any))]
        ids: Vec<String>,
        /// say what would happen, without the network
        #[arg(long)]
        dry_run: bool,
        /// publish without bringing comments back
        #[arg(long)]
        no_comments: bool,
        /// publish mirror pages over edits in their docs that were not pulled, losing them
        #[arg(long)]
        overwrite: bool,
    },
    /// move listed experiments' and runs' lines onto their own pages
    ///
    /// The line a project page gives an experiment, and an experiment page a run, becomes that
    /// page's `asks:` and `found:`. Review the change and commit it.
    #[command(after_help = "Examples:\n  yajna migrate-lines --dry-run")]
    #[command(name = "migrate-lines")]
    MigrateLines {
        /// list what would move, and change nothing
        #[arg(long)]
        dry_run: bool,
    },
    /// give pages with older IDs a date ID
    ///
    /// Experiments and analyses with counter IDs, and date IDs with a four-character suffix.
    /// Every reference follows, and each page keeps its old ID.
    #[command(
        after_help = "Examples:\n  yajna migrate-ids --dry-run\n\nGuide: https://leoank.github.io/yajna/concepts/ids-and-links.html"
    )]
    #[command(name = "migrate-ids")]
    MigrateIds {
        /// list the new IDs, and change nothing
        #[arg(long)]
        dry_run: bool,
    },
    /// give a page the next free counter ID, rewriting every link
    ///
    /// For a number two branches both allocated.
    #[command(
        after_help = "Examples:\n  yajna renumber PRJ-0004\n\nGuide: https://leoank.github.io/yajna/guides/parallel.html"
    )]
    Renumber {
        /// the page's ID now, such as PRJ-0004
        #[arg(add = crate::complete::by(crate::complete::any))]
        old: String,
        /// its new ID (default: the next free one)
        new: Option<String>,
        /// say what would change, and change nothing
        #[arg(long)]
        dry_run: bool,
    },
    /// start a branch in a git worktree of its own for an agent
    ///
    /// The branch is <project>/<topic>, and the worktree has its own author handle, so its log
    /// lines are its own.
    #[command(
        after_help = "Examples:\n  yajna worktree PRJ-0001 growth-fit\n\nGuide: https://leoank.github.io/yajna/guides/parallel.html"
    )]
    Worktree {
        /// the project the work belongs to, PRJ-…
        #[arg(add = crate::complete::by(crate::complete::projects))]
        project: String,
        /// what the branch is for, in a few words
        topic: String,
        /// the agent that will work there; its handle becomes agent:<agent>-<project>-<topic>
        #[arg(long, default_value = "claude")]
        agent: String,
        /// the branch to start from
        #[arg(long, default_value = "main")]
        from: String,
        /// where to put the worktree (default: beside this checkout)
        #[arg(long)]
        path: Option<PathBuf>,
    },
    /// review changes in the notebook, with threads on their lines
    ///
    /// Of a branch, a range of commits, a page, a run, an experiment or a phase.
    #[command(
        after_help = "Examples:\n  yajna review inbox\n  yajna review show REV-20261022-cx1a2b --diff\n\nGuide: https://leoank.github.io/yajna/guides/review.html"
    )]
    Review {
        #[command(subcommand)]
        action: ReviewAction,
    },
    /// be taught how the code here works, a checked step at a time
    ///
    /// A lesson is a page and what was said beside it. An agent's session teaches it through these commands, and
    /// you answer in the app or here. It finds out what you know, plans from there, and checks each step.
    #[command(
        after_help = "Examples:\n  yajna learn start \"Why is growth fitted in log space?\" --about code/growth/fit.py\n  yajna learn list --open"
    )]
    Learn {
        #[command(subcommand)]
        action: LearnAction,
    },
    /// approve pages that wait for a human
    ///
    /// `review: pending` becomes `review: approved`, with who and when. A human only. Approving
    /// a review does this for the pages it covers.
    #[command(
        after_help = "Examples:\n  yajna approve EXP-20261022-cwr123\n\nGuide: https://leoank.github.io/yajna/concepts/authors.html"
    )]
    Approve {
        /// the pages, by ID
        #[arg(required = true)]
        #[arg(add = crate::complete::by(crate::complete::pages_to_approve))]
        ids: Vec<String>,
    },
    /// serve every notebook on this machine, always on
    ///
    /// On a unix socket and a loopback port of the owner's, with a home page across the
    /// notebooks.
    #[command(
        after_help = "Examples:\n  yajna node url\n\nGuide: https://leoank.github.io/yajna/guides/node.html"
    )]
    Node {
        #[command(subcommand)]
        action: NodeAction,
    },
    /// reach every machine's notebooks at one address
    ///
    /// Each machine's node holds a link to the hub, and a client sees what its token allows.
    #[command(
        after_help = "Examples:\n  yajna hub token list\n\nGuide: https://leoank.github.io/yajna/guides/node.html"
    )]
    Hub {
        #[command(subcommand)]
        action: HubAction,
    },
    /// list, accept and reject the decision records agents proposed
    ///
    /// Records in docs/decisions/ and in each code project's, whose status is `proposed`.
    #[command(
        after_help = "Examples:\n  yajna adr list\n  yajna adr accept docs/decisions/ADR-0001-fit-in-log-space.md\n  yajna adr reject docs/decisions/ADR-0001-fit-in-log-space.md \"the noise is not multiplicative\"\n\nGuide: https://leoank.github.io/yajna/guides/decisions.html"
    )]
    Adr {
        #[command(subcommand)]
        action: AdrAction,
    },
    /// close an agent's session, or list the stale ones
    #[command(
        after_help = "Examples:\n  yajna agent finish \"Growth fit done\"\n  yajna agent stale\n\nGuide: https://leoank.github.io/yajna/guides/sessions.html"
    )]
    Agent {
        #[command(subcommand)]
        action: AgentAction,
    },
    /// start, claim commits for, and close a project's phases
    #[command(
        after_help = "Examples:\n  yajna phase start PHS-20261022-cx3m7k\n  yajna phase claim PHS-20261022-cx3m7k HEAD~1 HEAD\n\nGuide: https://leoank.github.io/yajna/guides/phases.html"
    )]
    Phase {
        #[command(subcommand)]
        action: PhaseAction,
    },
    /// keep large files in deduplicated stores, outside git
    ///
    /// An ART page names each file by its hash; the stores hold the bytes, here and on other
    /// machines.
    #[command(
        after_help = "Examples:\n  yajna data add scans/plate1 --project PRJ-0001\n  yajna data status\n\nGuide: https://leoank.github.io/yajna/guides/data.html"
    )]
    Data {
        #[command(subcommand)]
        action: DataAction,
    },
    /// rebuild the index that queries read
    ///
    /// It is a cache outside the notebook, brought up to date by every query; this builds it
    /// from nothing.
    #[command(
        after_help = "Examples:\n  yajna index\n\nGuide: https://leoank.github.io/yajna/guides/queries.html"
    )]
    Index,
    /// show a page: its fields, links out and in, log mentions
    #[command(
        after_help = "Examples:\n  yajna show EXP-20261022-cwr123\n\nGuide: https://leoank.github.io/yajna/guides/queries.html"
    )]
    Show {
        /// any page's ID
        #[arg(add = crate::complete::by(crate::complete::any))]
        id: Option<String>,
        /// print it as JSON
        #[arg(long)]
        json: bool,
    },
    /// list everything that happened to a page, by date
    ///
    /// Log lines that mention it, pages that link it, and its runs.
    #[command(
        after_help = "Examples:\n  yajna timeline MAT-0210\n\nGuide: https://leoank.github.io/yajna/guides/queries.html"
    )]
    Timeline {
        /// any page's ID, such as a material's
        #[arg(add = crate::complete::by(crate::complete::any))]
        id: Option<String>,
        /// print it as JSON
        #[arg(long)]
        json: bool,
    },
    /// show a project's experiments by theme
    ///
    /// With status, outcome, number of runs, and what influenced what.
    #[command(
        after_help = "Examples:\n  yajna tree PRJ-0001\n\nGuide: https://leoank.github.io/yajna/guides/queries.html"
    )]
    Tree {
        /// the project, PRJ-… (left out in a project notebook)
        #[arg(add = crate::complete::by(crate::complete::projects))]
        project: Option<String>,
        /// print it as JSON
        #[arg(long)]
        json: bool,
    },
    /// list an experiment's runs with their metrics
    #[command(
        after_help = "Examples:\n  yajna runs EXP-20261022-cwr123 --by doubling_h\n\nGuide: https://leoank.github.io/yajna/guides/queries.html"
    )]
    Runs {
        /// the experiment, EXP-… (default: choose from a list)
        #[arg(add = crate::complete::by(crate::complete::experiments))]
        experiment: Option<String>,
        /// the metric to sort by, smallest first
        #[arg(long)]
        by: Option<String>,
        /// largest first
        #[arg(long)]
        desc: bool,
        /// print it as JSON
        #[arg(long)]
        json: bool,
    },
    /// write the agent skill into .claude/skills/yajna/
    ///
    /// How an agent works in the notebook. Run it again after updating yajna.
    #[command(
        after_help = "Examples:\n  yajna skill\n\nGuide: https://leoank.github.io/yajna/guides/claude-code.html"
    )]
    Skill {
        /// print its core, SKILL.md, and write nothing
        #[arg(long)]
        print: bool,
    },
    /// write the notebook as a static site
    #[command(
        after_help = "Examples:\n  yajna site --out public\n\nGuide: https://leoank.github.io/yajna/guides/site.html"
    )]
    Site {
        /// where to write it (default: yajna's cache)
        #[arg(long)]
        out: Option<PathBuf>,
        /// serve it too, as `yajna serve` does
        #[arg(long)]
        serve: bool,
        /// with --serve: the port, 0 for any free one
        #[arg(long, default_value_t = 8765)]
        port: u16,
        /// with --serve: open the browser
        #[arg(long)]
        open: bool,
    },
    /// serve the notebook's app on this machine
    ///
    /// At 127.0.0.1, for reading; --review allows writing from the browser. The app follows
    /// changes to the files.
    #[command(
        after_help = "Examples:\n  yajna serve --open\n  yajna serve --review\n\nGuide: https://leoank.github.io/yajna/guides/web-app.html"
    )]
    Serve {
        /// has no effect; kept so that a command that gives it still runs
        #[arg(long, hide = true)]
        out: Option<PathBuf>,
        /// the port, 0 for any free one
        #[arg(long, default_value_t = 8765)]
        port: u16,
        /// open the browser, able to write when --review is given
        #[arg(long)]
        open: bool,
        /// answer requests addressed to this host name too, such as one a proxy forwards;
        /// repeatable
        #[arg(long = "host", value_name = "NAME")]
        hosts: Vec<String>,
        /// allow writing from the browser, at an address with a one-time token that is printed
        #[arg(long)]
        review: bool,
        /// serve every notebook this machine knows on this unix socket instead, each under
        /// /n/<notebook>/
        #[arg(long, value_name = "PATH", conflicts_with_all = ["out", "port", "open", "hosts", "review"])]
        socket: Option<PathBuf>,
    },
    /// move a code project into a repo of its own
    ///
    /// Its code goes with its history and its notebook with its pages; the lab's page says
    /// where it moved.
    #[command(
        after_help = "Examples:\n  yajna graduate PRJ-0001 --to github:ada/growth\n\nGuide: https://leoank.github.io/yajna/guides/projects.html"
    )]
    Graduate {
        /// the project, PRJ-…
        #[arg(add = crate::complete::by(crate::complete::projects))]
        project: String,
        /// where the new repo will live, such as github:ada/growth
        #[arg(long, required_unless_present = "commits_only")]
        to: Option<String>,
        /// the new repo's checkout (default: beside this one, named after the notebook)
        #[arg(long)]
        into: Option<PathBuf>,
        /// the new notebook's name in links (default: the last part of --to)
        #[arg(long)]
        namespace: Option<String>,
        /// only rewrite the lab's commits its pages name, for a project that has graduated
        /// already
        #[arg(long)]
        commits_only: bool,
        /// say what would change, and change nothing
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum SyncAction {
    /// sign in with the Google account that owns the docs
    ///
    /// Once. A refresh token is kept outside the notebook.
    #[command(after_help = "Examples:\n  yajna sync login --client client.json")]
    Login {
        /// the OAuth client JSON, of type Desktop app, from the Google Cloud console
        #[arg(long)]
        client: PathBuf,
    },
    /// bring edits made in mirror docs back into their pages
    ///
    /// As uncommitted changes, merged three ways with the notebook. Conflicts are left as
    /// markers to resolve.
    #[command(after_help = "Examples:\n  yajna sync pull")]
    Pull {
        /// only these pages
        #[arg(add = crate::complete::by(crate::complete::any))]
        ids: Vec<String>,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum ImportSource {
    /// make materials and experiments of Benchling's exports
    ///
    /// GenBank files (.gb, .gbk, .genbank) become materials. Entry JSON from the Benchling API,
    /// one entry or a list, becomes experiments.
    #[command(
        after_help = "Examples:\n  yajna import benchling exports/ --project PRJ-0001 --dry-run"
    )]
    Benchling {
        /// files or directories exported from Benchling
        #[arg(required = true)]
        paths: Vec<PathBuf>,
        /// the project the entries belong to, PRJ-…
        #[arg(long)]
        #[arg(add = crate::complete::by(crate::complete::projects))]
        project: Option<String>,
        /// the kind of material a GenBank record is
        #[arg(long, default_value = "plasmid")]
        #[arg(value_parser = one_of("material", "kind"))]
        kind: String,
        /// the status of the imported experiments
        #[arg(long, default_value = "concluded")]
        #[arg(value_parser = one_of("experiment", "status"))]
        status: String,
        /// list what would be imported, and write nothing
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum DataAction {
    /// store files and write an ART page for each
    ///
    /// Each is stored in this machine's `local` store, sharing what is already there, and stays
    /// where it is. A folder becomes one bundle with one page. With --art, a page of `store:
    /// path` is converted instead.
    #[command(
        after_help = "Examples:\n  yajna data add scans/plate1 --project PRJ-0001 --run RUN-20261022-cwx0rf"
    )]
    Add {
        /// files and folders; with --art, where its data is when not at the page's path
        #[arg(required_unless_present = "art")]
        paths: Vec<PathBuf>,
        /// convert this ART-… page of `store: path` instead of making one
        #[arg(long, conflicts_with_all = ["project", "run", "title"], add = crate::complete::by(crate::complete::artifacts))]
        art: Option<String>,
        /// the project they belong to, PRJ-…
        #[arg(long, add = crate::complete::by(crate::complete::projects))]
        project: Option<String>,
        /// the run that made them, RUN-…
        #[arg(long, add = crate::complete::by(crate::complete::runs))]
        run: Option<String>,
        /// the page's title, for one file (default: the file's name)
        #[arg(long)]
        #[arg(value_parser = words)]
        title: Option<String>,
        /// also push them to this store
        #[arg(long)]
        to: Option<String>,
    },
    /// copy stored data to another store
    ///
    /// Only what that store lacks is sent.
    #[command(after_help = "Examples:\n  yajna data push --to lab")]
    Push {
        /// ART-… or RUN-… (its stored outputs) IDs, or paths (default: all)
        #[arg(add = crate::complete::by(crate::complete::stored_data))]
        targets: Vec<String>,
        /// the store (default: every one in `[data] push`)
        #[arg(long)]
        to: Option<String>,
    },
    /// copy stored data from another store into `local`
    ///
    /// Without writing the files out; `yajna data get` does that.
    #[command(after_help = "Examples:\n  yajna data pull ART-20261022-cx5n2p")]
    Pull {
        /// ART-… or RUN-… (its stored outputs) IDs, or paths (default: all)
        #[arg(add = crate::complete::by(crate::complete::stored_data))]
        targets: Vec<String>,
        /// the store (default: the first that holds each whole)
        #[arg(long)]
        from: Option<String>,
    },
    /// write stored files out at their pages' paths
    ///
    /// From the first store that holds each whole, checked against its hashes.
    #[command(after_help = "Examples:\n  yajna data get ART-20261022-cx5n2p --only '*.tif'")]
    Get {
        /// ART-… or RUN-… (its stored outputs) IDs, or paths (default: all)
        #[arg(add = crate::complete::by(crate::complete::stored_data))]
        targets: Vec<String>,
        /// the store (default: `local`, then the others by name)
        #[arg(long)]
        from: Option<String>,
        /// only the files of a bundle that match this glob, such as '*.tif' or 'QC/**'
        #[arg(long)]
        only: Option<String>,
    },
    /// remove data from one store, once others hold it
    ///
    /// Refused unless `[data] copies` other stores hold each file whole. What other files still
    /// use stays.
    #[command(after_help = "Examples:\n  yajna data drop ART-20261022-cx5n2p --from lab")]
    Drop {
        /// ART-… or RUN-… (its stored outputs) IDs, or paths
        #[arg(required = true, add = crate::complete::by(crate::complete::stored_data))]
        targets: Vec<String>,
        /// the store to remove them from
        #[arg(long, required = true)]
        from: String,
        /// say what would change, and change nothing
        #[arg(long)]
        dry_run: bool,
    },
    /// delete written-out files that a store holds whole
    ///
    /// Only files that have not changed. `yajna data get` brings them back.
    #[command(after_help = "Examples:\n  yajna data free ART-20261022-cx5n2p")]
    Free {
        /// ART-… or RUN-… (its stored outputs) IDs, or paths
        #[arg(required = true, add = crate::complete::by(crate::complete::stored_data))]
        targets: Vec<String>,
        /// say what would change, and change nothing
        #[arg(long)]
        dry_run: bool,
    },
    /// list files in git that are too large for it
    ///
    /// Larger than `[data] git_max`, 5 MB unless set, each with the command that stores it
    /// instead. Exits 1 when there are any.
    #[command(after_help = "Examples:\n  yajna data check --staged")]
    Check {
        /// only what is staged, for a pre-commit hook
        #[arg(long)]
        staged: bool,
        /// print it as JSON
        #[arg(long)]
        json: bool,
    },
    /// say where each stored file is
    ///
    /// Whether it is here at its path, and which stores hold it.
    #[command(after_help = "Examples:\n  yajna data status")]
    Status {
        /// ART-… or RUN-… (its stored outputs) IDs, or paths (default: all)
        #[arg(add = crate::complete::by(crate::complete::stored_data))]
        targets: Vec<String>,
        /// print it as JSON
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum AgentAction {
    /// close a session, with a closing line in the log
    ///
    /// Sets `outcome` and `finished` on its page. A stale session is dated from its last
    /// activity, any other from now.
    #[command(
        after_help = "Examples:\n  yajna agent finish \"Growth fit done; see [[RUN-20261022-cwx0rf]]\"\n  yajna agent finish --session AGS-20261022-cx7q4r --outcome aborted"
    )]
    Finish {
        /// the session, AGS-… (default: your own, by the harness's session ID)
        #[arg(long)]
        #[arg(add = crate::complete::by(crate::complete::open_sessions))]
        session: Option<String>,
        /// how it ended
        #[arg(long, default_value = "done")]
        #[arg(value_parser = ["done", "failed", "aborted"])]
        outcome: String,
        /// when it ended, like 2026-10-22T12:40+00:00
        #[arg(long)]
        at: Option<String>,
        /// the closing line; none is logged when left out
        text: Vec<String>,
    },
    /// list sessions left open with nothing for 3 days
    Stale {
        /// print it as JSON
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum PhaseAction {
    /// mark a phase as started and open its review
    ///
    /// Before its first change: the page gets `status: active` and the commit before its work.
    /// On a project whose Progress is still a checklist, PRJ-… and words of an item mark the
    /// item.
    #[command(after_help = "Examples:\n  yajna phase start PHS-20261022-cx3m7k")]
    Start {
        /// the phase, PHS-…
        #[arg(add = crate::complete::by(crate::complete::phases_to_start))]
        target: String,
        /// with a project: words of its Progress item
        item: Vec<String>,
        /// the commit before its work, for a phase started late (default: HEAD)
        #[arg(long)]
        at: Option<String>,
    },
    /// mark a phase as finished
    ///
    /// The page gets `status: done` and its last commit, and its line on the project's Progress
    /// is ticked. Items still open are named, not refused.
    #[command(after_help = "Examples:\n  yajna phase done PHS-20261022-cx3m7k")]
    Done {
        /// the phase, PHS-…
        #[arg(add = crate::complete::by(crate::complete::phases_to_finish))]
        phase: Option<String>,
        /// its last commit, also to move the end of a phase closed too early (default: HEAD)
        #[arg(long)]
        at: Option<String>,
    },
    /// name commits as a phase's work
    ///
    /// A commit that changes the phase's page is its work already. Claim the others before you
    /// commit the page.
    #[command(
        after_help = "Examples:\n  yajna phase claim PHS-20261022-cx3m7k\n  yajna phase claim PHS-20261022-cx3m7k 4f1c2ab 9b0c1d2"
    )]
    Claim {
        /// the phase, PHS-…
        #[arg(add = crate::complete::by(crate::complete::phases_to_finish))]
        phase: String,
        /// the commits (default: HEAD)
        commits: Vec<String>,
    },
    /// list a phase's commits, newest first
    ///
    /// Those that changed its page and those it claims, or the range between its start and end
    /// for an older page.
    #[command(after_help = "Examples:\n  yajna phase log PHS-20261022-cx3m7k")]
    Log {
        /// the phase, PHS-…
        #[arg(add = crate::complete::by(crate::complete::phases))]
        phase: String,
        /// print it as JSON
        #[arg(long)]
        json: bool,
    },
    /// turn a project's Progress checklist into phase pages
    ///
    /// Items with the same label before the colon (`Phase 1`, `Phase 1 designed`) become one
    /// phase with a checkbox for each.
    #[command(after_help = "Examples:\n  yajna phase migrate PRJ-0001 --dry-run")]
    Migrate {
        /// the project, PRJ-… (left out in a project notebook)
        #[arg(add = crate::complete::by(crate::complete::projects))]
        project: Option<String>,
        /// show the phases it would make, and change nothing
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum NodeAction {
    /// serve until stopped
    ///
    /// What the launchd agent or the systemd unit runs.
    #[command(after_help = "Examples:\n  yajna node run")]
    Run {
        /// the unix socket (default: serve.sock in yajna's state directory)
        #[arg(long)]
        socket: Option<PathBuf>,
        /// the loopback port; every request to it needs the token `yajna node url` prints
        #[arg(long, default_value_t = crate::node::PORT)]
        port: u16,
        /// the socket only
        #[arg(long)]
        no_port: bool,
        /// a hub to hold a link to, http://<host>:<port>
        #[arg(long, requires = "hub_token_file")]
        hub: Option<String>,
        /// the file with this node's token for the hub
        #[arg(long)]
        hub_token_file: Option<PathBuf>,
        /// reach the hub through this command's stdin and stdout; %h and %p are the hub's host
        /// and port
        #[arg(long, requires = "hub")]
        hub_proxy_command: Option<String>,
    },
    /// print the node's address, with its token
    ///
    /// For a browser on this machine.
    #[command(after_help = "Examples:\n  yajna node url")]
    Url {
        /// the port the node was started with
        #[arg(long, default_value_t = crate::node::PORT)]
        port: u16,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum HubAction {
    /// serve until stopped
    ///
    /// Nodes link to it, and a client reaches a node at /m/<node>/.
    #[command(after_help = "Examples:\n  yajna hub run --listen 127.0.0.1:7465")]
    Run {
        /// the address to listen on
        #[arg(long, default_value = "127.0.0.1:7465")]
        listen: std::net::SocketAddr,
        /// where the tokens are kept (default: hub/ in yajna's state directory)
        #[arg(long)]
        state: Option<PathBuf>,
    },
    /// issue, list and revoke the hub's tokens
    ///
    /// One for each node and each client device. Only their hashes are kept.
    #[command(after_help = "Examples:\n  yajna hub token new node bench1")]
    Token {
        #[command(subcommand)]
        action: HubTokenAction,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum HubTokenAction {
    /// issue a token, printed this once
    #[command(
        after_help = "Examples:\n  yajna hub token new node bench1\n  yajna hub token new client phone --grant 'bench1:mylab:write'"
    )]
    New {
        /// `node` or `client`
        #[arg(value_parser = ["node", "client"])]
        kind: String,
        /// the node's name, or the client device's
        name: String,
        /// what a client may reach: <node>:<notebook>:<read|write>, * for every one; repeatable
        #[arg(long = "grant")]
        grants: Vec<String>,
        /// where the tokens are kept (default: hub/ in yajna's state directory)
        #[arg(long)]
        state: Option<PathBuf>,
    },
    /// list the tokens, with what each may reach
    List {
        /// where the tokens are kept (default: hub/ in yajna's state directory)
        #[arg(long)]
        state: Option<PathBuf>,
        /// print it as JSON
        #[arg(long)]
        json: bool,
    },
    /// end a token at once
    #[command(after_help = "Examples:\n  yajna hub token revoke 3f1a09bc")]
    Revoke {
        /// the token's id, from `yajna hub token list`
        id: String,
        /// where the tokens are kept (default: hub/ in yajna's state directory)
        #[arg(long)]
        state: Option<PathBuf>,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum AdrAction {
    /// list the proposed decision records
    List {
        /// print the list as JSON
        #[arg(long)]
        json: bool,
    },
    /// accept proposed decisions
    ///
    /// The record's status and its row in the index become `accepted`, with you and the date. A
    /// human only.
    #[command(
        after_help = "Examples:\n  yajna adr accept docs/decisions/ADR-0001-fit-in-log-space.md"
    )]
    Accept {
        /// the records' paths, from the notebook's root
        #[arg(required = true)]
        paths: Vec<String>,
    },
    /// reject a proposed decision
    ///
    /// The record's status and its row in the index become `rejected`, with you, the date and the reason. The
    /// record stays, so that it is not proposed again. A human only.
    #[command(
        after_help = "Examples:\n  yajna adr reject docs/decisions/ADR-0001-fit-in-log-space.md \"the noise is not multiplicative\""
    )]
    Reject {
        /// the record's path, from the notebook's root
        path: String,
        /// why not
        #[arg(required = true)]
        why: Vec<String>,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum RunAction {
    /// record what a run ran with
    ///
    /// Its commit, the machine, the variables it needed and the files its result rests on,
    /// hashed. `yajna result` does this by itself.
    #[command(
        after_help = "Examples:\n  yajna run record RUN-20261022-cwx0rf --env DATA=/data/growth --outputs growth.csv"
    )]
    Record {
        /// the run, RUN-…
        #[arg(add = crate::complete::by(crate::complete::runs_to_record))]
        run: Option<String>,
        /// the commit it ran at, or `unknown` (default: HEAD when the page has none)
        #[arg(long)]
        commit: Option<String>,
        /// the machine it ran on (default: this one when the page names none)
        #[arg(long)]
        host: Option<String>,
        /// variables the run needed: NAME takes its value from here, NAME=VALUE gives it
        ///
        /// Data roots and offline flags, for example. A name that looks like a credential is
        /// refused.
        #[arg(long, num_args = 1.., value_name = "NAME[=VALUE]")]
        env: Vec<String>,
        /// files the result rests on, kept with their hashes: in the notebook, or under a
        /// variable given to --env
        #[arg(long, num_args = 1.., value_name = "PATH")]
        outputs: Vec<PathBuf>,
    },
    /// open a shell at the run's commit
    ///
    /// In a worktree in the cache, inside the project's dev shell, with the run's directory as
    /// it is now and the run's variables set.
    #[command(
        after_help = "Examples:\n  yajna run shell RUN-20261022-cwx0rf\n  yajna run shell RUN-20261022-cwx0rf -c 'ls'"
    )]
    Shell {
        /// the run, RUN-…
        #[arg(add = crate::complete::by(crate::complete::runs_with_commit))]
        run: Option<String>,
        /// run this, not an interactive shell
        #[arg(short = 'c', long = "command")]
        command: Option<String>,
        /// take the run's directory with its uncommitted changes, to try a fix
        #[arg(long)]
        working_tree: bool,
        /// on another machine, over ssh, named in .yajna/hosts.toml (given alone: the run's
        /// own)
        ///
        /// The worktree is made there; the machine needs git, tar and Nix, not yajna.
        #[arg(long, num_args = 0..=1, default_missing_value = "", value_name = "HOST")]
        on: Option<String>,
        /// options for ssh to that machine, added to its own in .yajna/hosts.toml: --ssh "-J
        /// bastion -A"
        #[arg(long, value_name = "OPTIONS", allow_hyphen_values = true)]
        ssh: Vec<String>,
    },
    /// remove the worktrees made for runs
    ///
    /// One with changes outside the run's directory is kept unless --force.
    #[command(after_help = "Examples:\n  yajna run clean")]
    Clean {
        /// the run, RUN-… (default: every run's worktree of this notebook)
        #[arg(add = crate::complete::by(crate::complete::runs_with_worktree))]
        run: Option<String>,
        /// also one with changes outside the run's directory
        #[arg(long)]
        force: bool,
        /// the worktrees --on made on that machine
        #[arg(long, value_name = "HOST")]
        on: Option<String>,
        /// options for ssh to that machine, added to its own in .yajna/hosts.toml: --ssh "-J
        /// bastion -A"
        #[arg(long, value_name = "OPTIONS", allow_hyphen_values = true)]
        ssh: Vec<String>,
        /// say what would change, and change nothing
        #[arg(long)]
        dry_run: bool,
    },
    /// show what differs between two runs
    ///
    /// Commit, machine, variables, outputs, metrics, the code between their commits, scripts
    /// and pages.
    #[command(after_help = "Examples:\n  yajna run diff RUN-20261022-cwx0rf RUN-20261023-d1a9p0")]
    Diff {
        /// the first run, RUN-…
        #[arg(add = crate::complete::by(crate::complete::runs))]
        a: Option<String>,
        /// the second run, RUN-…
        #[arg(add = crate::complete::by(crate::complete::runs_beside_first))]
        b: Option<String>,
    },
    /// run a run's script again and compare
    ///
    /// At its commit, into a new run. The outputs' hashes and the metrics give the verdict:
    /// reproduced, differs or failed.
    #[command(
        after_help = "Examples:\n  yajna run reproduce RUN-20261022-cwx0rf --tolerance 0.01"
    )]
    Reproduce {
        /// the run, RUN-…
        #[arg(add = crate::complete::by(crate::complete::runs_to_reproduce))]
        run: Option<String>,
        /// the relative difference a number may have (default: none)
        #[arg(long)]
        tolerance: Option<f64>,
        /// write what the run wrote under $VAR to this directory instead
        ///
        /// Needed for outputs outside the notebook, which are never written over.
        #[arg(long = "out-root", value_name = "VAR=DIR")]
        out_root: Vec<String>,
        /// on another machine, over ssh, named in .yajna/hosts.toml (given alone: the run's
        /// own)
        ///
        /// The new run's page is written here.
        #[arg(long, num_args = 0..=1, default_missing_value = "", value_name = "HOST")]
        on: Option<String>,
        /// options for ssh to that machine, added to its own in .yajna/hosts.toml: --ssh "-J
        /// bastion -A"
        #[arg(long, value_name = "OPTIONS", allow_hyphen_values = true)]
        ssh: Vec<String>,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum ReviewAction {
    /// open a review of a branch, commits, a page or a phase
    ///
    /// A branch's review is written on the branch, in its worktree.
    #[command(
        after_help = "Examples:\n  yajna review open growth/fit\n  yajna review open HEAD~3..HEAD --title \"Growth fit\"\n  yajna review open EXP-20261022-cwr123"
    )]
    Open {
        /// a branch, a range A..B, or an ID
        #[arg(add = crate::complete::by(crate::complete::any))]
        target: String,
        /// the branch a branch's review is against
        #[arg(long, default_value = "main")]
        base: String,
        /// with a project: the phase, by words of its Progress item
        #[arg(long)]
        phase: Option<String>,
        /// only changes under these paths, from the notebook's root
        #[arg(long, num_args = 1..)]
        paths: Vec<String>,
        /// the review's title (default: from what it reviews)
        #[arg(long)]
        #[arg(value_parser = words)]
        title: Option<String>,
        /// the project it belongs to, PRJ-…; a range is then limited to its code and pages
        #[arg(long)]
        #[arg(add = crate::complete::by(crate::complete::projects))]
        project: Option<String>,
        /// the pages it is about, by ID
        #[arg(long, num_args = 1..)]
        #[arg(add = crate::complete::by(crate::complete::any))]
        about: Vec<String>,
    },
    /// name the pages a review is about
    #[command(
        after_help = "Examples:\n  yajna review about REV-20261022-cx1a2b EXP-20261022-cwr123"
    )]
    About {
        /// the review, REV-…
        #[arg(add = crate::complete::by(crate::complete::reviews))]
        review: String,
        /// the pages, by ID
        #[arg(required = true)]
        #[arg(add = crate::complete::by(crate::complete::any))]
        ids: Vec<String>,
    },
    /// list reviews, here and in the other worktrees
    #[command(after_help = "Examples:\n  yajna review list --open")]
    List {
        /// only those not yet approved
        #[arg(long)]
        open: bool,
        /// only reviews of this branch, range or ID
        #[arg(long)]
        target: Option<String>,
        /// print it as JSON
        #[arg(long)]
        json: bool,
    },
    /// move a review to its target's newest commits
    ///
    /// Its threads follow the lines they are on.
    #[command(after_help = "Examples:\n  yajna review update REV-20261022-cx1a2b")]
    Update {
        /// the review, REV-…
        #[arg(add = crate::complete::by(crate::complete::reviews))]
        review: String,
        /// for a range: its new last commit
        #[arg(long, value_name = "COMMIT")]
        to: Option<String>,
    },
    /// show a review's threads, or the changes under review
    #[command(
        after_help = "Examples:\n  yajna review show REV-20261022-cx1a2b\n  yajna review show REV-20261022-cx1a2b --diff"
    )]
    Show {
        /// the review, REV-…
        #[arg(add = crate::complete::by(crate::complete::reviews))]
        review: String,
        /// the changes under review
        #[arg(long)]
        diff: bool,
        /// only what changed since the last update
        #[arg(long, conflicts_with_all = ["diff", "fixes"])]
        round: bool,
        /// each commit that addressed a thread, on its own
        #[arg(long, conflicts_with = "diff")]
        fixes: bool,
        /// the changed files, tab-separated: status, path, and the two commits it is read
        /// between
        #[arg(long, conflicts_with_all = ["diff", "round", "fixes"])]
        files: bool,
        /// print it as JSON
        #[arg(long)]
        json: bool,
    },
    /// start a thread on lines, a heading or the whole review
    #[command(
        after_help = "Examples:\n  yajna review comment REV-20261022-cx1a2b --at fit.py:12-18 \"Why log space?\""
    )]
    Comment {
        /// the review, REV-…
        #[arg(add = crate::complete::by(crate::complete::open_reviews))]
        review: String,
        /// the lines, <path>:<from>[-<to>], or a heading, <path>#<heading> (default: the whole
        /// review)
        #[arg(long)]
        at: Option<String>,
        /// read --at in this commit, not the review's last; `work` for lines not committed yet
        #[arg(long, requires = "at")]
        commit: Option<String>,
        /// what you say
        text: Vec<String>,
    },
    /// answer in a thread
    #[command(
        after_help = "Examples:\n  yajna review reply REV-20261022-cx1a2b T1 \"The residuals are even there\""
    )]
    Reply {
        /// the review, REV-…
        #[arg(add = crate::complete::by(crate::complete::open_reviews))]
        review: String,
        /// the thread, T<n>
        thread: String,
        /// what you say
        text: Vec<String>,
    },
    /// mark a thread as addressed by a commit
    ///
    /// For a branch's review the commit is on the branch.
    #[command(
        after_help = "Examples:\n  yajna review address REV-20261022-cx1a2b T1 --commit 9b0c1d2 \"Fitted in log space\""
    )]
    Address {
        /// the review, REV-…
        #[arg(add = crate::complete::by(crate::complete::open_reviews))]
        review: String,
        /// the thread, T<n>
        thread: String,
        /// the commit that addresses it (default: HEAD)
        #[arg(long)]
        commit: Option<String>,
        /// what changed
        text: Vec<String>,
    },
    /// resolve threads
    ///
    /// A human resolves any; an agent only one it started. With several, all are resolved or
    /// none.
    #[command(
        after_help = "Examples:\n  yajna review resolve REV-20261022-cx1a2b T1 T2 \"Both hold\""
    )]
    Resolve {
        /// the review, REV-…
        #[arg(add = crate::complete::by(crate::complete::open_reviews))]
        review: String,
        /// the thread, T<n>
        thread: String,
        /// more threads, then what you say (in quotes when it begins with a T<n>)
        text: Vec<String>,
    },
    /// reopen an addressed or resolved thread
    #[command(
        after_help = "Examples:\n  yajna review reopen REV-20261022-cx1a2b T1 \"Still off at 42C\""
    )]
    Reopen {
        /// the review, REV-…
        #[arg(add = crate::complete::by(crate::complete::open_reviews))]
        review: String,
        /// the thread, T<n>
        thread: String,
        /// what you say
        text: Vec<String>,
    },
    /// approve reviews whose threads are settled
    ///
    /// A human only. It approves the pages waiting for approval that the review covers: its
    /// target, what it is about, and what its diff changes. With several, all are approved or
    /// none.
    #[command(after_help = "Examples:\n  yajna review approve REV-20261022-cx1a2b")]
    Approve {
        /// the review, REV-…
        #[arg(add = crate::complete::by(crate::complete::open_reviews))]
        review: String,
        /// more reviews, then what you say
        text: Vec<String>,
    },
    /// ask for changes before a review can be approved
    #[command(
        after_help = "Examples:\n  yajna review request-changes REV-20261022-cx1a2b \"Plot the residuals\""
    )]
    RequestChanges {
        /// the review, REV-…
        #[arg(add = crate::complete::by(crate::complete::open_reviews))]
        review: String,
        /// what should change
        text: Vec<String>,
    },
    /// merge an approved branch into the one checked out here
    ///
    /// With a merge commit, once the branch passes `yajna validate --against` it, and nothing changed on
    /// it since it was approved. A human only.
    #[command(after_help = "Examples:\n  yajna review merge REV-20261022-cx1a2b")]
    Merge {
        /// the review, REV-…
        #[arg(add = crate::complete::by(crate::complete::open_reviews))]
        review: String,
        /// although it is not approved, changed since, or threads are open; the page says so
        #[arg(long)]
        force: bool,
        /// say what would change, and change nothing
        #[arg(long)]
        dry_run: bool,
    },
    /// list the threads you owe an answer, oldest first
    ///
    /// On reviews of the branch you are on, and on this checkout's other reviews.
    Todo {
        /// print it as JSON
        #[arg(long)]
        json: bool,
    },
    /// say what a review is: the overview its reader starts from
    ///
    /// What changed and why, what to look at first, what was checked and what is left. It stands at the top of the
    /// review's Summary, for what an overview said before. Markdown, from the arguments or from stdin with `-`.
    #[command(
        after_help = "Examples:\n  yajna review overview REV-20261022-cx1a2b \"The fit takes the steepest window; read fit.py first\"\n  yajna review overview REV-20261022-cx1a2b - < overview.md"
    )]
    Overview {
        /// the review, REV-…
        #[arg(add = crate::complete::by(crate::complete::open_reviews))]
        review: String,
        /// the overview, or - to read it from stdin
        #[arg(required = true)]
        text: Vec<String>,
    },
    /// record an agent's reading of a review before the human's
    ///
    /// By an agent other than the author: the threads it raised, those it settled, and what is
    /// left for the human.
    #[command(
        after_help = "Examples:\n  yajna review pre-review REV-20261022-cx1a2b \"Read the fit; the plots are yours\" --author agent:claude-reviewer"
    )]
    PreReview {
        /// the review, REV-…
        #[arg(add = crate::complete::by(crate::complete::open_reviews))]
        review: String,
        /// what it read, and what it thinks of the work
        text: Vec<String>,
    },
    /// list what waits for the human
    ///
    /// In the order it unblocks work: branches to merge, reviews that approve pages, reviews
    /// only to read, and pages that no open review covers.
    Inbox {
        /// print the list as JSON
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum LearnAction {
    /// make a lesson of what you want to understand
    ///
    /// Its page is printed last. Where ~/.config/yajna/learn.toml names what starts a teacher, one is started;
    /// else the lesson waits until an agent's session teaches it.
    #[command(
        after_help = "Examples:\n  yajna learn start \"Why is growth fitted in log space?\" --about code/growth/fit.py"
    )]
    Start {
        /// what you want to understand, in your words
        #[arg(required = true)]
        goal: Vec<String>,
        /// the pages, by ID, and the files or directories, from the notebook's root, it is about
        #[arg(long, num_args = 1.., value_name = "ID|PATH")]
        #[arg(add = crate::complete::by(crate::complete::any))]
        about: Vec<String>,
    },
    /// the learner: go off on a tangent of a lesson
    ///
    /// It is a lesson of its own, with a teacher of its own who knows the lesson so far; the lesson goes on beside
    /// it. Its page is printed last.
    #[command(
        after_help = "Examples:\n  yajna learn tangent LSN-20261022-cz4k2m --on 16 \"What happens when two processes write?\""
    )]
    Tangent {
        /// the lesson, LSN-…
        #[arg(add = crate::complete::by(crate::complete::open_lessons))]
        lesson: String,
        /// what you want to ask
        #[arg(required = true)]
        question: Vec<String>,
        /// the number of the block it is about, 16 for B16
        #[arg(long, value_name = "N")]
        on: u64,
    },
    /// the teacher: put a tangent on the plan of the lesson it went off from
    ///
    /// For one that grew into something the lesson should know. The fields are one JSON object on stdin: label,
    /// what the map calls it, and text, what came of it. The lesson's teacher is told with the learner's next
    /// answer.
    #[command(
        after_help = "Examples:\n  echo '{\"label\": \"Two writers\", \"text\": \"…\"}' | yajna learn link LSN-20261022-cz4k2m"
    )]
    Link {
        /// the tangent, LSN-…
        #[arg(add = crate::complete::by(crate::complete::open_lessons))]
        lesson: String,
        /// read the fields from this file, not from stdin
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// the teacher: take a lesson on in this session
    ///
    /// Writes the session on the lesson's page and prints what `yajna learn brief` does.
    #[command(after_help = "Examples:\n  yajna learn teach LSN-20261022-cz4k2m")]
    Teach {
        /// the lesson, LSN-…
        #[arg(add = crate::complete::by(crate::complete::open_lessons))]
        lesson: String,
    },
    /// the teacher: how to teach at this stage, and where the lesson stands
    #[command(after_help = "Examples:\n  yajna learn brief LSN-20261022-cz4k2m")]
    Brief {
        /// the lesson, LSN-…
        #[arg(add = crate::complete::by(crate::complete::open_lessons))]
        lesson: String,
    },
    /// the teacher: say, show, ask or record one thing
    ///
    /// The block's fields are one JSON object on stdin. A block that breaks the lesson's order is refused, with
    /// what to do instead.
    #[command(
        after_help = "Examples:\n  echo '{\"text\": \"…\", \"node\": \"fit\"}' | yajna learn post LSN-20261022-cz4k2m say"
    )]
    Post {
        /// the lesson, LSN-…
        #[arg(add = crate::complete::by(crate::complete::open_lessons))]
        lesson: String,
        #[arg(help = format!("the kind of block: {}", crate::learn::blocks::names(crate::learn::blocks::Side::Teacher)))]
        kind: String,
        /// read the block from this file, not from stdin
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// the teacher: wait for what the learner sends
    ///
    /// Prints what they sent since it last did, at once when there is some. When the time is up they are away.
    #[command(after_help = "Examples:\n  yajna learn wait LSN-20261022-cz4k2m")]
    Wait {
        /// the lesson, LSN-…
        #[arg(add = crate::complete::by(crate::complete::open_lessons))]
        lesson: String,
        /// how long to wait, in seconds (default: `wait` in ~/.config/yajna/learn.toml, else 540)
        #[arg(long)]
        timeout: Option<u64>,
    },
    /// the learner: answer the open question, or ask one
    ///
    /// The fields are one JSON object on stdin: pick (an option's number), text, thinking, confidence (0 to
    /// 100) or dont_know; agree for a plan. An agent cannot run it.
    #[command(
        after_help = "Examples:\n  echo '{\"pick\": 2, \"thinking\": \"…\"}' | yajna learn answer LSN-20261022-cz4k2m\n  echo '{\"text\": \"slower\"}' | yajna learn answer LSN-20261022-cz4k2m note"
    )]
    Answer {
        /// the lesson, LSN-…
        #[arg(add = crate::complete::by(crate::complete::open_lessons))]
        lesson: String,
        /// answer; side, a question about a block (on, text); or note (text)
        #[arg(default_value = "answer")]
        kind: String,
    },
    /// the learner: give a lesson up
    #[command(after_help = "Examples:\n  yajna learn abandon LSN-20261022-cz4k2m")]
    Abandon {
        /// the lesson, LSN-…
        #[arg(add = crate::complete::by(crate::complete::open_lessons))]
        lesson: String,
        /// why, if you want to say
        text: Vec<String>,
    },
    /// show a lesson as the learner has seen it
    #[command(after_help = "Examples:\n  yajna learn show LSN-20261022-cz4k2m")]
    Show {
        /// the lesson, LSN-…
        #[arg(add = crate::complete::by(crate::complete::lessons))]
        lesson: String,
        /// print it as JSON
        #[arg(long)]
        json: bool,
    },
    /// list lessons, those that wait for you first
    #[command(after_help = "Examples:\n  yajna learn list --open")]
    List {
        /// only those not over
        #[arg(long)]
        open: bool,
        /// print it as JSON
        #[arg(long)]
        json: bool,
    },
    /// say whether a teacher can be started from here, and why not
    ///
    /// What starts one is named in ~/.config/yajna/learn.toml. Exits 1 when something stands in the way.
    #[command(after_help = "Examples:\n  yajna learn doctor")]
    Doctor,
    /// print how a teacher is told to teach
    ///
    /// A file of the same name in notes/lessons/method/ replaces a part, an empty one takes it out, and one with a
    /// name of its own is added to every stage.
    #[command(
        after_help = "Examples:\n  yajna learn method --stage teaching\n  yajna learn method --sources"
    )]
    Method {
        /// only that of one stage
        #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(crate::learn::method::stages()))]
        stage: Option<String>,
        /// the parts and which file each is from
        #[arg(long)]
        sources: bool,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum TodoAction {
    /// tick a todo
    ///
    /// By its number in the last `yajna tasks`, or by words in it.
    #[command(after_help = "Examples:\n  yajna todo done 3\n  yajna todo done order plates")]
    Done {
        /// its number, or words in it (default: choose from a list)
        #[arg(add = crate::complete::by(crate::complete::open_todos))]
        what: Vec<String>,
        /// another notebook, by name, or a project in it: <notebook>[/<PRJ-… or slug>]
        /// (default: this one, else `default` in the user config)
        #[arg(long = "in", value_name = "TARGET")]
        #[arg(add = crate::complete::by(crate::complete::notebooks))]
        target: Option<String>,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum ReposAction {
    /// drop a notebook yajna remembered
    ///
    /// Its files stay. One pinned in the user config stays listed.
    #[command(after_help = "Examples:\n  yajna repos forget oldlab")]
    Forget {
        /// the notebook's name in the list
        #[arg(add = crate::complete::by(crate::complete::notebooks))]
        name: String,
    },
    /// choose which checkout of a notebook is used
    ///
    /// For a notebook with several clones on this machine, or one whose default branch is checked out nowhere. What
    /// is written from elsewhere goes to this directory, whatever branch it is on.
    #[command(after_help = "Examples:\n  yajna repos use ~/work/mylab")]
    Use {
        /// the checkout
        path: PathBuf,
    },
    /// forget the notebooks that are not where they were
    #[command(after_help = "Examples:\n  yajna repos prune")]
    Prune,
}

#[derive(Subcommand, Debug, Clone)]
pub enum InitShape {
    /// create a lab, for many projects
    #[command(after_help = "Examples:\n  yajna init lab mylab --author ada")]
    Lab {
        /// the directory to create it in (default: this one)
        path: Option<PathBuf>,
        /// the notebook's name in links from others (default: the directory's)
        #[arg(long)]
        namespace: Option<String>,
        /// your handle on the pages you write (default: your login name)
        #[arg(long)]
        author: Option<String>,
    },
    /// create a project notebook inside a code repo
    #[command(after_help = "Examples:\n  yajna init project \"Growth model\"")]
    Project {
        /// the project's title, or its PRJ-… in the lab --from names
        #[arg(value_parser = words)]
        name: String,
        /// a lab to copy the project's pages from
        #[arg(long)]
        from: Option<PathBuf>,
        /// the notebook's name in links from others (default: the directory's)
        #[arg(long)]
        namespace: Option<String>,
        /// your handle on the pages you write (default: the lab's with --from, else your login
        /// name)
        #[arg(long)]
        author: Option<String>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::{Arg, Command};

    /// Every command below `c` that a reader sees, with its path.
    fn commands(c: &Command, path: &str, out: &mut Vec<(String, Command)>) {
        for sub in c.get_subcommands() {
            if sub.is_hide_set() || sub.get_name() == "help" {
                continue;
            }
            let path = format!("{path} {}", sub.get_name());
            out.push((path.clone(), sub.clone()));
            commands(sub, &path, out);
        }
    }

    fn all() -> Vec<(String, Command)> {
        let mut root = command();
        root.build();
        let mut out = Vec::new();
        commands(&root, "yajna", &mut out);
        assert!(out.len() > 80, "{}", out.len());
        out
    }

    fn text(s: Option<&clap::builder::StyledStr>) -> String {
        s.map(|s| s.to_string()).unwrap_or_default()
    }

    /// `docs/style.md`: a line of at most 72 characters that says what the command does.
    #[test]
    fn every_command_has_one_short_line_and_every_argument_its_help() {
        let mut wrong = Vec::new();
        for (path, c) in all() {
            let about = text(c.get_about());
            let first = about.chars().next().unwrap_or('X');
            if about.chars().count() > 72 || !first.is_lowercase() || about.ends_with('.') {
                wrong.push(format!("{path}: {about:?}"));
            }
            for a in c.get_arguments().filter(|a| !a.is_hide_set()) {
                if text(a.get_help()).is_empty() {
                    wrong.push(format!("{path}: no help for {}", a.get_id()));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// What help says can be followed by a reader who has only the binary, and it uses the
    /// words of `docs/style.md`.
    #[test]
    fn help_sends_nobody_where_they_cannot_go() {
        let banned = regex::Regex::new(
            r"ADR-\d|docs/[a-z-]+\.md|(?i)\b(vault|entity|entities|sign off|signs? it)\b|\(s\)",
        )
        .unwrap();
        let mut wrong = Vec::new();
        for (path, c) in all() {
            let mut said = vec![
                text(c.get_about()),
                text(c.get_long_about()),
                text(c.get_after_help()),
            ];
            let args = |a: &Arg| format!("{} {}", text(a.get_help()), text(a.get_long_help()));
            said.extend(c.get_arguments().map(args));
            for s in said {
                // a record's own path is what `adr accept` takes
                if let Some(m) =
                    banned.find(&s.replace("docs/decisions/ADR-0001-fit-in-log-space.md", ""))
                {
                    wrong.push(format!("{path}: {:?} in {s:?}", m.as_str()));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn every_command_is_in_one_group() {
        let root = command();
        let mut real: Vec<&str> = root
            .get_subcommands()
            .filter(|c| !c.is_hide_set())
            .map(|c| c.get_name())
            .collect();
        let mut grouped: Vec<&str> = GROUPS.iter().flat_map(|(_, c)| c.iter().copied()).collect();
        real.sort_unstable();
        grouped.sort_unstable();
        assert_eq!(grouped, real);
    }

    /// ADR-0058: what lists or shows has `--json`, what renames, moves or deletes `--dry-run`.
    #[test]
    fn the_shared_flags_are_where_they_belong() {
        let json = [
            "tasks",
            "repos",
            "show",
            "timeline",
            "tree",
            "runs",
            "validate",
            "checkrefs",
            "review list",
            "review show",
            "review todo",
            "review inbox",
            "agent stale",
            "adr list",
            "phase log",
            "data status",
            "data check",
            "hub token list",
            "learn show",
            "learn list",
        ];
        let dry_run = [
            "adopt",
            "export",
            "sync",
            "import benchling",
            "migrate-lines",
            "migrate-ids",
            "phase migrate",
            "renumber",
            "graduate",
            "data drop",
            "data free",
            "run clean",
            "review merge",
        ];
        let all = all();
        for (flag, names) in [("json", &json[..]), ("dry-run", &dry_run[..])] {
            let have: Vec<&str> = all
                .iter()
                .filter(|(_, c)| c.get_arguments().any(|a| a.get_long() == Some(flag)))
                .map(|(path, _)| path.strip_prefix("yajna ").unwrap())
                .collect();
            for name in names {
                assert!(have.contains(name), "yajna {name} has no --{flag}");
            }
            assert_eq!(have.len(), names.len(), "--{flag}: {have:?}");
        }
    }

    #[test]
    fn global_options_before_a_subcommand_of_todo_go_first() {
        let read = |l: &str| {
            let words = shlex::split(l).unwrap().into_iter().map(OsString::from);
            let read = global_first(words.collect());
            read.join(std::ffi::OsStr::new(" ")).into_string().unwrap()
        };
        assert_eq!(
            read("yajna todo --author ada done 3"),
            "yajna --author ada todo done 3"
        );
        assert_eq!(
            read("yajna sync --root=/x login"),
            "yajna --root=/x sync login"
        );
        // what comes after the words is left where it is, as is another command's
        for same in [
            "yajna todo buy --author ada",
            "yajna init lab --author ada",
            "yajna",
        ] {
            assert_eq!(read(same), same);
        }
    }

    /// An example is a command line that parses.
    #[test]
    fn every_example_parses() {
        let mut seen = 0;
        for (path, c) in all() {
            let after = text(c.get_after_help());
            for line in after.lines().filter_map(|l| l.strip_prefix("  ")) {
                let line = line.rsplit(" | ").next().unwrap();
                let words = shlex::split(line).unwrap();
                assert!(line.starts_with(&path), "{path}: {line}");
                if let Err(e) = command().try_get_matches_from(words) {
                    panic!("{line}: {e}");
                }
                seen += 1;
            }
        }
        assert!(seen > 80, "{seen}");
    }

    #[test]
    fn no_line_of_help_is_wider_than_100_columns() {
        let mut root = command().term_width(100);
        let mut wide: Vec<String> = Vec::new();
        for l in root.render_long_help().to_string().lines() {
            if l.chars().count() > 100 {
                wide.push(l.to_string());
            }
        }
        assert!(wide.is_empty(), "{wide:?}");
    }
}
