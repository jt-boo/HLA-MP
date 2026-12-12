//! `cargo test --workspace` fails when committed code isn't formatted
//! (HM-80): the README asks for `cargo fmt --all --check`, but rounds run
//! the tests, so unformatted code slipped through twice.

use std::path::Path;
use std::process::Command;

#[test]
fn workspace_is_formatted() {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("hlamp-check sits in crates/ at the top of the workspace");

    let have_rustfmt = Command::new(&cargo)
        .args(["fmt", "--version"])
        .current_dir(workspace)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !have_rustfmt {
        println!("skipped: rustfmt isn't installed (rustup component add rustfmt)");
        return;
    }

    let out = Command::new(&cargo)
        .args(["fmt", "--all", "--check"])
        .current_dir(workspace)
        .output()
        .expect("cargo fmt runs");
    if !out.status.success() {
        let diff = String::from_utf8_lossy(&out.stdout);
        let files: Vec<&str> = diff
            .lines()
            .filter_map(|l| l.strip_prefix("Diff in "))
            .collect();
        panic!(
            "unformatted code; run `cargo fmt --all` at the top of the repo and commit.\n\
             Places:\n  {}\n\n{}{}",
            files.join("\n  "),
            diff,
            String::from_utf8_lossy(&out.stderr)
        );
    }
}
