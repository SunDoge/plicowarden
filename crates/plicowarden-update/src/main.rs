//! Explicit portable updates. Never run downloaded code or mutate the installed copy.
#![forbid(unsafe_code)]

use semver::Version;
use sha2::{Digest, Sha256};
use snafu::{ResultExt, Whatever, whatever};
use std::{
    fs::File,
    io,
    path::{Path, PathBuf},
    process::Command,
};

const REPO: &str = "SunDoge/plicowarden";
const SIGNER: &str = "SunDoge/plicowarden/.github/workflows/release-publish.yml";

fn newer(current: &str, tag: &str) -> bool {
    let Some(version) = tag.strip_prefix('v').and_then(|v| Version::parse(v).ok()) else {
        return false;
    };
    version.pre.is_empty()
        && version.build.is_empty()
        && Version::parse(current)
            .is_ok_and(|old| old.pre.is_empty() && old.build.is_empty() && version > old)
}

// gh verifies the signature, workflow identity and digest. Bind that digest to
// the requested version pair and platform even in a multi-subject attestation.
fn matches_subject(report: &serde_json::Value, name: &str, digest: &str) -> bool {
    report.as_array().is_some_and(|entries| {
        entries.iter().any(|entry| {
            entry
                .pointer("/verificationResult/statement/subject")
                .and_then(|v| v.as_array())
                .is_some_and(|subjects| {
                    subjects.iter().any(|subject| {
                        subject["name"] == name && subject["digest"]["sha256"] == digest
                    })
                })
        })
    })
}

fn verify(patch: &Path, name: &str) -> Result<(), Whatever> {
    let result = Command::new("gh")
        .args(["attestation", "verify"])
        .arg(patch)
        .args([
            "--repo",
            REPO,
            "--signer-workflow",
            SIGNER,
            "--source-ref",
            "refs/heads/main",
            "--format",
            "json",
        ])
        .output()
        .whatever_context("run GitHub CLI to verify provenance")?;
    if !result.status.success() {
        whatever!("GitHub could not verify the release attestation");
    }
    let report =
        serde_json::from_slice(&result.stdout).whatever_context("invalid attestation report")?;
    let mut hash = Sha256::new();
    io::copy(
        &mut File::open(patch).whatever_context("read patch")?,
        &mut hash,
    )
    .whatever_context("hash patch")?;
    if !matches_subject(&report, name, &format!("{:x}", hash.finalize())) {
        whatever!("attested patch does not match the requested update");
    }
    Ok(())
}

#[derive(usage_rs::Cli)]
#[usage(about = "Verify and stage a Plicowarden portable release without installing it")]
struct Options {
    /// Exact original portable executable or macOS .app directory.
    #[usage(long)]
    base: PathBuf,
    /// Original release tag, for example v0.1.6.
    #[usage(long)]
    from: String,
    /// Newer stable release tag.
    #[usage(long)]
    to: String,
    /// Release target, for example linux-x86_64.
    #[usage(long)]
    platform: String,
}

fn main() -> Result<(), Whatever> {
    let Options {
        base,
        from,
        to: tag,
        platform,
    } = Options::parse();
    let Some(current) = from.strip_prefix('v') else {
        whatever!("expected a vMAJOR.MINOR.PATCH base tag");
    };
    if !newer(current, &tag) {
        whatever!("expected a stable vMAJOR.MINOR.PATCH newer than {from}");
    }
    let output = match platform.as_str() {
        "linux-x86_64" => "plicowarden",
        "windows-x86_64" => "plicowarden.exe",
        "macos-arm64" | "macos-x86_64" => "Plicowarden.app",
        _ => whatever!("unsupported portable platform"),
    };
    let name = format!("plicowarden-{tag}-{platform}-from-v{current}.avdelta");
    let dir = tempfile::Builder::new()
        .prefix(&format!("plicowarden-{tag}-"))
        .tempdir_in(".")
        .whatever_context("create private update directory")?;
    if !Command::new("gh")
        .args([
            "release",
            "download",
            &tag,
            "--repo",
            REPO,
            "--pattern",
            &name,
            "--dir",
        ])
        .arg(dir.path())
        .status()
        .whatever_context("install and authenticate GitHub CLI (gh) first")?
        .success()
    {
        whatever!("could not download {name}");
    }
    let patch = dir.path().join(&name);
    verify(&patch, &name)?;
    let destination = dir.path().join(output);
    if let Err(err) = anvix_delta::apply(base, &patch, &destination) {
        whatever!("cannot restore update from this installation: {err:#}");
    }
    std::fs::remove_file(patch).whatever_context("remove temporary patch")?;
    println!(
        "Verified update staged at {}",
        dir.keep().join(output).display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_upgrades_only() {
        assert!(newer("0.1.9", "v0.1.10"));
        for invalid in [
            "v0.1.9",
            "v0.1.8",
            "v0.2.0-rc.1",
            "v0.2.0+dev",
            "v0.2.0/*",
            "main",
        ] {
            assert!(!newer("0.1.9", invalid));
        }
    }

    #[test]
    fn digest_and_name_must_belong_to_the_same_signed_subject() {
        let report = serde_json::json!([{"verificationResult":{"statement":{"subject":[
            {"name":"a", "digest":{"sha256":"aaa"}}, {"name":"b", "digest":{"sha256":"bbb"}}
        ]}}}]);
        assert!(matches_subject(&report, "b", "bbb"));
        assert!(!matches_subject(&report, "a", "bbb"));
        assert!(!matches_subject(&serde_json::Value::Null, "b", "bbb"));
    }
}
