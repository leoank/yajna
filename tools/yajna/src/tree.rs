//! `yajna __tree`: the command tree and the page types as JSON, for what checks the prose
//! against the binary and writes the guide's reference (`docs/guide/`). Hidden: its shape is
//! this repo's own and may change with it.

use clap::{Arg, ArgAction, Command};
use serde_json::{json, Value};

use crate::cli::GROUPS;
use crate::vault::{new_types, Ids, ENTITIES};

pub fn print() {
    let mut root = crate::cli::command();
    root.build();
    let types: Vec<Value> = ENTITIES
        .iter()
        .map(|e| json!({ "name": e.name, "prefix": e.prefix, "directory": e.subdir, "counted": e.ids == Ids::Counter }))
        .collect();
    let mut tree = command(&root, &[]);
    tree["groups"] = json!(GROUPS);
    let out = json!({
        "commands": tree,
        "new_types": new_types(),
        "types": types,
    });
    println!("{out:#}");
}

fn command(c: &Command, path: &[&str]) -> Value {
    let args = || {
        c.get_arguments().filter(|a| {
            !a.is_hide_set()
                && !matches!(
                    a.get_action(),
                    ArgAction::Help
                        | ArgAction::HelpShort
                        | ArgAction::HelpLong
                        | ArgAction::Version
                )
        })
    };
    let subs: Vec<Value> = c
        .get_subcommands()
        .filter(|s| !s.is_hide_set() && s.get_name() != "help")
        .map(|s| command(s, &[path, &[s.get_name()]].concat()))
        .collect();
    json!({
        "path": path,
        "about": c.get_about().map(|a| a.to_string()),
        "long": c.get_long_about().map(|a| a.to_string()),
        "after": c.get_after_help().map(|a| a.to_string()),
        "positionals": args().filter(|a| a.is_positional()).map(argument).collect::<Vec<_>>(),
        "flags": args().filter(|a| !a.is_positional()).map(argument).collect::<Vec<_>>(),
        "commands": subs,
    })
}

fn argument(a: &Arg) -> Value {
    json!({
        "name": a.get_long().unwrap_or(a.get_id().as_str()),
        "global": a.is_global_set(),
        "help": a.get_long_help().or(a.get_help()).map(|h| h.to_string()),
    })
}
