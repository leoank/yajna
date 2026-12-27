//! `yajna review list` and `show`: a review's threads, its diff, its rounds and its fixes.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::git::{git_prints, logged, short};
use crate::history::{Change, History, NO_BLOB};
use crate::phase::{full_id, phase_commits, set_phase};
use crate::review::page::{
    about_of, all_reviews, find, parse, rounds_of, shown, strings, target_of, Action, Thread,
};
use crate::review::resolve::previous_run;
use crate::review::served::changed;
use crate::vault::{rel, Page, Res, Vault};

/// The commits a review of a phase by its commits reads: the phase's, after `from`, up to
/// and with `to`, oldest first. `None` for every other review, which reads `from..to`.
pub(crate) fn review_set(home: &Vault, page: &Page, from: &str, to: &str) -> Option<Vec<String>> {
    let phase = set_phase(home, page)?;
    let all = phase_commits(&home.root, &phase)?;
    let window: std::collections::HashSet<String> = if from == to {
        Default::default()
    } else {
        let h = History::open(&home.root);
        match (full_id(&h, from), full_id(&h, to)) {
            (Some(f), Some(t)) => h.walk(&t, &[f]).into_iter().collect(),
            _ => Default::default(),
        }
    };
    Some(
        all.into_iter()
            .rev()
            .filter(|c| window.contains(c))
            .collect(),
    )
}

/// One file of a review by commits, between two commits: the file's own first and last
/// commit when no other commit changed it in between, else one commit (`commit`).
pub(crate) struct Segment {
    pub(crate) path: String,
    pub(crate) status: String,
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) commit: Option<String>,
}

/// The files a commit changed, and whether it is a merge.
struct Touched {
    merge: bool,
    paths: HashSet<String>,
}

pub(crate) fn parent_of(root: &Path, c: &str) -> String {
    let h = History::open(root);
    match full_id(&h, c) {
        Some(c) => h
            .parents(std::slice::from_ref(&c))
            .remove(&c)
            .and_then(|p| p.into_iter().next()),
        None => None,
    }
    .unwrap_or_else(|| EMPTY_TREE.to_string())
}

/// Whether `path` is under one of a review's `paths` (directories or files; all when none).
pub(crate) fn in_paths(path: &str, paths: &[String]) -> bool {
    paths.is_empty()
        || paths.iter().any(|p| {
            let p = p.trim_end_matches('/');
            p.is_empty() || p == "." || path == p || path.starts_with(&format!("{p}/"))
        })
}

/// The files `commits` (oldest first) change in `paths`, each as one diff where that is
/// the phase's work alone, else one diff per commit (ADR-0047). From the changes kept by
/// object ID (ADR-0051): a file is the phase's work alone when no other commit between its
/// first parent and its last commit changed it.
pub(crate) fn segments(
    root: &Path,
    commits: &[String],
    paths: &[String],
    own: Option<&Path>,
) -> Vec<Segment> {
    let h = History::open(root);
    let changes = h.changes(commits);
    let parents = h.parents(commits);
    let parent = |c: &String| {
        parents
            .get(c)
            .and_then(|p| p.first().cloned())
            .unwrap_or_else(|| EMPTY_TREE.to_string())
    };
    let mut by_file: std::collections::BTreeMap<String, Vec<(String, Change)>> = Default::default();
    for c in commits {
        for x in changes.get(c).into_iter().flatten() {
            if in_paths(&x.path, paths) && own != Some(Path::new(&x.path)) {
                by_file
                    .entry(x.path.clone())
                    .or_default()
                    .push((c.clone(), x.clone()));
            }
        }
    }
    let letter = |old: &str, new: &str| match (old == NO_BLOB, new == NO_BLOB) {
        (true, _) => "A",
        (_, true) => "D",
        _ => "M",
    };
    // one walk over the whole span; without merges in it, a file's range is a slice of it
    let span = match (commits.first(), commits.last()) {
        (Some(oldest), Some(newest)) => {
            let below = parent(oldest);
            h.walk(
                newest,
                &if below == EMPTY_TREE {
                    vec![]
                } else {
                    vec![below]
                },
            )
        }
        _ => Vec::new(),
    };
    let span_parents = h.parents(&span);
    let linear = span_parents.values().all(|p| p.len() < 2);
    let at: HashMap<&str, usize> = span
        .iter()
        .enumerate()
        .map(|(i, c)| (c.as_str(), i))
        .collect();
    // each commit is read once, however many files it lies between two commits of
    let mut seen: HashMap<String, Touched> = HashMap::new();
    let mut out = Vec::new();
    for (f, mine) in by_file {
        let (first, last) = (&mine[0], &mine[mine.len() - 1]);
        let from = parent(&first.0);
        let between: Vec<String> = match (linear, at.get(last.0.as_str()), at.get(first.0.as_str()))
        {
            (true, Some(&i), Some(&j)) if i <= j => span[i..=j].to_vec(),
            _ if from == EMPTY_TREE => h.walk(&last.0, &[]),
            _ => h.walk(&last.0, std::slice::from_ref(&from)),
        };
        let unseen: Vec<String> = between
            .iter()
            .filter(|c| !seen.contains_key(*c))
            .cloned()
            .collect();
        if !unseen.is_empty() {
            let parents = h.parents(&unseen);
            let mut changes = h.changes(&unseen);
            for c in unseen {
                let touched = Touched {
                    merge: parents.get(&c).is_some_and(|p| p.len() > 1),
                    paths: changes
                        .remove(&c)
                        .into_iter()
                        .flatten()
                        .map(|x| x.path)
                        .collect(),
                };
                seen.insert(c, touched);
            }
        }
        let others = between.iter().any(|c| {
            let touched = &seen[c];
            !touched.merge && touched.paths.contains(&f) && !mine.iter().any(|(m, _)| m == c)
        });
        let chained = mine.windows(2).all(|w| w[0].1.new == w[1].1.old);
        if !others && chained {
            // one diff from before the first to the last: nothing to show when it ends
            // where it began
            if first.1.old != last.1.new {
                let commit = (mine.len() == 1).then(|| last.0.clone());
                let status = letter(&first.1.old, &last.1.new).to_string();
                out.push(Segment {
                    path: f,
                    status,
                    from,
                    to: last.0.clone(),
                    commit,
                });
            }
            continue;
        }
        for (c, x) in &mine {
            out.push(Segment {
                path: f.clone(),
                status: x.status.clone(),
                from: parent(c),
                to: c.clone(),
                commit: Some(c.clone()),
            });
        }
    }
    out
}

/// The review page itself, relative to its checkout: a phase's notes commits carry it, and
/// it is not part of the work it reviews.
pub(crate) fn own_path(home: &Vault, page: &Page) -> Option<std::path::PathBuf> {
    page.path
        .strip_prefix(&home.root)
        .ok()
        .map(Path::to_path_buf)
}

/// `show --diff` and `--round` of a review by commits: its commits, then each segment.
fn print_set(root: &Path, commits: &[String], paths: &[String], own: Option<&Path>) -> Res<bool> {
    // a segment's commit is one of them
    let said = logged(root, commits.iter().map(String::as_str));
    let subject = |c: &str| said.get(c).map_or("", |l| l.subject.as_str());
    for c in commits {
        println!("# {} {}", short(c), subject(c));
    }
    for s in segments(root, commits, paths, own) {
        if let Some(c) = &s.commit {
            println!("\n# {} at {} {}", s.path, short(c), subject(c));
        }
        if !print_diff(root, &s.from, &s.to, std::slice::from_ref(&s.path))? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// A commit that addressed threads of a review, to be read on its own.
pub(crate) struct Fix {
    pub(crate) commit: String,
    /// its first parent, or the empty tree for a first commit
    pub(crate) parent: String,
    pub(crate) subject: String,
    /// when it was written, in seconds since the epoch
    pub(crate) authored: String,
    /// the threads it addressed
    pub(crate) threads: Vec<usize>,
}

/// The commits named in `addressed in <sha>` replies, oldest first; those not in the
/// repository are left out (validate reports them).
pub(crate) fn fixes(root: &Path, threads: &[Thread]) -> Vec<Fix> {
    let addressed: Vec<(usize, &str)> = threads
        .iter()
        .flat_map(|t| t.replies.iter().map(move |r| (t.n, r)))
        .filter_map(|(n, r)| match &r.action {
            Some(Action::Addressed(c)) => Some((n, c.as_str())),
            _ => None,
        })
        .collect();
    if addressed.is_empty() {
        return Vec::new();
    }
    let h = History::open(root);
    let names: Vec<&str> = addressed.iter().map(|(_, c)| *c).collect();
    let mut found: Vec<(String, Vec<usize>)> = Vec::new();
    for ((n, _), commit) in addressed.iter().zip(h.resolve(&names)) {
        let Some(commit) = commit else { continue };
        match found.iter_mut().find(|(c, _)| *c == commit) {
            Some((_, threads)) if threads.contains(n) => {}
            Some((_, threads)) => threads.push(*n),
            None => found.push((commit, vec![*n])),
        }
    }
    let commits: Vec<String> = found.iter().map(|(c, _)| c.clone()).collect();
    let mut parents = h.parents(&commits);
    let mut said = logged(root, commits.iter().map(String::as_str));
    let mut out: Vec<(i64, Fix)> = found
        .into_iter()
        .map(|(commit, threads)| {
            let parent = parents.remove(&commit).and_then(|p| p.into_iter().next());
            let (when, authored, subject) = said
                .remove(&commit)
                .map_or_else(Default::default, |l| (l.committed, l.authored, l.subject));
            let parent = parent.unwrap_or_else(|| EMPTY_TREE.to_string());
            let fix = Fix {
                commit,
                parent,
                subject,
                authored,
                threads,
            };
            (when, fix)
        })
        .collect();
    out.sort_by_key(|(when, _)| *when);
    out.into_iter().map(|(_, f)| f).collect()
}

/// git's empty tree, the "parent" of a first commit.
pub(crate) const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

pub(crate) fn list(vault: &Vault, only_open: bool, target: Option<&str>, json: bool) -> Res<i32> {
    let mut rows = Vec::new();
    for (root, page) in all_reviews(vault) {
        let status = page.field("status").unwrap_or("");
        if only_open && !["open", "changes_requested"].contains(&status) {
            continue;
        }
        let (kind, reference) = target_of(&page);
        // a review of the page, or one that is about it
        if target.is_some_and(|t| t != reference && !about_of(&page).iter().any(|a| a == t)) {
            continue;
        }
        let row = listed(vault, &root, &page);
        let elsewhere = match row["elsewhere"].as_str() {
            Some(root) => format!("  (in {root})"),
            None => String::new(),
        };
        let line = vec![
            page.id().unwrap_or("").to_string(),
            status.to_string(),
            format!("{kind} {reference}"),
            format!("{}/{} open", row["open"], row["threads"]),
            format!("{}{elsewhere}", page.field("title").unwrap_or("")),
        ];
        rows.push((row, line));
    }
    let none = if only_open {
        "no open reviews"
    } else {
        "no reviews"
    };
    crate::out::list_columns(json, rows, none);
    Ok(0)
}

/// A review's row in a list, here and in the app.
pub(crate) fn listed(vault: &Vault, root: &Path, page: &Page) -> serde_json::Value {
    let (kind, reference) = target_of(page);
    let threads = parse(&page.body).0;
    let unsettled = |t: &&Thread| matches!(t.state.as_str(), "open" | "addressed");
    let elsewhere = root.canonicalize().ok() != vault.root.canonicalize().ok();
    serde_json::json!({
        "id": page.id(),
        "title": page.field("title"),
        "status": page.field("status"),
        "kind": kind,
        "ref": reference,
        "open": threads.iter().filter(unsettled).count(),
        "threads": threads.len(),
        "elsewhere": elsewhere.then(|| root.display().to_string()),
    })
}

/// `git diff from to -- paths`, printed as git prints it.
fn print_diff(root: &Path, from: &str, to: &str, paths: &[String]) -> Res<bool> {
    let mut args = vec!["diff", from, to, "--"];
    args.extend(paths.iter().map(String::as_str));
    git_prints(root, &args)
}

/// `review show --files`: what the app lists, for Neovim.
pub(crate) fn show_files(vault: &Vault, id: &str) -> Res<i32> {
    let (home, page) = find(vault, id)?;
    let base = page.field("base").unwrap_or("");
    let head = page.field("head").unwrap_or("");
    let paths = strings(&page, "paths");
    match review_set(&home, &page, base, head) {
        Some(commits) => {
            for s in segments(
                &home.root,
                &commits,
                &paths,
                own_path(&home, &page).as_deref(),
            ) {
                println!("{}\t{}\t{}\t{}", s.status, s.path, s.from, s.to);
            }
        }
        None => {
            for f in changed(&home.root, base, head, &paths, None) {
                let path = f["path"].as_str().unwrap_or("");
                let status = f["status"].as_str().unwrap_or("");
                match f["old"].as_str() {
                    Some(old) => println!("{status}\t{path}\t{base}\t{head}\t{old}"),
                    None => println!("{status}\t{path}\t{base}\t{head}"),
                }
            }
        }
    }
    Ok(0)
}

pub(crate) fn show(vault: &Vault, id: &str, diff: bool, round: bool, fixed: bool) -> Res<i32> {
    let (home, page) = find(vault, id)?;
    let (kind, reference) = target_of(&page);
    let base = page.field("base").unwrap_or("");
    let head = page.field("head").unwrap_or("");
    let paths = strings(&page, "paths");
    let rounds = rounds_of(&page);
    if round {
        let Some(last) = rounds.last() else {
            return Err(format!(
                "{id} has had one round: review update starts the next; --diff shows it all"
            ));
        };
        println!(
            "# since round {}: {}..{}",
            rounds.len(),
            short(last),
            short(head)
        );
        if let Some(commits) = review_set(&home, &page, last, head) {
            return Ok(
                if print_set(
                    &home.root,
                    &commits,
                    &paths,
                    own_path(&home, &page).as_deref(),
                )? {
                    0
                } else {
                    1
                },
            );
        }
        return Ok(if print_diff(&home.root, last, head, &paths)? {
            0
        } else {
            1
        });
    }
    if fixed {
        let all = fixes(&home.root, &parse(&page.body).0);
        if all.is_empty() {
            eprintln!("{id}: no thread is addressed in a commit yet");
        }
        for f in &all {
            let threads: Vec<String> = f.threads.iter().map(|n| format!("T{n}")).collect();
            println!(
                "# {} {} (addresses {})",
                short(&f.commit),
                f.subject,
                threads.join(", ")
            );
            if !print_diff(&home.root, &f.parent, &f.commit, &paths)? {
                return Ok(1);
            }
        }
        return Ok(0);
    }
    if diff {
        if let Some(commits) = review_set(&home, &page, base, head) {
            return Ok(
                if print_set(
                    &home.root,
                    &commits,
                    &paths,
                    own_path(&home, &page).as_deref(),
                )? {
                    0
                } else {
                    1
                },
            );
        }
        if !print_diff(&home.root, base, head, &paths)? {
            return Ok(1);
        }
        // a run's script is usually committed after the code it ran, so the two runs'
        // directories are compared as they are now
        if kind == "run" {
            let run = home.find(&reference)?;
            if let Some(prev) = previous_run(&home, &run) {
                let dir = |p: &Page| p.path.parent().map(|d| d.join(p.id().unwrap_or("")));
                if let (Some(a), Some(b)) = (dir(&prev), dir(&run)) {
                    if a.is_dir() && b.is_dir() {
                        println!(
                            "\n# {} and {} as they are now",
                            prev.id().unwrap_or(""),
                            reference
                        );
                        let (a, b) = (rel(&a, &home.root), rel(&b, &home.root));
                        git_prints(&home.root, &["diff", "--no-index", "--", &a, &b])?;
                    }
                }
            }
        }
        return Ok(0);
    }
    println!(
        "{id}  {}\n{kind} {reference}: {}..{}  status {}\n{}",
        page.field("title").unwrap_or(""),
        short(base),
        short(head),
        page.field("status").unwrap_or(""),
        shown(vault, &home, &page.path)
    );
    if let Some(commits) = review_set(&home, &page, base, head) {
        println!(
            "the phase's {} by its page",
            crate::vault::plural(commits.len(), "commit")
        );
    }
    if !rounds.is_empty() {
        let heads: Vec<&str> = rounds.iter().map(|r| short(r)).collect();
        println!(
            "round {}, after heads {}",
            rounds.len() + 1,
            heads.join(", ")
        );
    }
    let lines: Vec<&str> = page.body.lines().collect();
    let (threads, problems) = parse(&page.body);
    for t in &threads {
        println!();
        for line in &lines[t.start..t.end] {
            if !line.trim().is_empty() {
                println!("{line}");
            }
        }
    }
    for p in problems {
        crate::out::note(p);
    }
    Ok(0)
}
