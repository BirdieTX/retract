//! A small test program. It starts the back end and prints the status.
//!
//!     retract-status           use the test data
//!     retract-status --real    use your real records

use std::env;
use std::process::ExitCode;

use retract_core::{Backend, Mode, Result, Status};

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let real = match arguments.as_slice() {
        [] => false,
        [flag] if flag == "--real" => true,
        _ => {
            eprintln!("Usage: retract-status [--real]");
            return ExitCode::from(2);
        }
    };

    match run(real) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(real: bool) -> Result<()> {
    let mode = if real { Mode::Real } else { Mode::test()? };
    match &mode {
        Mode::Test { data_dir } => println!("TEST MODE: {}\n", data_dir.display()),
        Mode::Real => println!("Real records\n"),
    }

    let status = Backend::start(mode)?.status()?;
    print_status(&status);
    Ok(())
}

fn print_status(status: &Status) {
    let name = if status.is_set_up() {
        &status.name
    } else {
        "(not set up)"
    };
    println!("Name:      {name}");
    println!(
        "Brokers:   {} ({} with an email address)",
        status.brokers_known, status.brokers_with_email
    );
    println!("Requests:  {}", status.requests);
    for (state, count) in &status.by_state {
        println!("  {state}: {count}");
    }
    println!("Overdue:   {}", status.overdue);
}
