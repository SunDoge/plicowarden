use snafu::{ResultExt, Whatever, whatever};
use std::path::PathBuf;

#[derive(usage_rs::Cli)]
#[usage(about = "Build and round-trip an Anvix release patch")]
struct Options {
    #[usage(long)]
    base: PathBuf,
    #[usage(long)]
    target: PathBuf,
    #[usage(long)]
    output: PathBuf,
}

fn main() -> Result<(), Whatever> {
    let options = Options::parse();
    let temp = tempfile::tempdir().whatever_context("create scratch directory")?;
    let patch = temp.path().join("test.avdelta");
    if let Err(err) = anvix_delta::create(
        &options.base,
        &options.target,
        &patch,
        anvix_delta::Algorithm::Zstd,
    ) {
        whatever!("delta generation failed: {err:#}");
    }
    // Apply with the same decoder used by the app. It verifies each restored file.
    if let Err(err) = anvix_delta::apply(&options.base, &patch, temp.path().join("restored")) {
        whatever!("delta verification failed: {err:#}");
    }
    std::fs::copy(patch, options.output).whatever_context("save patch")?;
    Ok(())
}
