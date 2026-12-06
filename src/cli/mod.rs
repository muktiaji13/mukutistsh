pub mod commands;
pub mod parser;

use std::process::ExitCode;

use clap::Parser;

use crate::cli::commands::{dispatch, run_embedded_bundle};
use crate::cli::parser::Cli;
use crate::utilities::bundler::detect_current_exe_bundle;

pub fn run_from_env() -> ExitCode {
    if let Some(bundle) = detect_current_exe_bundle() {
        return match run_embedded_bundle(bundle) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("[Mukti Error] {err}");
                ExitCode::from(err.exit_code().clamp(1, 255) as u8)
            }
        };
    }

    let cli = Cli::parse();
    match dispatch(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("[Mukti Error] {err}");
            let code = err.exit_code().clamp(1, 255) as u8;
            ExitCode::from(code)
        }
    }
}
