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
mod hash;
mod history;
mod import;
mod index;
mod init;
mod keeper;
mod large;
mod learn;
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
mod sections;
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

use crate::commands::Place;

fn run() -> Result<i32, String> {
    let args = cli::read(std::env::args_os()).unwrap_or_else(|e| e.exit());
    let mut prompter = tui::prompter();
    match args.cmd {
        None => tui::menu(&Place::find(args.root, args.author)?, prompter.as_mut()),
        Some(cmd) => {
            let at = Place::of(args.root, args.author, &cmd)?;
            commands::run(&at, &cmd, prompter.as_mut())
        }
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
    index::listen_for_damage();
    let done = run();
    // the answer was made of what could be read
    if index::mend_opened() {
        let said = "what was printed may lack something, since the index was damaged: run it again";
        std::process::exit(
            done.err()
                .map_or_else(|| out::error(said), |msg| out::error(&msg)),
        );
    }
    match done {
        Ok(code) => std::process::exit(code),
        Err(msg) => {
            std::process::exit(out::error(&msg));
        }
    }
}
