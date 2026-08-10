//! Minimal dependency-free command-line parsing.

use std::ffi::OsString;
use std::path::PathBuf;

use anyhow::{Result, bail};

/// Developer command selected on the command line.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Command {
    ValidateContent,
    VerifyCorpus,
    CheckArchitecture,
    RenderGoldens,
    FuzzSmoke,
    ReleaseVersion,
    Verify,
    Quality,
}

impl Command {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "validate-content" => Some(Self::ValidateContent),
            "verify-corpus" => Some(Self::VerifyCorpus),
            "check-architecture" => Some(Self::CheckArchitecture),
            "render-goldens" => Some(Self::RenderGoldens),
            "fuzz-smoke" => Some(Self::FuzzSmoke),
            "release-version" => Some(Self::ReleaseVersion),
            "verify" => Some(Self::Verify),
            "quality" => Some(Self::Quality),
            _ => None,
        }
    }
}

/// Parsed invocation shared by every command.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Cli {
    pub command: Command,
    pub workspace_root: PathBuf,
    pub release: bool,
    pub check_goldens: bool,
}

/// Parsing either requests help or supplies a runnable invocation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ParseResult {
    Help,
    Run(Cli),
}

impl Cli {
    /// Parses an argument iterator including the binary name.
    pub fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<ParseResult> {
        let mut arguments = arguments.into_iter();
        let _binary = arguments.next();
        let Some(command) = arguments.next() else {
            bail!("missing command");
        };
        let command = command
            .into_string()
            .map_err(|_| anyhow::anyhow!("command is not valid UTF-8"))?;
        if matches!(command.as_str(), "-h" | "--help" | "help") {
            return Ok(ParseResult::Help);
        }
        let command = Command::parse(&command)
            .ok_or_else(|| anyhow::anyhow!("unknown command `{command}`"))?;

        let mut workspace_root = default_workspace_root();
        let mut release = false;
        let mut check_goldens = false;
        let remaining: Vec<_> = arguments.collect();
        let mut index = 0;
        while index < remaining.len() {
            let argument = remaining[index]
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("argument is not valid UTF-8"))?;
            match argument {
                "-h" | "--help" => return Ok(ParseResult::Help),
                "--release" => release = true,
                "--check" => check_goldens = true,
                "--root" => {
                    index += 1;
                    let value = remaining
                        .get(index)
                        .ok_or_else(|| anyhow::anyhow!("--root requires a path"))?;
                    workspace_root = PathBuf::from(value);
                }
                _ if argument.starts_with('-') => bail!("unknown option `{argument}`"),
                _ => bail!("unexpected positional argument `{argument}`"),
            }
            index += 1;
        }
        if check_goldens && command != Command::RenderGoldens {
            bail!("--check is valid only with render-goldens");
        }
        Ok(ParseResult::Run(Self {
            command,
            workspace_root,
            release,
            check_goldens,
        }))
    }

    /// Returns stable command help used for both success and error paths.
    pub const fn usage() -> &'static str {
        "TeXterity developer tasks\n\
\n\
Usage:\n\
  cargo run -p xtask -- <command> [--release] [--root PATH]\n\
\n\
Commands:\n\
  validate-content   Load and validate all local curriculum through native rendering\n\
  verify-corpus      Parse, lay out, map, and SVG-render the local renderer corpus\n\
  check-architecture Enforce native/offline crate and source boundaries\n\
  render-goldens     Write SVG, PNG, and hit-overlay fixtures (--check compares)\n\
  fuzz-smoke         Run bounded deterministic arbitrary-UTF-8 pipeline probes\n\
  release-version    Print Cargo's version after validating package metadata\n\
  verify             Run architecture, content, and corpus gates\n\
  quality            Run verify plus fmt, Clippy, tests, and rustdoc\n\
\n\
Options:\n\
  --release          Enforce 36/750/250/20/6/100/500 plus 36 raster families\n\
  --root PATH        Use an explicit local workspace root\n\
  --check            For render-goldens, fail instead of writing missing/different SVGs\n\
  -h, --help         Show this help\n"
    }
}

fn default_workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask manifest is directly below the workspace root")
        .to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }

    #[test]
    fn parses_release_and_explicit_root() {
        let parsed = Cli::parse(args(&[
            "xtask",
            "verify",
            "--release",
            "--root",
            "/tmp/work",
        ]))
        .expect("valid invocation");
        let ParseResult::Run(cli) = parsed else {
            panic!("expected runnable invocation");
        };
        assert_eq!(cli.command, Command::Verify);
        assert!(cli.release);
        assert_eq!(cli.workspace_root, PathBuf::from("/tmp/work"));
    }

    #[test]
    fn reports_unknown_command_and_option() {
        assert!(Cli::parse(args(&["xtask", "unknown"])).is_err());
        assert!(Cli::parse(args(&["xtask", "verify", "--wat"])).is_err());
        assert!(Cli::parse(args(&["xtask", "verify", "--check"])).is_err());
    }
}
