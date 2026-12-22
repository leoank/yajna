mod adopt;
mod adr;
mod anywhere;
mod checkrefs;
mod cli;
mod commands;
mod complete;
mod conventions;
mod data;
mod export;
mod frontmatter;
mod git;
mod history;
mod import;
mod index;
mod init;
mod keeper;
mod large;
mod migrate;
mod mirror;
mod new;
mod node;
mod pages_api;
mod parallel;
mod phase;
mod query;
mod refs;
mod remap;
mod rerun;
mod result;
mod review;
mod run;
mod scope;
mod serve;
mod session;
mod site;
mod sync;
mod tree;
mod tui;
mod user;
mod validate;
mod vault;
mod writes;
mod yamlfmt;

use clap::Parser;

use crate::cli::{Cli, Cmd};
use crate::vault::{find_root, Vault};

fn run() -> Result<i32, String> {
    let args = Cli::parse();
    if let Some(Cmd::CommandTree) = &args.cmd {
        tree::print();
        return Ok(0);
    }
    if let Some(Cmd::Init { shape }) = &args.cmd {
        // No vault yet: the root is --root or the current directory.
        let here = match &args.root {
            Some(r) => r.clone(),
            None => std::env::current_dir().map_err(|e| e.to_string())?,
        };
        let code = init::run(&here, shape)?;
        let made = match shape {
            cli::InitShape::Lab {
                path: Some(path), ..
            } => here.join(path),
            _ => here,
        };
        if let Ok(vault) = Vault::open(made) {
            user::remember(&vault);
        }
        return Ok(code);
    }
    let root = match &args.root {
        Some(r) => Some(
            r.canonicalize()
                .map_err(|e| format!("{}: {e}", r.display()))?,
        ),
        None => find_root().ok(),
    };
    let mut prompter = tui::prompter();
    // log, todo, tasks and repos also run outside any notebook (ADR-0032)
    if let Some(cmd) = args.cmd.as_ref().filter(|c| anywhere::handles(c)) {
        if let Some(vault) = root.clone().and_then(|r| Vault::open(r).ok()) {
            user::remember(&vault);
        }
        return anywhere::run(root.as_deref(), cmd, prompter.as_mut());
    }
    // serving every registered notebook needs none around it (ADR-0036)
    if let Some(cli::Cmd::Serve {
        socket: Some(socket),
        ..
    }) = &args.cmd
    {
        if let Some(vault) = root.clone().and_then(|r| Vault::open(r).ok()) {
            user::remember(&vault);
        }
        return serve::cmd_serve_socket(socket);
    }
    // a node serves every registered notebook, wherever it is started (ADR-0049)
    if let Some(cli::Cmd::Hub { action }) = &args.cmd {
        return node::hub(action);
    }
    if let Some(cli::Cmd::Node { action }) = &args.cmd {
        if let Some(vault) = root.clone().and_then(|r| Vault::open(r).ok()) {
            user::remember(&vault);
        }
        return node::run(action);
    }
    let root = match root {
        Some(r) => r,
        None => find_root()?,
    };
    let vault = Vault::open(root)?;
    user::remember(&vault);
    match args.cmd {
        None => tui::menu(&vault, prompter.as_mut()),
        Some(cmd) => commands::run(&vault, &cmd, prompter.as_mut()),
    }
}

fn main() {
    // `COMPLETE=zsh yajna` prints the shell's hook; the shell then asks for candidates here
    clap_complete::CompleteEnv::with_factory(<Cli as clap::CommandFactory>::command).complete();
    // `yajna tree | head` must not panic when the reader goes away: die quietly on EPIPE.
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    match run() {
        Ok(code) => std::process::exit(code),
        Err(msg) => {
            eprintln!("{msg}");
            std::process::exit(1);
        }
    }
}
