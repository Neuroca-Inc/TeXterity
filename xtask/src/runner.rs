//! Command orchestration and external quality processes.

use std::path::{Path, PathBuf};
use std::process::Command as ProcessCommand;

use anyhow::{Context, Result};

use crate::architecture;
use crate::cli::{Cli, Command};
use crate::{content, corpus, fuzz, release};

/// Executes one parsed developer command.
pub fn run(cli: &Cli) -> Result<()> {
    let root = workspace_root(&cli.workspace_root)?;
    match cli.command {
        Command::ValidateContent => {
            run_content(&root, cli.release)?;
        }
        Command::VerifyCorpus => {
            run_corpus(&root, cli.release)?;
        }
        Command::CheckArchitecture => {
            run_architecture(&root)?;
            if cli.release {
                run_content(&root, true)?;
                run_corpus(&root, true)?;
            }
        }
        Command::RenderGoldens => {
            let count = corpus::render_goldens(&root, cli.check_goldens, cli.release)?;
            let verb = if cli.check_goldens {
                "verified"
            } else {
                "wrote"
            };
            println!(
                "render-goldens: {verb} {count} corpus SVGs plus family PNG/hit-overlay fixture pairs"
            );
        }
        Command::FuzzSmoke => run_fuzz(cli.release)?,
        Command::ReleaseVersion => println!("{}", release::validated_version(&root)?),
        Command::Verify => run_verify(&root, cli.release)?,
        Command::Quality => {
            run_verify(&root, cli.release)?;
            run_quality_processes(&root)?;
        }
    }
    Ok(())
}

fn workspace_root(path: &Path) -> Result<PathBuf> {
    let root = path
        .canonicalize()
        .with_context(|| format!("workspace root does not exist: {}", path.display()))?;
    if !root.join("Cargo.toml").is_file() || !root.join("crates").is_dir() {
        anyhow::bail!(
            "{} is not a TeXterity workspace root (Cargo.toml or crates/ missing)",
            root.display()
        );
    }
    Ok(root)
}

fn run_verify(root: &Path, release: bool) -> Result<()> {
    run_architecture(root)?;
    run_content(root, release)?;
    run_corpus(root, release)?;
    run_fuzz(release)?;
    if release {
        let count = corpus::render_goldens(root, true, true)?;
        println!(
            "render-goldens: verified {count} corpus SVGs plus family PNG/hit-overlay fixture pairs"
        );
    }
    if release {
        println!(
            "verify: all architecture, content, corpus, fuzz-smoke, and golden gates passed for release"
        );
    } else {
        println!("verify: all architecture, content, corpus, and fuzz-smoke gates passed");
    }
    Ok(())
}

fn run_fuzz(release: bool) -> Result<()> {
    let report = fuzz::run(if release { 4_096 } else { 1_024 })?;
    println!(
        "fuzz-smoke: {} arbitrary UTF-8 case(s), {} parsed tree(s), {} successful native layout(s); no panics",
        report.cases, report.parsed, report.laid_out
    );
    Ok(())
}

fn run_architecture(root: &Path) -> Result<()> {
    let report = architecture::check(root)?;
    report.ensure_clean()?;
    println!(
        "check-architecture: {} crate(s), {} Rust source file(s), no violations",
        report.crates_checked, report.rust_files_checked
    );
    Ok(())
}

fn run_content(root: &Path, release: bool) -> Result<()> {
    let report = content::validate(root, release)?;
    println!(
        "validate-content: {}; {} formula source(s) passed the native pipeline{}",
        report.counts.describe(),
        report.formulas_rendered,
        if release {
            "; release minima satisfied"
        } else {
            ""
        }
    );
    Ok(())
}

fn run_corpus(root: &Path, release: bool) -> Result<()> {
    let report = corpus::verify(root, release)?;
    println!(
        "verify-corpus: {}{}",
        report.describe(),
        if release {
            "; release minima satisfied"
        } else {
            ""
        }
    );
    Ok(())
}

fn run_quality_processes(root: &Path) -> Result<()> {
    run_process(root, "cargo", &["fmt", "--check"])?;
    run_process(
        root,
        "cargo",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--all-features",
            "--locked",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    run_process(
        root,
        "cargo",
        &["test", "--workspace", "--all-features", "--locked"],
    )?;
    run_process(
        root,
        "cargo",
        &[
            "doc",
            "--workspace",
            "--all-features",
            "--no-deps",
            "--locked",
        ],
    )?;
    run_process(root, "cargo", &["deny", "check"])?;
    println!("quality: format, Clippy, tests, rustdoc, licenses, and advisories passed");
    Ok(())
}

fn run_process(root: &Path, program: &str, arguments: &[&str]) -> Result<()> {
    println!("quality: running {program} {}", arguments.join(" "));
    let mut command = ProcessCommand::new(program);
    command.args(arguments).current_dir(root);
    if program == "cargo" && arguments.first() == Some(&"doc") {
        command.env("RUSTDOCFLAGS", "-D warnings");
    }
    let status = command
        .status()
        .with_context(|| format!("launch `{program} {}`", arguments.join(" ")))?;
    if !status.success() {
        anyhow::bail!(
            "quality command failed with {status}: {program} {}",
            arguments.join(" ")
        );
    }
    Ok(())
}
