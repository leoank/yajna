//! Code review in the notebook (ADR-0030, `docs/review.md`): `REV` pages over a branch, a
//! commit range, a page, a run, an experiment or a project phase; threads anchored to
//! lines, replies appended, agents address and a human resolves.

pub(crate) mod inbox;
pub(crate) mod page;
pub(crate) mod resolve;
pub(crate) mod served;
pub(crate) mod show;
pub(crate) mod update;
pub(crate) mod verdict;

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::cli::ReviewAction;
use crate::review::inbox::{inbox, todo};
use crate::review::page::{find, parse};
use crate::review::resolve::{add_about, open};
use crate::review::show::{list, show, show_files};
use crate::review::update::{act, author_of, comment, resolvable, thread_of, update, Act};
use crate::review::verdict::{approve_many, merge, pre_review, verdict};
use crate::vault::{Res, Vault};

/// A review's ID, possibly in another namespace: words like it after `review approve
/// REV-…` approve those reviews too.
static REV_ID_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:[a-z0-9_-]+/)?REV-[0-9A-Za-z-]+$").unwrap());

static THREAD_ID_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[Tt]\d+$").unwrap());

pub fn run(vault: &Vault, action: &ReviewAction) -> Res<i32> {
    match action {
        ReviewAction::Open {
            target,
            base,
            phase,
            paths,
            title,
            project,
            about,
            author,
        } => open(
            vault,
            target,
            phase.as_deref(),
            base,
            paths,
            title.as_deref(),
            project.as_deref(),
            about,
            author.as_deref(),
        )
        .map(|_| 0),
        ReviewAction::About { review, ids } => said(add_about(vault, review, ids)),
        ReviewAction::List { open, target } => list(vault, *open, target.as_deref()),
        ReviewAction::Update { review, to } => update(vault, review, to.as_deref()),
        ReviewAction::Show {
            review,
            diff,
            round,
            fixes,
            files,
        } if *files => show_files(vault, review),
        ReviewAction::Show {
            review,
            diff,
            round,
            fixes,
            ..
        } => show(vault, review, *diff, *round, *fixes),
        ReviewAction::Comment {
            review,
            at,
            commit,
            text,
            author,
        } => said(comment(
            vault,
            review,
            at.as_deref(),
            commit.as_deref(),
            text,
            author.as_deref(),
        )),
        ReviewAction::Reply {
            review,
            thread,
            text,
            author,
        } => said(act(
            vault,
            review,
            thread,
            Act::Reply,
            text,
            author.as_deref(),
        )),
        ReviewAction::Address {
            review,
            thread,
            commit,
            text,
            author,
        } => said(act(
            vault,
            review,
            thread,
            Act::Address(commit.clone()),
            text,
            author.as_deref(),
        )),
        ReviewAction::Resolve {
            review,
            thread,
            text,
            author,
        } => {
            // leading threads after the first are resolved with it, as `approve` takes reviews
            let more = text.iter().take_while(|w| THREAD_ID_RE.is_match(w)).count();
            let mut threads: Vec<&String> = std::iter::once(thread).chain(&text[..more]).collect();
            let mut seen = BTreeSet::new();
            threads.retain(|t| seen.insert(t.to_uppercase()));
            // all of them, or none when one cannot be resolved
            let who = author_of(vault, author.as_deref())?;
            let (_, page) = find(vault, review)?;
            let (all, _) = parse(&page.body);
            for t in &threads {
                resolvable(thread_of(&all, review, t)?, &who)?;
            }
            for t in threads {
                said(act(
                    vault,
                    review,
                    t,
                    Act::Resolve,
                    &text[more..],
                    author.as_deref(),
                ))?;
            }
            Ok(0)
        }
        ReviewAction::Reopen {
            review,
            thread,
            text,
            author,
        } => said(act(
            vault,
            review,
            thread,
            Act::Reopen,
            text,
            author.as_deref(),
        )),
        ReviewAction::Approve {
            review,
            text,
            author,
        } => {
            // leading review IDs after the first approve them together
            let more = text.iter().take_while(|w| REV_ID_RE.is_match(w)).count();
            let mut ids = vec![review.clone()];
            ids.extend(text[..more].iter().cloned());
            said(approve_many(vault, &ids, &text[more..], author.as_deref()))
        }
        ReviewAction::PreReview {
            review,
            text,
            author,
        } => said(pre_review(vault, review, text, author.as_deref())),
        ReviewAction::Inbox { json } => inbox(vault, *json),
        ReviewAction::RequestChanges {
            review,
            text,
            author,
        } => said(verdict(
            vault,
            review,
            "changes_requested",
            text,
            author.as_deref(),
        )),
        ReviewAction::Merge {
            review,
            force,
            author,
        } => merge(vault, review, *force, author.as_deref()),
        ReviewAction::Todo => todo(vault),
    }
}

/// Print what a write did.
pub(crate) fn said(done: Res<String>) -> Res<i32> {
    println!("{}", done?);
    Ok(0)
}
