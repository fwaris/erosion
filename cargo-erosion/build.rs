use std::{path::Path, process::Command};

fn git(args: &[&str]) -> String {
    let output = Command::new("git")
        .args(args)
        .output()
        .expect("Git is required");
    assert!(
        output.status.success(),
        "Install cargo-erosion from its Git repository"
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn main() {
    let head = git(&["rev-parse", "--git-path", "HEAD"]);
    println!("cargo:rerun-if-changed={head}");
    if let Ok(reference) = std::fs::read_to_string(&head) {
        if let Some(name) = reference.trim().strip_prefix("ref: ") {
            for file in [
                git(&["rev-parse", "--git-path", name]),
                git(&["rev-parse", "--git-path", "packed-refs"]),
            ] {
                if Path::new(&file).exists() {
                    println!("cargo:rerun-if-changed={file}");
                }
            }
        }
    }
    println!(
        "cargo:rustc-env=EROSION_REV={}",
        git(&["rev-parse", "--verify", "HEAD"])
    );
}
