//! The Linux Rust checks in the Docker build image, which `cargo xtask check`
//! runs on macOS for the code a Mac build skips (`cfg(target_os = "linux")`).
use crate::process;
use anyhow::{Context, Result};
use std::process::Command;

/// The release image's build stage, which carries the pinned Rust
/// (`doctor`'s tests check it against rust-toolchain.toml).
const DOCKERFILE: &str = include_str!("../../../../packaging/docker/Dockerfile");

fn image() -> Result<&'static str> {
    DOCKERFILE
        .lines()
        .find_map(|line| line.strip_prefix("FROM ")?.strip_suffix(" AS build"))
        .context("packaging/docker/Dockerfile has no `FROM … AS build` stage")
}

/// `cargo xtask check rust --host-only` in the build image. The container's
/// target directory and Cargo registry are Docker volumes, so Linux artifacts
/// never mix with the host's; clang is for bindgen, as in CI's `rust-linux`.
pub fn linux_checks(keep_going: bool) -> Result<Command> {
    let root = process::root()
        .to_str()
        .context("the repository path is not UTF-8")?;
    let mut script = String::from(
        "apt-get update -qq \
         && apt-get install -y -qq --no-install-recommends clang libclang-dev >/dev/null \
         && rustup component add clippy rustfmt \
         && cargo xtask check rust --host-only",
    );
    if keep_going {
        script.push_str(" --keep-going");
    }
    Ok(process::command(
        "docker",
        &[
            "run",
            "--rm",
            "--volume",
            &format!("{root}:/src"),
            "--volume",
            "prysm-linux-target:/target",
            "--volume",
            "prysm-linux-cargo:/usr/local/cargo/registry",
            "--env",
            "CARGO_TARGET_DIR=/target",
            "--workdir",
            "/src",
            image()?,
            "sh",
            "-c",
            &script,
        ],
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_image_is_the_dockerfile_build_stage() {
        let image = super::image().unwrap();
        assert!(image.starts_with("rust:"), "{image}");
    }
}
