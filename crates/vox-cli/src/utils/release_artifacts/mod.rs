//! Release archives and SHA-256 checksum lines for `vox ci release-build` + `vox compile`.
//!
//! Layout: executable members at the archive root, no directories. Most archives hold one
//! program; the `vox` release archive holds `vox` and `vox-orchestrator-d`.

use anyhow::{Context, Result};
use flate2::Compression;
use flate2::write::GzEncoder;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;
use std::path::Path;
use tar::Builder;
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

/// Windows MSVC-style triple detection for archive format (.zip vs .tar.gz).
pub fn is_windows_target(target: &str) -> bool {
    target.contains("windows")
}

pub fn artifact_extension(target: &str) -> &'static str {
    if is_windows_target(target) {
        "zip"
    } else {
        "tar.gz"
    }
}

pub fn artifact_filename(name: &str, version: &str, target: &str) -> String {
    format!("{name}-{version}-{target}.{}", artifact_extension(target))
}

/// Write a `.tar.gz` holding each `(file, member name)` pair at the archive root.
pub fn package_tar_gz(members: &[(&Path, &str)], artifact_path: &Path) -> Result<()> {
    let artifact = File::create(artifact_path)
        .with_context(|| format!("create archive {}", artifact_path.display()))?;
    let encoder = GzEncoder::new(artifact, Compression::default());
    let mut tar = Builder::new(encoder);
    for (binary_path, member) in members {
        tar.append_path_with_name(binary_path, member)
            .with_context(|| format!("add {} to tar", binary_path.display()))?;
    }
    tar.finish().context("finish tar archive")?;
    Ok(())
}

/// Write a `.zip` holding each `(file, member name)` pair at the archive root.
pub fn package_zip(members: &[(&Path, &str)], artifact_path: &Path) -> Result<()> {
    let artifact = File::create(artifact_path)
        .with_context(|| format!("create archive {}", artifact_path.display()))?;
    let mut zip = zip::ZipWriter::new(artifact);
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .unix_permissions(0o755);
    for (binary_path, member) in members {
        zip.start_file(*member, options)
            .context("start zip file entry")?;
        let mut src = File::open(binary_path)
            .with_context(|| format!("open binary for zipping {}", binary_path.display()))?;
        std::io::copy(&mut src, &mut zip)
            .with_context(|| format!("add {} to zip", binary_path.display()))?;
    }
    zip.finish().context("finish zip archive")?;
    Ok(())
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0_u8; 8192];
    loop {
        let n = file
            .read(&mut buf)
            .with_context(|| format!("read {}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn checksum_line(sha256_hex: &str, filename: &str) -> String {
    format!("{sha256_hex}  {filename}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artifact_filename_contract_is_stable() {
        assert_eq!(
            artifact_filename("myapp", "v1.2.3", "x86_64-pc-windows-msvc"),
            "myapp-v1.2.3-x86_64-pc-windows-msvc.zip"
        );
        assert_eq!(
            artifact_filename("myapp", "v1.2.3", "x86_64-unknown-linux-gnu"),
            "myapp-v1.2.3-x86_64-unknown-linux-gnu.tar.gz"
        );
    }

    /// `(name, executable)` of every member of an archive.
    fn members(archive: &Path) -> Vec<(String, bool)> {
        let file = File::open(archive).expect("open");
        if archive.extension().is_some_and(|e| e == "zip") {
            let mut zip = zip::ZipArchive::new(file).expect("zip");
            (0..zip.len())
                .map(|i| {
                    let entry = zip.by_index(i).expect("entry");
                    let mode = entry.unix_mode().expect("mode");
                    (entry.name().expect("name").to_string(), mode & 0o111 != 0)
                })
                .collect()
        } else {
            tar::Archive::new(flate2::read::GzDecoder::new(file))
                .entries()
                .expect("entries")
                .map(|entry| {
                    let entry = entry.expect("entry");
                    let name = entry.path().expect("path").display().to_string();
                    let mode = entry.header().mode().expect("mode");
                    (name, mode & 0o111 != 0)
                })
                .collect()
        }
    }

    #[test]
    fn archives_hold_both_programs_at_the_root_and_executable() {
        let dir = tempfile::tempdir().expect("tmp");
        let program = dir.path().join("program");
        std::fs::write(&program, "bytes").expect("write");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755))
                .expect("chmod");
        }
        let pairs = [
            (program.as_path(), "vox"),
            (program.as_path(), "vox-orchestrator-d"),
        ];
        let tar_gz = dir.path().join("vox.tar.gz");
        package_tar_gz(&pairs, &tar_gz).expect("tar");
        let zip = dir.path().join("vox.zip");
        package_zip(&pairs, &zip).expect("zip");

        for archive in [&tar_gz, &zip] {
            let found = members(archive);
            let names: Vec<&str> = found.iter().map(|(name, _)| name.as_str()).collect();
            assert_eq!(names, ["vox", "vox-orchestrator-d"], "{archive:?}");
            #[cfg(unix)]
            assert!(found.iter().all(|(_, exec)| *exec), "{found:?}");
        }
    }

    #[test]
    fn checksum_manifest_line_format() {
        let line = checksum_line("deadbeef", "app-v1.tar.gz");
        assert_eq!(line, "deadbeef  app-v1.tar.gz\n");
    }
}
