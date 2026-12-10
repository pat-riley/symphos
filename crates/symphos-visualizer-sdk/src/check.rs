use std::{fs::File, io::Read, process::ExitCode};
use symphos_visualizer_sdk::{MAX_MANIFEST_BYTES, PackageManifest};
fn check() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let file = args
        .next()
        .ok_or("Usage: symphos-visualizer-check <manifest.json>")?;
    if args.next().is_some() {
        return Err("Expected one manifest path".into());
    }
    let mut bytes = Vec::new();
    File::open(file)
        .map_err(|e| e.to_string())?
        .take((MAX_MANIFEST_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let package = PackageManifest::parse(&bytes)?;
    println!(
        "Valid manifest: {} {} · {} visualizers · {:?}",
        package.id,
        package.version,
        package.visualizers.len(),
        package.runtime
    );
    println!("Metadata validation only; no code was loaded, trusted, installed or licensed.");
    Ok(())
}
fn main() -> ExitCode {
    match check() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
