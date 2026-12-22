//! Command-line definition (clap). The menu re-parses typed lines through the same tree.

use std::path::PathBuf;

use clap::{Parser, Subcommand};
use clap_complete::ArgValueCandidates;

#[derive(Parser, Debug)]
#[command(
    name = "yajna",
    version,
    about = "yajna: create, check and query a markdown lab notebook. Run it without a command for an interactive menu.",
    disable_help_subcommand = true
)]
pub struct Cli {
    /// repo root (default: nearest yajna.toml upwards)
    #[arg(long, global = true)]
    pub root: Option<PathBuf>,
    #[command(subcommand)]
    pub cmd: Option<Cmd>,
}

#[derive(Subcommand, Debug, Clone)]
#[allow(clippy::enum_variant_names)] // `ResultCmd`: `Result` would shadow the std type
pub enum Cmd {
    /// the command tree and the page types as JSON, for this repo's own checks
    #[command(name = "__tree", hide = true)]
    CommandTree,
    /// create a repo of either shape: a lab, or one project inside a code repo
    Init {
        #[command(subcommand)]
        shape: InitShape,
    },
    /// create a page from its template and allocate an ID
    New {
        #[arg(value_name = "TYPE", help = format!("{}; omit for an interactive prompt", crate::vault::new_types().join(", ")))]
        etype: Option<String>,
        /// the page's title; a run needs none, an agent session defaults to "Agent session"
        title: Option<String>,
        /// PRJ-xxxx the page belongs to: required for experiments, runs, analyses and
        /// artifacts (implied in a project repo), optional for builds and docs
        #[arg(long)]
        #[arg(add = ArgValueCandidates::new(crate::complete::projects))]
        project: Option<String>,
        /// EXP-xxxx the run belongs to; implies --project
        #[arg(long)]
        #[arg(add = ArgValueCandidates::new(crate::complete::experiments))]
        experiment: Option<String>,
        /// run: bench (default), compute, assembly, calibration. material: reagent (default),
        /// strain, plasmid, cell_line, stock, library, antibody, dataset, model, checkpoint,
        /// part, other. protocol: bench (default), assembly, compute. doc: note (default),
        /// meeting, proposal, report, admin, logistics. Projects have no kind; see --code
        #[arg(long)]
        kind: Option<String>,
        /// project: a code project, with code/<slug>/ scaffolded (flake, README, design docs)
        /// and the code template for the page
        #[arg(long)]
        code: bool,
        /// doc: the directory to create it in, relative to the repo root (default notes/docs;
        /// asked for when interactive). A directory outside the vault is registered under
        /// [docs] in yajna.toml
        #[arg(long)]
        dir: Option<String>,
        /// author handle (default: $YAJNA_AUTHOR, else .yajna/author, else yajna.toml); agents pass agent:<name>
        #[arg(long)]
        author: Option<String>,
        /// run: the executable that re-creates it, relative to the repo root; a stub is
        /// written there when the file does not exist
        #[arg(long)]
        script: Option<String>,
    },
    /// make an existing markdown file a page: the type's frontmatter on top, its body kept,
    /// the file renamed to start with its new ID (a doc stays in its directory, other types
    /// move to where they live)
    Adopt {
        /// the markdown file, inside this repo
        file: PathBuf,
        /// page type: doc, experiment, analysis, artifact, run, protocol, material,
        /// equipment, build or project
        #[arg(long = "type", value_name = "TYPE", default_value = "doc")]
        etype: String,
        /// the title (default: the file's own title, else its first heading, else its name)
        #[arg(long)]
        title: Option<String>,
        /// the kind, as for `yajna new`
        #[arg(long)]
        kind: Option<String>,
        /// PRJ-xxxx the page belongs to, as for `yajna new`
        #[arg(long)]
        #[arg(add = ArgValueCandidates::new(crate::complete::projects))]
        project: Option<String>,
        /// EXP-xxxx, for a run
        #[arg(long)]
        #[arg(add = ArgValueCandidates::new(crate::complete::experiments))]
        experiment: Option<String>,
        /// author handle (default: $YAJNA_AUTHOR, else .yajna/author, else yajna.toml)
        #[arg(long)]
        author: Option<String>,
        /// say what would happen and stop
        #[arg(long)]
        dry_run: bool,
    },
    /// append a timestamped line to today's log, here or in any notebook on the machine
    Log {
        /// the entry; read from stdin when empty
        text: Vec<String>,
        /// the notebook: a repo by namespace, a project as <repo>/<PRJ-xxxx or slug>, or a
        /// project of this repo (default: this repo, else `default` in the user config)
        #[arg(long = "in", value_name = "TARGET")]
        target: Option<String>,
        /// choose the notebook from a list
        #[arg(long, conflicts_with = "target")]
        pick: bool,
        /// write the entries in $VISUAL/$EDITOR, one per paragraph
        #[arg(short = 'e', long)]
        edit: bool,
        /// YYYY-MM-DD (default today)
        #[arg(long)]
        date: Option<String>,
        /// HH:MM (default now)
        #[arg(long)]
        time: Option<String>,
        /// author handle (default: $YAJNA_AUTHOR, else .yajna/author, else yajna.toml)
        #[arg(long)]
        author: Option<String>,
    },
    /// turn a ===RESULT=== JSON line into a RUN page and a results.tsv row
    #[command(name = "result")]
    ResultCmd {
        /// EXP-xxxx the run belongs to
        #[arg(long)]
        #[arg(add = ArgValueCandidates::new(crate::complete::experiments))]
        experiment: String,
        /// output file to scan (default stdin)
        file: Option<PathBuf>,
        /// run kind: compute, bench, assembly or calibration
        #[arg(long, default_value = "compute")]
        kind: String,
        /// author handle (default: $YAJNA_AUTHOR, else .yajna/author, else yajna.toml)
        #[arg(long)]
        author: Option<String>,
        /// free text for the run page
        #[arg(long)]
        note: Option<String>,
        /// the executable that re-created this run, relative to the repo root
        #[arg(long)]
        script: Option<String>,
        /// variables the run depended on (data roots, offline flags), recorded as `env`:
        /// NAME takes its value from this environment, NAME=VALUE gives it; names that look
        /// like credentials are refused
        #[arg(long, num_args = 1.., value_name = "NAME[=VALUE]")]
        env: Vec<String>,
        /// files the result rests on, recorded with their sha256 as `outputs`: inside the
        /// repo, or under the value of a variable given to --env
        #[arg(long, num_args = 1.., value_name = "PATH")]
        outputs: Vec<PathBuf>,
    },
    /// work with compute runs: record what they ran with, open one at its commit, compare two,
    /// run one again (docs/reproduce.md)
    Run {
        #[command(subcommand)]
        action: RunAction,
    },
    /// list open checkboxes across the vault, numbered for `yajna todo done`; overdue first,
    /// then by priority (p:1-3) and due date (due:YYYY-MM-DD)
    Tasks {
        /// include completed tasks
        #[arg(long)]
        done: bool,
        /// one notebook or project, as for `yajna log --in`
        #[arg(long = "in", value_name = "TARGET")]
        target: Option<String>,
        /// every notebook in the user registry (`yajna repos`)
        #[arg(long, conflicts_with = "target")]
        all: bool,
    },
    /// add a loose todo to a notebook's tasks.md, here or anywhere on the machine
    #[command(args_conflicts_with_subcommands = true)]
    Todo {
        #[command(subcommand)]
        action: Option<TodoAction>,
        /// the todo
        text: Vec<String>,
        /// the notebook, as for `yajna log --in`
        #[arg(long = "in", value_name = "TARGET")]
        target: Option<String>,
        /// choose the notebook from a list
        #[arg(long, conflicts_with = "target")]
        pick: bool,
        /// write the todos in $VISUAL/$EDITOR, one per paragraph
        #[arg(short = 'e', long)]
        edit: bool,
        /// due date: YYYY-MM-DD, today, tomorrow, a weekday, +3d, +2w
        #[arg(long)]
        due: Option<String>,
        /// priority, 1 (highest) to 3
        #[arg(short = 'p', long, value_parser = clap::value_parser!(u8).range(1..=3))]
        priority: Option<u8>,
    },
    /// the labs and projects this machine knows: ~/.config/yajna/config.toml, and every
    /// repo yajna has run in
    Repos {
        #[command(subcommand)]
        action: Option<ReposAction>,
    },
    /// show a reference by citation key; --note creates its reading note
    Ref {
        /// the citation key, as cited with @key
        key: String,
        /// create the reading note, notes/references/<key>.md
        #[arg(long)]
        note: bool,
    },
    /// check that cited references are real: each entry's DOI resolved at doi.org, or its
    /// title searched on Crossref, and compared with what the entry says; exits 1 when one
    /// does not match (network)
    Checkrefs {
        /// pages or directories whose citations to check, or one .bib to check whole
        /// (default: every page of the notebook)
        targets: Vec<PathBuf>,
        /// title similarity, 0 to 1, below which an entry fails
        #[arg(long, default_value_t = crate::checkrefs::THRESHOLD)]
        threshold: f64,
        /// with a .bib target: rewrite each entry that checks out from its DOI's bibtex,
        /// keeping its key
        #[arg(long)]
        update: bool,
        /// the report as JSON on stdout
        #[arg(long)]
        json: bool,
        /// an address for Crossref's polite pool, sent with each request
        #[arg(long)]
        mailto: Option<String>,
    },
    /// check every page against the schemas, IDs and links
    Validate {
        /// also check this branch against another (e.g. main): a curated ID created on both
        /// sides since they diverged is a collision
        #[arg(long, value_name = "REF")]
        against: Option<String>,
        /// check the conventions (session pages, runs, approvals, ...) only for pages
        /// created and logs dated on or after this day, for a notebook still being
        /// backfilled; the form of every page is checked regardless
        #[arg(long, value_name = "YYYY-MM-DD")]
        since: Option<String>,
    },
    /// a dated, read-only bundle of pages for an institutional ELN (ADR-0010); by default
    /// every page changed since the last export recorded in notes/exports.tsv
    Export {
        /// export these IDs only
        #[arg(add = ArgValueCandidates::new(crate::complete::any))]
        ids: Vec<String>,
        /// export every page
        #[arg(long)]
        all: bool,
        /// export pages changed since this commit instead of since the last export
        #[arg(long, value_name = "REV")]
        since: Option<String>,
        /// directory to write the bundle into (default: <cache>/exports)
        #[arg(long)]
        out: Option<PathBuf>,
        /// list what would be exported and stop
        #[arg(long)]
        dry_run: bool,
        /// export even with uncommitted changes in the notebook (marked dirty in the manifest)
        #[arg(long)]
        allow_dirty: bool,
    },
    /// one-off import of files exported from another tool, written as ordinary pages
    Import {
        #[command(subcommand)]
        source: ImportSource,
    },
    /// publish pages marked `sync: {provider: gdoc, mode: publish|mirror}` to Google Docs and
    /// pull their comments back under `## Review` (ADR-0011); `sync pull` brings edits made
    /// in mirror docs back
    #[command(args_conflicts_with_subcommands = true)]
    Sync {
        #[command(subcommand)]
        action: Option<SyncAction>,
        /// only these IDs
        #[arg(add = ArgValueCandidates::new(crate::complete::any))]
        ids: Vec<String>,
        /// say what would happen, offline
        #[arg(long)]
        dry_run: bool,
        /// publish without pulling comments
        #[arg(long)]
        no_comments: bool,
        /// publish mirror pages even when their doc has edits not pulled yet, discarding them
        #[arg(long)]
        overwrite: bool,
    },
    /// move the line a project page gives each experiment, and an experiment page each run,
    /// into the page's own `asks:` and `found:` (ADR-0056); a change to review and commit
    #[command(name = "migrate-lines")]
    MigrateLines {
        /// list what would move and stop
        #[arg(long)]
        dry_run: bool,
    },
    /// give counter-ID experiments and analyses date IDs, and older date IDs the time-sortable
    /// suffix; every reference follows and each page keeps its old ID (ADR-0022)
    #[command(name = "migrate-ids")]
    MigrateIds {
        /// list the new IDs and stop
        #[arg(long)]
        dry_run: bool,
    },
    /// give a page with a counter ID (PRJ, PRO, MAT, EQP, BLD) a new number and rewrite every
    /// reference (resolves a branch collision)
    Renumber {
        /// the ID to replace, e.g. PRJ-0004
        #[arg(add = ArgValueCandidates::new(crate::complete::any))]
        old: String,
        /// the new ID (default: the next free one from the counter)
        new: Option<String>,
    },
    /// start a branch <project-slug>/<topic> in its own git worktree with its own agent author
    Worktree {
        /// PRJ-xxxx the work belongs to
        #[arg(add = ArgValueCandidates::new(crate::complete::projects))]
        project: String,
        /// what the branch is for, a few words
        topic: String,
        /// the agent that will work there; the author becomes agent:<agent>-<slug>-<topic>
        #[arg(long, default_value = "claude")]
        agent: String,
        /// the branch to start from
        #[arg(long, default_value = "main")]
        from: String,
        /// where to put the worktree (default: <container>/<branch> in a bare-repo layout,
        /// else <repo>-<slug>-<topic> beside the repo; in a project repo <container>/<topic>
        /// and <repo>-<topic>)
        #[arg(long)]
        path: Option<PathBuf>,
    },
    /// review a branch, a commit range, a page, a run, an experiment or a project phase in
    /// the notebook: REV pages with threads anchored to lines (ADR-0030)
    Review {
        #[command(subcommand)]
        action: ReviewAction,
    },
    /// sign curated pages off by hand: `review: pending` becomes `review: approved` with
    /// an approval record (a human only; `yajna review approve` does this for the pages a
    /// review covers)
    Approve {
        #[arg(required = true)]
        #[arg(add = ArgValueCandidates::new(crate::complete::any))]
        ids: Vec<String>,
        #[arg(long)]
        author: Option<String>,
    },
    /// this machine's node (ADR-0049): every registered notebook, always on, on the owner's
    /// unix socket and a loopback port, with a home page across them
    Node {
        #[command(subcommand)]
        action: NodeAction,
    },
    /// the hub (ADR-0049): every machine's notebooks, through the link each node holds to it
    Hub {
        #[command(subcommand)]
        action: HubAction,
    },
    /// decision records an agent proposed (`Status: proposed` in docs/decisions/, and in
    /// each code project's), and accepting them
    Adr {
        #[command(subcommand)]
        action: AdrAction,
    },
    /// agent sessions (ADR-0057): close one, list the stale ones
    Agent {
        #[command(subcommand)]
        action: AgentAction,
    },
    /// a project's phases: PHS pages, each listed on one line of the project's Progress
    Phase {
        #[command(subcommand)]
        action: PhaseAction,
    },
    /// large files in Xet-format stores, named by ART pages (docs/data.md, ADR-0035)
    Data {
        #[command(subcommand)]
        action: DataAction,
    },
    /// rebuild the SQLite index (a cache outside the repo; queries rebuild it when stale)
    Index,
    /// one entity: frontmatter, links out, links in, log mentions
    Show {
        /// any page's ID
        #[arg(add = ArgValueCandidates::new(crate::complete::any))]
        id: Option<String>,
    },
    /// everything that happened to an entity, in date order: log mentions, pages that link it, runs
    Timeline {
        /// any page's ID, such as a material's
        #[arg(add = ArgValueCandidates::new(crate::complete::any))]
        id: Option<String>,
    },
    /// a project's experiments by theme with status, outcome, runs and influence
    Tree {
        /// PRJ-xxxx; omitted in a project repo
        #[arg(add = ArgValueCandidates::new(crate::complete::projects))]
        project: Option<String>,
    },
    /// an experiment's runs with their metrics from results.tsv
    Runs {
        /// EXP-xxxx
        #[arg(add = ArgValueCandidates::new(crate::complete::experiments))]
        experiment: String,
        /// metric to sort by (ascending; --desc for descending)
        #[arg(long)]
        by: Option<String>,
        /// sort descending
        #[arg(long)]
        desc: bool,
    },
    /// write the agent skill (how to use yajna and its conventions) into .claude/skills/yajna/
    Skill {
        /// print it instead of writing it
        #[arg(long)]
        print: bool,
    },
    /// render the static site from the index; --serve is `yajna serve`
    Site {
        /// output directory (default: <cache>/<hash of the repo path>.site, beside the index)
        #[arg(long)]
        out: Option<PathBuf>,
        /// serve the site over HTTP, re-rendering when a page changes (as `yajna serve`)
        #[arg(long)]
        serve: bool,
        /// port for --serve (0 picks a free one)
        #[arg(long, default_value_t = 8765)]
        port: u16,
        /// with --serve: open the browser
        #[arg(long)]
        open: bool,
    },
    /// serve the site on 127.0.0.1, re-rendered whenever a page changes (ADR-0027)
    Serve {
        /// where the rendered site goes (default: <cache>/<hash of the repo path>.site)
        #[arg(long)]
        out: Option<PathBuf>,
        /// port (0 picks a free one)
        #[arg(long, default_value_t = 8765)]
        port: u16,
        /// open the browser, at the writable files viewer with --review
        #[arg(long)]
        open: bool,
        /// also answer requests addressed to this host name, e.g. the name `tailscale serve`
        /// forwards for; repeatable
        #[arg(long = "host", value_name = "NAME")]
        hosts: Vec<String>,
        /// let the files viewer write to reviews: prints a URL carrying a one-time token
        #[arg(long)]
        review: bool,
        /// serve every notebook in the registry on this unix socket instead, each under
        /// /n/<namespace>/, for this user only (ADR-0036); runs outside any notebook
        #[arg(long, value_name = "PATH", conflicts_with_all = ["out", "port", "open", "hosts", "review"])]
        socket: Option<PathBuf>,
    },
    /// move a code-bearing project into its own repo, notebook included (ADR-0018)
    Graduate {
        /// PRJ-xxxx of the project
        #[arg(add = ArgValueCandidates::new(crate::complete::projects))]
        project: String,
        /// where the new repo will live, e.g. github:leoank/rc2s2
        #[arg(long, required_unless_present = "commits_only")]
        to: Option<String>,
        /// the new repo's checkout (default: ../<namespace> next to this repo)
        #[arg(long)]
        into: Option<PathBuf>,
        /// the new repo's namespace (default: the last path segment of --to)
        #[arg(long)]
        namespace: Option<String>,
        /// for a project that has graduated already: only map the lab commits its pages name
        /// to the new repo's commits with the same code
        #[arg(long)]
        commits_only: bool,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum SyncAction {
    /// sign in once with the Google account that owns the docs; stores a refresh token
    /// outside the repo
    Login {
        /// the OAuth client JSON (type Desktop app) from the Google Cloud console
        #[arg(long)]
        client: PathBuf,
    },
    /// bring edits made in the docs of `mode: mirror` pages into the pages as uncommitted
    /// changes, three-way merged with the repo; conflicts are left as markers to resolve
    Pull {
        /// only these IDs
        #[arg(add = ArgValueCandidates::new(crate::complete::any))]
        ids: Vec<String>,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum ImportSource {
    /// GenBank files (.gb/.gbk/.genbank) become materials; entry JSON from the Benchling API
    /// (GET /entries/{id}, one entry, a list, or {"entries": [...]}) becomes experiments
    Benchling {
        /// files or directories exported from Benchling
        #[arg(required = true)]
        paths: Vec<PathBuf>,
        /// PRJ-xxxx the imported notebook entries belong to
        #[arg(long)]
        #[arg(add = ArgValueCandidates::new(crate::complete::projects))]
        project: Option<String>,
        /// material kind for GenBank records
        #[arg(long, default_value = "plasmid")]
        kind: String,
        /// status of imported experiments
        #[arg(long, default_value = "concluded")]
        status: String,
        /// list what would be imported and stop
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum DataAction {
    /// store files in this machine's `local` store, deduplicated against what it holds,
    /// and write an ART page for each naming it by its Xet hash; the file stays where it is.
    /// A folder becomes one bundle: one ART for every file under it, named by a manifest.
    /// With --art, an existing `store: path` page is converted instead
    Add {
        /// files and folders (with --art: where its data is, when not at the page's path)
        #[arg(required_unless_present = "art")]
        paths: Vec<PathBuf>,
        /// convert this ART page of `store: path`: store the data at its `path` (or the one
        /// path given) and rewrite the page as `store: xet`
        #[arg(long, conflicts_with_all = ["project", "run", "title"], add = ArgValueCandidates::new(crate::complete::artifacts))]
        art: Option<String>,
        #[arg(long, add = ArgValueCandidates::new(crate::complete::projects))]
        project: Option<String>,
        /// the run that produced them
        #[arg(long, add = ArgValueCandidates::new(crate::complete::runs))]
        run: Option<String>,
        /// the page's title (default: the file's name; one file only)
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        author: Option<String>,
        /// also push them to this store
        #[arg(long)]
        to: Option<String>,
    },
    /// copy what `local` holds of these artifacts to another store: the xorbs it lacks, a
    /// shard with their recipes, the index entries
    Push {
        /// ART-… IDs, RUN-… IDs (their stored outputs) or paths (default: all of them)
        #[arg(add = ArgValueCandidates::new(crate::complete::stored_data))]
        targets: Vec<String>,
        /// the store (default: every store in `[data] push` of yajna.toml)
        #[arg(long)]
        to: Option<String>,
    },
    /// copy these artifacts from another store into `local`, without writing them out
    Pull {
        /// ART-… IDs, RUN-… IDs (their stored outputs) or paths (default: all of them)
        #[arg(add = ArgValueCandidates::new(crate::complete::stored_data))]
        targets: Vec<String>,
        /// the store (default: the first that holds each whole)
        #[arg(long)]
        from: Option<String>,
    },
    /// write each page's file at its `path` from the first store that holds it whole,
    /// checked against its hashes
    Get {
        /// ART-… IDs, RUN-… IDs (their stored outputs) or paths (default: all of them)
        #[arg(add = ArgValueCandidates::new(crate::complete::stored_data))]
        targets: Vec<String>,
        /// the store to read from (default: `local`, then the others by name)
        #[arg(long)]
        from: Option<String>,
        /// only a bundle's files whose path inside it matches this glob (`*.tif`, `QC/**`);
        /// a single file's page is matched by its file name
        #[arg(long)]
        only: Option<String>,
    },
    /// free these artifacts' data from one store, when `[data] copies` other stores (1 by
    /// default) hold each whole; xorbs other files still use stay
    Drop {
        /// ART-… IDs, RUN-… IDs (their stored outputs) or paths
        #[arg(required = true, add = ArgValueCandidates::new(crate::complete::stored_data))]
        targets: Vec<String>,
        /// the store to free them from
        #[arg(long, required = true)]
        from: String,
    },
    /// delete the files written out at these artifacts' paths, when they are unchanged and
    /// a store holds them whole (`data get` brings them back)
    Free {
        /// ART-… IDs, RUN-… IDs (their stored outputs) or paths
        #[arg(required = true, add = ArgValueCandidates::new(crate::complete::stored_data))]
        targets: Vec<String>,
    },
    /// list the files larger than `[data] git_max` (5 MB by default) that git would take,
    /// each with the command that stores it instead; exits 1 when there are any
    Check {
        /// only what is staged: for a pre-commit hook (default: every tracked file)
        #[arg(long)]
        staged: bool,
    },
    /// for each stored artifact: whether it is here at its path, and which stores hold it
    Status {
        /// ART-… IDs, RUN-… IDs (their stored outputs) or paths (default: all of them)
        #[arg(add = ArgValueCandidates::new(crate::complete::stored_data))]
        targets: Vec<String>,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum AgentAction {
    /// close a session: `outcome` and `finished` on its page, and with TEXT a closing log
    /// line naming it. A stale session is dated from its last activity (or its page's last
    /// commit, when later), any other from now
    Finish {
        /// AGS-… (default: your own, found by the harness's session ID)
        #[arg(long)]
        session: Option<String>,
        /// done, failed or aborted
        #[arg(long, default_value = "done")]
        outcome: String,
        /// when it ended, like 2026-12-21T12:40+00:00 (default: see above)
        #[arg(long)]
        at: Option<String>,
        /// the closing log line
        text: Vec<String>,
        /// author handle (default: $YAJNA_AUTHOR, else .yajna/author, else yajna.toml)
        #[arg(long)]
        author: Option<String>,
    },
    /// the stale sessions: pending, with nothing for 3 days
    Stale,
}

#[derive(Subcommand, Debug, Clone)]
pub enum PhaseAction {
    /// mark a phase as started, before its first change: its page gets `status: active` and
    /// `since: <HEAD>`, the commit before its work; on a project not yet migrated,
    /// `PRJ-… "<item>"` appends `(since <sha>)` to the item
    Start {
        /// PHS-… (or PRJ-… with words from a Progress item)
        #[arg(add = ArgValueCandidates::new(crate::complete::phases_to_start))]
        target: String,
        /// with a project: words from the item's text
        item: Vec<String>,
        /// the commit before its work, for a phase started late (`<first sha>~1`), or one
        /// closed without a start (default: HEAD)
        #[arg(long)]
        at: Option<String>,
    },
    /// mark a phase as finished, after its last commit: `status: done`, `until: <HEAD>`, and
    /// its line ticked on the project's Progress; items still open are named, not refused
    Done {
        /// PHS-… (on a terminal, left out: picked from the phases)
        #[arg(add = ArgValueCandidates::new(crate::complete::phases_to_finish))]
        phase: Option<String>,
        /// its last commit, also to move the end of a phase closed too early (default: HEAD)
        #[arg(long)]
        at: Option<String>,
    },
    /// name commits as the phase's work (ADR-0047): they go into its page's `commits:`.
    /// A commit that changes the phase's page is its work already; claim the code commits
    /// a later notes commit records, before committing the page
    Claim {
        /// PHS-…
        #[arg(add = ArgValueCandidates::new(crate::complete::phases_to_finish))]
        phase: String,
        /// the commits (default HEAD)
        commits: Vec<String>,
    },
    /// the phase's work: the commits that changed its page and those it claims, newest
    /// first, or its `since..until` for a page without `commits:`
    Log {
        /// PHS-…
        #[arg(add = ArgValueCandidates::new(crate::complete::any))]
        phase: String,
    },
    /// turn a project's Progress items into phase pages: items whose label before `:` is
    /// the same (`Phase 1e`, `Phase 1e designed`, `Phase 1e verified`) become one phase,
    /// each item a checkbox on it; Progress keeps one line per phase
    Migrate {
        /// PRJ-xxxx (default: the project of a project repo)
        #[arg(add = ArgValueCandidates::new(crate::complete::projects))]
        project: Option<String>,
        /// show the phases it would make and stop
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum NodeAction {
    /// serve until stopped; what the launchd agent or systemd unit runs
    Run {
        /// the unix socket (default: serve.sock in yajna's state directory)
        #[arg(long)]
        socket: Option<PathBuf>,
        /// the loopback port (every request needs the token `node url` gives)
        #[arg(long, default_value_t = crate::node::PORT)]
        port: u16,
        /// the socket only, no port
        #[arg(long)]
        no_port: bool,
        /// a hub to dial and hold a link to, `http://<host>:<port>` (ADR-0049)
        #[arg(long, requires = "hub_token_file")]
        hub: Option<String>,
        /// the file with this node's token for the hub
        #[arg(long)]
        hub_token_file: Option<PathBuf>,
        /// reach the hub through this command's stdin and stdout, `%h` and `%p` the hub's
        /// host and port: `sandhi connect %h %p` where sandhi has no TUN
        #[arg(long, requires = "hub")]
        hub_proxy_command: Option<String>,
    },
    /// the node's address with its token, for a browser on this machine
    Url {
        #[arg(long, default_value_t = crate::node::PORT)]
        port: u16,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum HubAction {
    /// serve until stopped: nodes link to it, clients reach a node at /m/<node>/
    Run {
        /// where to listen; sandhi forwards the hub's port here (ADR-0050)
        #[arg(long, default_value = "127.0.0.1:7465")]
        listen: std::net::SocketAddr,
        /// the hub's state directory, with its tokens (default: hub/ in yajna's state directory)
        #[arg(long)]
        state: Option<PathBuf>,
    },
    /// the hub's tokens: one per node and one per client device, kept as their SHA-256
    Token {
        #[command(subcommand)]
        action: HubTokenAction,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum HubTokenAction {
    /// issue a token, printed this once: `node <name>`, or `client <device> --grant …`
    New {
        /// `node` or `client`
        kind: String,
        /// the node's name, or the client device's
        name: String,
        /// a client's grant, `<node>:<notebook>:<read|write>`, `*` for every node or notebook
        #[arg(long = "grant")]
        grants: Vec<String>,
        #[arg(long)]
        state: Option<PathBuf>,
    },
    /// every token: its id, kind, name, grants, and whether it is revoked
    List {
        #[arg(long)]
        state: Option<PathBuf>,
    },
    /// revoke a token by its id: a node's link and a client's requests end at once
    Revoke {
        id: String,
        #[arg(long)]
        state: Option<PathBuf>,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum AdrAction {
    /// the proposed decision records, with their project
    List {
        #[arg(long)]
        json: bool,
    },
    /// accept proposed decisions: `Status: accepted (<you>, <date>)` and `accepted` in the
    /// README's row (a human only)
    Accept {
        /// their paths, relative to the notebook's root
        #[arg(required = true)]
        paths: Vec<String>,
        #[arg(long)]
        author: Option<String>,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum RunAction {
    /// fill in what a run created by `yajna new run` ran with: the full commit, this
    /// machine as `host` (when the page has none), `env` and `outputs`
    Record {
        /// RUN-… (left out on a terminal: pick one)
        #[arg(add = ArgValueCandidates::new(crate::complete::runs_to_record))]
        run: Option<String>,
        /// the commit it ran at (default HEAD when the page has none), or `unknown`
        #[arg(long)]
        commit: Option<String>,
        /// the machine it ran on (default this one, when the page names none)
        #[arg(long)]
        host: Option<String>,
        /// variables the run depended on: NAME takes its value from this environment,
        /// NAME=VALUE gives it (for a run on another machine); names that look like
        /// credentials are refused
        #[arg(long, num_args = 1.., value_name = "NAME[=VALUE]")]
        env: Vec<String>,
        /// files the result rests on, recorded with their sha256: inside the repo, or under
        /// the value of a variable given to --env
        #[arg(long, num_args = 1.., value_name = "PATH")]
        outputs: Vec<PathBuf>,
    },
    /// open a shell at the run's commit: a worktree in the cache with the run's directory
    /// copied in from now, the project's dev shell, YAJNA_RUN, YAJNA_RUN_DIR,
    /// YAJNA_RUN_COMMIT and the run's env
    Shell {
        /// RUN-… (left out on a terminal: pick one)
        #[arg(add = ArgValueCandidates::new(crate::complete::runs_with_commit))]
        run: Option<String>,
        /// run this instead of an interactive shell
        #[arg(short = 'c', long = "command")]
        command: Option<String>,
        /// copy the run's directory from the working tree instead of HEAD, to try an
        /// uncommitted fix to its script
        #[arg(long)]
        working_tree: bool,
        /// on another machine: the worktree is made there over ssh, in its checkout named in
        /// .yajna/hosts.toml (alone: the run's host); it needs git, tar and Nix, not yajna
        #[arg(long, num_args = 0..=1, default_missing_value = "", value_name = "HOST")]
        on: Option<String>,
        /// options for ssh to that machine, added to `ssh` for it in .yajna/hosts.toml:
        /// --ssh "-J bastion -A"
        #[arg(long, value_name = "OPTIONS", allow_hyphen_values = true)]
        ssh: Vec<String>,
    },
    /// remove run worktrees, all or one; one with changes outside the run's directory is
    /// kept unless --force
    Clean {
        /// RUN-… (default: every run worktree of this notebook)
        #[arg(add = ArgValueCandidates::new(crate::complete::runs_with_worktree))]
        run: Option<String>,
        #[arg(long)]
        force: bool,
        /// the worktrees on that machine, made by --on there
        #[arg(long, value_name = "HOST")]
        on: Option<String>,
        /// options for ssh to that machine, added to `ssh` for it in .yajna/hosts.toml:
        /// --ssh "-J bastion -A"
        #[arg(long, value_name = "OPTIONS", allow_hyphen_values = true)]
        ssh: Vec<String>,
    },
    /// what differs between two runs: commit, host, env, outputs, metrics, the code between
    /// their commits, their scripts and pages
    Diff {
        /// RUN-… (left out on a terminal: pick one)
        #[arg(add = ArgValueCandidates::new(crate::complete::runs))]
        a: Option<String>,
        /// RUN-… (left out on a terminal: pick one)
        #[arg(add = ArgValueCandidates::new(crate::complete::runs_beside_first))]
        b: Option<String>,
    },
    /// run a compute run's script again at its commit into a new run that `reproduces` it,
    /// and compare the outputs' hashes and the metrics: verdict reproduced, differs or failed
    Reproduce {
        /// RUN-… (left out on a terminal: pick one)
        #[arg(add = ArgValueCandidates::new(crate::complete::runs_to_reproduce))]
        run: Option<String>,
        /// relative difference allowed between numeric metrics (default: exact)
        #[arg(long)]
        tolerance: Option<f64>,
        /// write what the run wrote under $VAR to this directory instead (required for
        /// outputs outside the repo, which are never overwritten)
        #[arg(long = "out-root", value_name = "VAR=DIR")]
        out_root: Vec<String>,
        /// on another machine: it runs there over ssh, in its checkout named in
        /// .yajna/hosts.toml (alone: the run's host), and the new run's page is written here
        #[arg(long, num_args = 0..=1, default_missing_value = "", value_name = "HOST")]
        on: Option<String>,
        /// options for ssh to that machine, added to `ssh` for it in .yajna/hosts.toml:
        /// --ssh "-J bastion -A"
        #[arg(long, value_name = "OPTIONS", allow_hyphen_values = true)]
        ssh: Vec<String>,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum ReviewAction {
    /// open a review: of a branch against its base (written on the branch, in its
    /// worktree), of a commit range A..B, of a page, run or experiment by ID, or of a
    /// project's phase (PRJ-xxxx --phase "<item>")
    Open {
        /// a branch, A..B, or an ID
        #[arg(add = ArgValueCandidates::new(crate::complete::any))]
        target: String,
        /// the branch a branch review is against
        #[arg(long, default_value = "main")]
        base: String,
        /// with a project ID: the Progress item whose phase is reviewed (words from its text)
        #[arg(long)]
        phase: Option<String>,
        /// limit the diff to these paths, relative to the repo root
        #[arg(long, num_args = 1..)]
        paths: Vec<String>,
        /// the review's title (default: from the target)
        #[arg(long)]
        title: Option<String>,
        /// PRJ-xxxx the review belongs to (default: the page's, or the branch's <slug>/); a
        /// commit range without --paths is then limited to the project's code and notes
        #[arg(long)]
        #[arg(add = ArgValueCandidates::new(crate::complete::projects))]
        project: Option<String>,
        /// the pages the review is about: experiments, runs, a project (its phase)
        #[arg(long, num_args = 1..)]
        #[arg(add = ArgValueCandidates::new(crate::complete::any))]
        about: Vec<String>,
        /// author handle (default: $YAJNA_AUTHOR, else .yajna/author, else yajna.toml)
        #[arg(long)]
        author: Option<String>,
    },
    /// add pages to what a review is about
    About {
        #[arg(add = ArgValueCandidates::new(crate::complete::reviews))]
        review: String,
        #[arg(required = true)]
        #[arg(add = ArgValueCandidates::new(crate::complete::any))]
        ids: Vec<String>,
    },
    /// the reviews in this checkout and the repo's other worktrees
    List {
        /// only open and changes-requested reviews
        #[arg(long)]
        open: bool,
        /// only reviews of this branch, range or ID
        #[arg(long)]
        target: Option<String>,
    },
    /// move a review's head to where its target is now and re-anchor its threads
    Update {
        #[arg(add = ArgValueCandidates::new(crate::complete::reviews))]
        review: String,
        /// a commit range's new head: a commit after its current one
        #[arg(long, value_name = "COMMIT")]
        to: Option<String>,
    },
    /// a review's threads, or with --diff the changes under review
    Show {
        #[arg(add = ArgValueCandidates::new(crate::complete::reviews))]
        review: String,
        #[arg(long)]
        diff: bool,
        /// only what changed since the last review update: the previous head to the head
        #[arg(long, conflicts_with_all = ["diff", "fixes"])]
        round: bool,
        /// each commit named in an `addressed in` reply, as its own diff, whatever came
        /// between them
        #[arg(long, conflicts_with = "diff")]
        fixes: bool,
        /// the changed files, one per line: status, path, and the two commits it is read
        /// between, tab-separated; a phase's review by its commits gives each file its own
        #[arg(long, conflicts_with_all = ["diff", "round", "fixes"])]
        files: bool,
    },
    /// start a thread: on lines (--at path:from-to), a heading (--at path#Heading), or the
    /// whole review
    Comment {
        #[arg(add = ArgValueCandidates::new(crate::complete::open_reviews))]
        review: String,
        /// <path>:<from>[-<to>] or <path>#<heading>, at the review's head; omit for a general thread
        #[arg(long)]
        at: Option<String>,
        /// read --at at this commit instead of the head: a fix seen with show --fixes; `work`
        /// reads it in the working tree, for lines not committed yet (anchored `@ work`)
        #[arg(long, requires = "at")]
        commit: Option<String>,
        text: Vec<String>,
        #[arg(long)]
        author: Option<String>,
    },
    /// answer in a thread
    Reply {
        #[arg(add = ArgValueCandidates::new(crate::complete::open_reviews))]
        review: String,
        /// T<n>
        thread: String,
        text: Vec<String>,
        #[arg(long)]
        author: Option<String>,
    },
    /// mark a thread addressed by a commit (on the branch, for a branch review)
    Address {
        #[arg(add = ArgValueCandidates::new(crate::complete::open_reviews))]
        review: String,
        thread: String,
        /// the commit that addresses it (default HEAD)
        #[arg(long)]
        commit: Option<String>,
        /// what changed
        text: Vec<String>,
        #[arg(long)]
        author: Option<String>,
    },
    /// resolve a thread: a human, or the agent that started it (a pre-reviewer settling its
    /// own thread once it is fixed or answered)
    Resolve {
        #[arg(add = ArgValueCandidates::new(crate::complete::open_reviews))]
        review: String,
        /// T<n>
        thread: String,
        /// more threads to resolve, then what you say (in quotes when it begins with a T<n>)
        text: Vec<String>,
        #[arg(long)]
        author: Option<String>,
    },
    /// reopen an addressed or resolved thread
    Reopen {
        #[arg(add = ArgValueCandidates::new(crate::complete::open_reviews))]
        review: String,
        thread: String,
        text: Vec<String>,
        #[arg(long)]
        author: Option<String>,
    },
    /// approve a review once no thread is open or addressed (a human only); it signs the
    /// pages with `review: pending` it covers: its target, what it is about, and the pages its
    /// diff changes. `approve REV-a REV-b … [text]` approves several, or none if one is not
    /// ready
    Approve {
        #[arg(add = ArgValueCandidates::new(crate::complete::open_reviews))]
        review: String,
        /// more reviews to approve, then what you say
        text: Vec<String>,
        #[arg(long)]
        author: Option<String>,
    },
    /// ask for changes before the review can be approved
    RequestChanges {
        #[arg(add = ArgValueCandidates::new(crate::complete::open_reviews))]
        review: String,
        text: Vec<String>,
        #[arg(long)]
        author: Option<String>,
    },
    /// merge an approved branch review into the branch checked out here, with --no-ff,
    /// after validating the branch against it (a human only)
    Merge {
        #[arg(add = ArgValueCandidates::new(crate::complete::open_reviews))]
        review: String,
        /// merge although threads are open or the review is not approved; the page says so
        #[arg(long)]
        force: bool,
        #[arg(long)]
        author: Option<String>,
    },
    /// the open threads you owe: on reviews of the branch you are on, and on this
    /// checkout's other reviews, oldest first
    Todo,
    /// an agent other than the review's author records its pass before the human's: the
    /// threads it raised, those it settled, and what is left for the human (ADR-0046)
    PreReview {
        #[arg(add = ArgValueCandidates::new(crate::complete::open_reviews))]
        review: String,
        /// what it read and what it thinks of the work
        text: Vec<String>,
        /// the reviewer's handle, other than the author's: agent:<name>-reviewer
        #[arg(long)]
        author: Option<String>,
    },
    /// what waits for the human, in the order it unblocks work: branches to merge, reviews
    /// whose approval signs pages, reviews only to read; and pages waiting for a signature
    /// that no open review covers
    Inbox {
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum TodoAction {
    /// tick a todo: item <n> of the last `yajna tasks`, or the one matching the words
    Done {
        /// a number from the last `yajna tasks`, or words of the todo; nothing for a list
        what: Vec<String>,
        /// the notebook to look in, as for `yajna log --in`
        #[arg(long = "in", value_name = "TARGET")]
        target: Option<String>,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum ReposAction {
    /// drop a repo yajna recorded (repos in the user config stay)
    Forget { name: String },
}

#[derive(Subcommand, Debug, Clone)]
pub enum InitShape {
    /// a lab: notes/ with projects, protocols, materials, equipment, builds, agents, log
    Lab {
        /// directory to create the lab in (default: --root or the current directory)
        path: Option<PathBuf>,
        /// this repo's name in links from other repos (default: the directory name)
        #[arg(long)]
        namespace: Option<String>,
        /// author handle written into every page (default: $USER)
        #[arg(long)]
        author: Option<String>,
    },
    /// one project at the root of a code repo: yajna.toml and notes/ next to the code
    Project {
        /// the project's title, or its PRJ-xxxx in the lab given by --from
        name: String,
        /// a lab repo to copy the project's notebook from (graduation, ADR-0018)
        #[arg(long)]
        from: Option<PathBuf>,
        /// this repo's name in links from other repos (default: the directory name)
        #[arg(long)]
        namespace: Option<String>,
        /// author handle (default: the lab's with --from, else $USER)
        #[arg(long)]
        author: Option<String>,
    },
}
