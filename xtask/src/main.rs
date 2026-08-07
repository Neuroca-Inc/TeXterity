#![forbid(unsafe_code)]
//! Developer quality and release gates for TeXterity.

mod architecture;
mod cli;
mod content;
mod corpus;
mod fuzz;
mod native;
mod release;
mod runner;

use std::process::ExitCode;

use cli::{Cli, ParseResult};

fn main() -> ExitCode {
    let arguments = std::env::args_os();
    match Cli::parse(arguments) {
        Ok(ParseResult::Help) => {
            print!("{}", Cli::usage());
            ExitCode::SUCCESS
        }
        Ok(ParseResult::Run(cli)) => match runner::run(&cli) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("xtask failed: {error:#}");
                ExitCode::FAILURE
            }
        },
        Err(error) => {
            eprintln!("error: {error}\n\n{}", Cli::usage());
            ExitCode::from(2)
        }
    }
}
