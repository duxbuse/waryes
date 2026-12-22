//! Read only the files emitted by package.py. Never use an archive path on disk.
use std::{
    fs::File,
    io::{self, Read, Write},
    path::Path,
};

const MAX_EXECUTABLE: u64 = 256 * 1024 * 1024;
const MAX_DOCUMENT: u64 = 16 * 1024 * 1024;
const TAR_RECORD: u64 = 20 * 512;

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Unexpected update archive contents",
    )
}

pub(super) fn extract(file: File, dest: &Path, version: &str, windows: bool) -> io::Result<()> {
    let platform = if windows { "windows" } else { "linux" };
    let root = format!("stellar-siege-{version}-{platform}-x64/");
    let executable = if windows {
        "stellar-siege.exe"
    } else {
        "stellar-siege"
    };
    let files = [
        executable,
        "START-HERE.txt",
        "THIRD-PARTY.txt",
        "LICENSE-DejaVu.txt",
    ];
    let mut wrote = 0;
    let mut saw_root = false;
    let mut stage = |path: &[u8], directory: bool, size: u64, input: &mut dyn Read| {
        if directory {
            let root_name = root.trim_end_matches('/').as_bytes();
            if saw_root || size != 0 || path.strip_suffix(b"/").unwrap_or(path) != root_name {
                return Err(invalid());
            }
            saw_root = true;
            return Ok(());
        }
        let leaf = path.strip_prefix(root.as_bytes()).ok_or_else(invalid)?;
        let name = files
            .into_iter()
            .find(|name| name.as_bytes() == leaf)
            .ok_or_else(invalid)?;
        let is_binary = name == executable;
        let limit = if is_binary {
            MAX_EXECUTABLE
        } else {
            MAX_DOCUMENT
        };
        if size == 0 || size > limit {
            return Err(invalid());
        }
        let mut source = input.take(size + 1);
        let magic: &[u8] = match (is_binary, windows) {
            (true, true) => b"MZ",
            (true, false) => b"\x7fELF",
            _ => b"",
        };
        let mut prefix = [0; 4];
        source.read_exact(&mut prefix[..magic.len()])?;
        if &prefix[..magic.len()] != magic {
            return Err(invalid());
        }
        // create_new also rejects duplicate files and existing symlinks in staging.
        let mut output = File::create_new(dest.join(name))?;
        output.write_all(magic)?;
        if io::copy(&mut source, &mut output)? + magic.len() as u64 != size {
            return Err(invalid());
        }
        #[cfg(unix)]
        if is_binary && !windows {
            use std::os::unix::fs::PermissionsExt;
            output.set_permissions(std::fs::Permissions::from_mode(0o755))?;
        }
        output.sync_all()?;
        wrote += 1;
        Ok(())
    };
    if windows {
        let mut archive = zip::ZipArchive::new(file)?;
        if archive.has_duplicate_names() {
            return Err(invalid());
        }
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index)?;
            let mode = entry.unix_mode().unwrap_or(0) & 0o170000;
            let expected_mode = if entry.is_dir() { 0o040000 } else { 0o100000 };
            if mode != 0 && mode != expected_mode {
                return Err(invalid());
            }
            let path = entry.name_raw().to_vec();
            stage(&path, entry.is_dir(), entry.size(), &mut entry)?;
        }
    } else {
        let gzip = flate2::read::GzDecoder::new(file);
        // Bound metadata and padding too, including any PAX extension headers.
        let mut archive =
            tar::Archive::new(gzip.take(MAX_EXECUTABLE + 3 * MAX_DOCUMENT + 1024 * 1024));
        for entry in archive.entries()? {
            let mut entry = entry?;
            let kind = entry.header().entry_type();
            if !kind.is_file() && !kind.is_dir() {
                return Err(invalid());
            }
            let path = entry.path_bytes().into_owned();
            stage(&path, kind.is_dir(), entry.size(), &mut entry)?;
        }
        // tar stops at the first zero block. Read the padding to verify gzip's CRC.
        let mut padding = Vec::new();
        let mut remaining = archive.into_inner();
        remaining
            .by_ref()
            .take(TAR_RECORD + 1)
            .read_to_end(&mut padding)?;
        if remaining.limit() == 0
            || padding.len() as u64 > TAR_RECORD
            || padding.iter().any(|byte| *byte != 0)
        {
            return Err(invalid());
        }
    }
    if wrote != files.len() {
        return Err(invalid());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Seek, Write};

    const DOCS: [&str; 3] = ["START-HERE.txt", "THIRD-PARTY.txt", "LICENSE-DejaVu.txt"];
    const VERSION: &str = "0.5.1";

    fn windows_zip(binary: &str, magic: &[u8], link: bool) -> File {
        let root = "stellar-siege-0.5.1-windows-x64/";
        let mut zip = zip::ZipWriter::new(tempfile::tempfile().unwrap());
        let options = zip::write::SimpleFileOptions::default();
        zip.add_directory(root, options).unwrap();
        for name in DOCS {
            zip.start_file(format!("{root}{name}"), options).unwrap();
            zip.write_all(b"doc").unwrap();
        }
        let name = format!("{root}{binary}");
        if link {
            zip.add_symlink(name, "MZtarget", options).unwrap();
        } else {
            zip.start_file(name, options).unwrap();
            zip.write_all(magic).unwrap();
        }
        let mut file = zip.finish().unwrap();
        file.rewind().unwrap();
        file
    }

    fn linux_tar(docs: &[&str]) -> File {
        let root = "stellar-siege-0.5.1-linux-x64";
        let gzip = flate2::write::GzEncoder::new(
            tempfile::tempfile().unwrap(),
            flate2::Compression::fast(),
        );
        let mut tar = tar::Builder::new(gzip);
        let mut entry = tar::Header::new_gnu();
        entry.set_entry_type(tar::EntryType::Directory);
        entry.set_size(0);
        tar.append_data(&mut entry, root, &[][..]).unwrap();
        entry.set_entry_type(tar::EntryType::Regular);
        for name in ["stellar-siege"].iter().chain(docs) {
            let body: &[u8] = if *name == "stellar-siege" {
                b"\x7fELFtest"
            } else {
                b"doc"
            };
            entry.set_size(body.len() as u64);
            tar.append_data(&mut entry, format!("{root}/{name}"), body)
                .unwrap();
        }
        let mut file = tar.into_inner().unwrap().finish().unwrap();
        file.rewind().unwrap();
        file
    }

    #[test]
    fn flattens_both_release_formats_into_staging() {
        for (windows, file, binary, data) in [
            (
                true,
                windows_zip("stellar-siege.exe", b"MZtest", false),
                "stellar-siege.exe",
                &b"MZtest"[..],
            ),
            (
                false,
                linux_tar(&DOCS),
                "stellar-siege",
                &b"\x7fELFtest"[..],
            ),
        ] {
            let dir = tempfile::tempdir().unwrap();
            extract(file, dir.path(), VERSION, windows).unwrap();
            assert_eq!(std::fs::read(dir.path().join(binary)).unwrap(), data);
            for doc in DOCS {
                assert_eq!(std::fs::read(dir.path().join(doc)).unwrap(), b"doc");
            }
        }
    }

    #[test]
    fn rejects_links_traversal_and_invalid_executables() {
        for file in [
            windows_zip("stellar-siege.exe", b"", true),
            windows_zip("../stellar-siege.exe", b"MZtest", false),
            windows_zip("stellar-siege.exe", b"html", false),
        ] {
            let dir = tempfile::tempdir().unwrap();
            assert!(extract(file, dir.path(), VERSION, true).is_err());
            assert!(!dir.path().join("stellar-siege.exe").exists());
        }
    }

    #[test]
    fn rejects_wrong_version_duplicate_missing_or_truncated_contents() {
        let truncated = linux_tar(&DOCS);
        truncated
            .set_len(truncated.metadata().unwrap().len() - 4)
            .unwrap();
        for (file, version) in [
            (linux_tar(&DOCS), "0.5.2"),
            (linux_tar(&[DOCS[0], DOCS[0], DOCS[2]]), VERSION),
            (linux_tar(&DOCS[..2]), VERSION),
            (truncated, VERSION),
        ] {
            let dir = tempfile::tempdir().unwrap();
            assert!(extract(file, dir.path(), version, false).is_err());
        }
    }
}
