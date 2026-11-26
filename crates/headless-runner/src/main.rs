//! Headless runner. Stage 0 stub: parses the command line and reports the spike value.
//! Seed sweeps (`sweep --seeds N --years N`) arrive with the galaxy sim.

use std::process::ExitCode;

/// A parsed runner command.
#[derive(Debug, PartialEq, Eq)]
enum Command {
    /// Print the sim spike value.
    Spike,
    /// Print usage.
    Help,
}

fn parse(args: &[String]) -> Result<Command, String> {
    match args.first().map(String::as_str) {
        None | Some("spike") => Ok(Command::Spike),
        Some("help" | "--help" | "-h") => Ok(Command::Help),
        Some(other) => Err(format!("unknown command `{other}`; try `help`")),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse(&args) {
        Ok(Command::Spike) => {
            println!("spike_value(100) = {}", sim_core::spike_value(100));
            ExitCode::SUCCESS
        }
        Ok(Command::Help) => {
            println!("usage: headless-runner [spike | help]");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Command, parse};

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn parse_no_args_is_spike() {
        assert_eq!(parse(&[]), Ok(Command::Spike));
    }

    #[test]
    fn parse_help_flag_is_help() {
        assert_eq!(parse(&args(&["--help"])), Ok(Command::Help));
    }

    #[test]
    fn parse_unknown_command_is_error() {
        assert!(parse(&args(&["sweep"])).is_err());
    }
}
