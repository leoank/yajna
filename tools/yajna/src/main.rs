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
mod out;
mod pages_api;
mod parallel;
mod phase;
mod query;
mod refs;
mod remap;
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

use crate::cli::Cmd;
use crate::commands::Place;

fn run() -> Result<i32, String> {
    let args = cli::read(std::env::args_os()).unwrap_or_else(|e| e.exit());
    let at = match args.cmd {
        Some(Cmd::Init { .. } | Cmd::CommandTree) => Place::new_notebook(args.root),
        _ => Place::find(args.root, args.author)?,
    };
    let mut prompter = tui::prompter();
    match args.cmd {
        None => tui::menu(&at, prompter.as_mut()),
        Some(cmd) => commands::run(&at, &cmd, prompter.as_mut()),
    }
}

fn main() {
    // `COMPLETE=zsh yajna` prints the shell's hook; the shell then asks for candidates here
    clap_complete::CompleteEnv::with_factory(cli::command).complete();
    // `yajna tree | head` must not panic when the reader goes away: die quietly on EPIPE.
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    match run() {
        Ok(code) => std::process::exit(code),
        Err(msg) => {
            // a mistake on the command line that only the notebook could show
            let usage = msg.contains(out::USAGE);
            eprintln!("error: {}", msg.replace(out::USAGE, ""));
            std::process::exit(if usage { 2 } else { 1 });
        }
    }
}
