//! Installation runs only on the last, explicit restart click.
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    process::Command,
};

const DOCS: [(&str, &[u8]); 3] = [
    ("START-HERE.txt", b"STELLAR SIEGE    /    CONQUEST    /"),
    (
        "THIRD-PARTY.txt",
        b"Stellar Siege / Cargo dependency inventory",
    ),
    (
        "LICENSE-DejaVu.txt",
        include_bytes!("../../fonts/LICENSE-DejaVu.txt"),
    ),
];
const BINARY: &str = if cfg!(windows) {
    "stellar-siege.exe"
} else {
    "stellar-siege"
};

pub(super) struct Staged {
    exe: PathBuf,
    dir: tempfile::TempDir,
}

impl Staged {
    pub(super) fn new() -> Result<Self, &'static str> {
        Self::for_executable(std::env::current_exe().map_err(|_| "Game path unavailable")?)
    }

    fn for_executable(exe: PathBuf) -> Result<Self, &'static str> {
        let folder = game_folder(&exe).map_err(|_| "Check game executable")?;
        document_changes(folder).map_err(|_| "Check game folder")?;
        let mut staging = tempfile::Builder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            staging.permissions(fs::Permissions::from_mode(0o700));
        }
        let dir = staging
            .prefix(".stellar-update-")
            .tempdir_in(folder)
            .map_err(|_| "Folder not writable")?;
        Ok(Self { exe, dir })
    }

    pub(super) fn unpack(&self, file: fs::File, version: &str) -> Result<(), &'static str> {
        super::archive::extract(file, self.dir.path(), version, cfg!(windows))
            .map_err(|_| "Could not unpack build")
    }

    pub(super) fn restart(self) -> Result<(), &'static str> {
        apply(
            &self.exe,
            self.dir.path(),
            |new| self_replace::self_replace(new),
            |exe| Command::new(exe).spawn().map(|_| ()),
        )
        .map_err(|_| {
            if self.dir.path().join("previous").exists() {
                // Keep recovery copies if the system prevented rollback.
                let _ = self.dir.keep();
                "Check game folder"
            } else {
                "Update failed"
            }
        })
    }
}

fn game_folder(exe: &Path) -> io::Result<&Path> {
    if exe.file_name() != Some(BINARY.as_ref()) || !exe.symlink_metadata()?.is_file() {
        return Err(io::Error::other("Unexpected game executable"));
    }
    exe.parent()
        .ok_or_else(|| io::Error::other("Missing game directory"))
}

#[derive(Clone, Copy, PartialEq)]
enum Change {
    Create,
    Replace,
}

// A standalone game may share a directory with unrelated files of the same name.
// Refresh our bundled documents, fill gaps and leave other regular files alone.
fn document_changes(folder: &Path) -> io::Result<Vec<(&'static str, Change)>> {
    let mut changes = Vec::new();
    for (name, signature) in DOCS {
        let path = folder.join(name);
        let metadata = match path.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                changes.push((name, Change::Create));
                continue;
            }
            Err(e) => return Err(e),
            Ok(meta) if !meta.is_file() => return Err(io::Error::other("Unsafe document path")),
            Ok(meta) => meta,
        };
        if metadata.len() < signature.len() as u64
            || (name == "LICENSE-DejaVu.txt" && metadata.len() != signature.len() as u64)
        {
            continue;
        }
        let mut prefix = vec![0; signature.len()];
        fs::File::open(path)?.read_exact(&mut prefix)?;
        if prefix == signature {
            changes.push((name, Change::Replace));
        }
    }
    Ok(changes)
}

fn release_files() -> impl Iterator<Item = &'static str> {
    DOCS.into_iter().map(|(name, _)| name).chain([BINARY])
}

fn packaged(folder: &Path) -> bool {
    release_files().all(|name| {
        folder
            .join(name)
            .symlink_metadata()
            .is_ok_and(|m| m.is_file())
    })
}

fn apply(
    exe: &Path,
    stage: &Path,
    replace: impl FnOnce(&Path) -> io::Result<()>,
    restart: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<()> {
    let folder = game_folder(exe)?;
    if !packaged(stage) {
        return Err(io::Error::other("Incomplete game package"));
    }
    // Check again at restart, since the folder may have changed during download.
    let docs = document_changes(folder)?;
    // Windows may have to move the running executable before replacing it.
    // Back up only the files that were present before this update.
    let previous = stage.join("previous");
    fs::create_dir(&previous)?;
    for (name, change) in docs.iter().copied().chain([(BINARY, Change::Replace)]) {
        if change == Change::Create {
            continue;
        }
        let source = folder.join(name);
        let backup = previous.join(name);
        // Windows may keep every link to a running image locked until exit.
        if !(cfg!(windows) && name == BINARY) && fs::hard_link(&source, &backup).is_ok() {
            continue;
        }
        if let Err(error) = fs::copy(source, backup) {
            let _ = fs::remove_dir_all(previous);
            return Err(error);
        }
    }
    let mut changed = Vec::new();
    let result = (|| {
        for (name, change) in docs {
            let target = folder.join(name);
            match change {
                Change::Create => {
                    tempfile::TempPath::try_from_path(stage.join(name))?
                        .persist_noclobber(target)?;
                }
                Change::Replace => fs::rename(stage.join(name), target)?,
            }
            changed.push((name, change));
        }
        changed.push((BINARY, Change::Replace));
        replace(&stage.join(BINARY))?;
        restart(exe)
    })();
    if result.is_err() {
        let mut failed = None;
        for (name, change) in changed.into_iter().rev() {
            let restore = match change {
                Change::Create => fs::remove_file(folder.join(name)),
                Change::Replace => fs::rename(previous.join(name), folder.join(name)),
            };
            if let Err(error) = restore {
                failed = Some(error);
            }
        }
        if let Some(error) = failed {
            return Err(error);
        }
        fs::remove_dir_all(previous)?;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage_update(exe: &Path) -> Staged {
        let stage = Staged::for_executable(exe.to_owned()).unwrap();
        for name in release_files() {
            fs::write(stage.dir.path().join(name), b"new").unwrap();
        }
        stage
    }

    #[test]
    fn updates_a_standalone_executable_and_installs_the_bundled_documents() {
        let game = tempfile::tempdir().unwrap();
        let exe = game.path().join(BINARY);
        fs::write(&exe, b"old").unwrap();
        let stage = stage_update(&exe);
        for (name, _) in DOCS {
            assert!(!game.path().join(name).exists());
        }
        apply(
            &exe,
            stage.dir.path(),
            |new| fs::rename(new, &exe),
            |path| {
                assert_eq!(fs::read(path)?, b"new");
                for (name, _) in DOCS {
                    assert_eq!(fs::read(game.path().join(name))?, b"new");
                }
                Ok(())
            },
        )
        .unwrap();
    }

    #[test]
    fn keeps_the_old_package_if_replace_or_restart_fails() {
        for failure in ["locked", "replace", "restart", "none"] {
            for present in 0..(1 << DOCS.len()) {
                let game = tempfile::tempdir().unwrap();
                let exe = game.path().join(BINARY);
                fs::write(&exe, b"old").unwrap();
                let was_present = |index: usize| present & (1 << index) != 0;
                for (index, (name, body)) in DOCS.into_iter().enumerate() {
                    if was_present(index) {
                        fs::write(game.path().join(name), body).unwrap();
                    }
                }
                let decks = game.path().join("custom-decks");
                fs::write(&decks, b"mine").unwrap();
                let stage = stage_update(&exe);
                let result = apply(
                    &exe,
                    stage.dir.path(),
                    |new| {
                        if failure == "locked" {
                            return Err(io::Error::other("Executable is locked"));
                        }
                        fs::remove_file(&exe)?;
                        if failure == "replace" {
                            return Err(io::Error::other("No disk space"));
                        }
                        fs::rename(new, &exe)
                    },
                    |path| {
                        assert_eq!(fs::read(path).unwrap(), b"new");
                        if failure == "restart" {
                            return Err(io::Error::other("Failed to launch"));
                        }
                        Ok(())
                    },
                );
                assert_eq!(result.is_ok(), failure == "none");
                assert_eq!(
                    fs::read(&exe).unwrap(),
                    if result.is_ok() { b"new" } else { b"old" }
                );
                for (index, (name, body)) in DOCS.into_iter().enumerate() {
                    let path = game.path().join(name);
                    if result.is_ok() {
                        assert_eq!(fs::read(path).unwrap(), b"new");
                    } else if was_present(index) {
                        assert_eq!(fs::read(path).unwrap(), body);
                    } else {
                        assert!(!path.try_exists().unwrap());
                    }
                }
                assert_eq!(fs::read(decks).unwrap(), b"mine");
                assert!(!stage.dir.path().join("previous").exists() || result.is_ok());
            }
        }
    }

    #[test]
    fn leaves_unrelated_documents_alone_even_if_added_during_download() {
        let game = tempfile::tempdir().unwrap();
        let exe = game.path().join(BINARY);
        fs::write(&exe, b"old").unwrap();
        let guide = game.path().join("START-HERE.txt");
        let inventory = game.path().join("THIRD-PARTY.txt");
        let personal = b"These are instructions for a different program installed here.";
        fs::write(&guide, personal).unwrap();
        let stage = stage_update(&exe);
        fs::write(&inventory, b"mine").unwrap();
        apply(
            &exe,
            stage.dir.path(),
            |new| fs::rename(new, &exe),
            |_| Ok(()),
        )
        .unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"new");
        assert_eq!(fs::read(guide).unwrap(), personal);
        assert_eq!(fs::read(inventory).unwrap(), b"mine");
        assert_eq!(
            fs::read(game.path().join("LICENSE-DejaVu.txt")).unwrap(),
            b"new"
        );
    }

    fn assert_rejected_without_changes(stage: &Staged) {
        let unexpected = |_: &Path| panic!("should not replace or launch the executable");
        assert!(apply(&stage.exe, stage.dir.path(), unexpected, unexpected).is_err());
        assert_eq!(fs::read(&stage.exe).unwrap(), b"old");
        assert!(!stage.exe.with_file_name("START-HERE.txt").exists());
    }

    #[test]
    fn rejects_invalid_executables_and_incomplete_downloads() {
        let game = tempfile::tempdir().unwrap();
        let exe = game.path().join(BINARY);
        assert!(Staged::for_executable(exe.clone()).is_err());
        let other = game.path().join("other.exe");
        fs::write(&other, b"mine").unwrap();
        assert!(Staged::for_executable(other).is_err());
        fs::write(&exe, b"old").unwrap();
        let stage = stage_update(&exe);
        fs::remove_file(stage.dir.path().join("THIRD-PARTY.txt")).unwrap();
        assert_rejected_without_changes(&stage);
    }

    #[test]
    fn rechecks_document_paths_before_replacing_any_files() {
        let game = tempfile::tempdir().unwrap();
        let exe = game.path().join(BINARY);
        fs::write(&exe, b"old").unwrap();
        let stage = stage_update(&exe);
        fs::create_dir(game.path().join("THIRD-PARTY.txt")).unwrap();
        assert!(Staged::for_executable(exe.clone()).is_err());
        assert_rejected_without_changes(&stage);
    }

    #[cfg(unix)]
    #[test]
    fn a_dangling_link_is_not_a_missing_document() {
        let game = tempfile::tempdir().unwrap();
        let exe = game.path().join(BINARY);
        fs::write(&exe, b"old").unwrap();
        let link = game.path().join("START-HERE.txt");
        std::os::unix::fs::symlink("absent", &link).unwrap();
        assert!(Staged::for_executable(exe).is_err());
        assert!(link.is_symlink());
    }

    #[test]
    fn a_blocked_restore_keeps_the_backup_but_still_restores_documents() {
        let game = tempfile::tempdir().unwrap();
        let exe = game.path().join(BINARY);
        fs::write(&exe, b"old").unwrap();
        for (name, body) in DOCS {
            fs::write(game.path().join(name), body).unwrap();
        }
        let stage = stage_update(&exe);
        let result = apply(
            &exe,
            stage.dir.path(),
            |_| {
                fs::remove_file(&exe)?;
                fs::create_dir(&exe)?;
                Err(io::Error::other("Blocked"))
            },
            |_| panic!("must not start an incomplete update"),
        );
        assert!(result.is_err());
        for (name, body) in DOCS {
            assert_eq!(fs::read(game.path().join(name)).unwrap(), body);
        }
        assert_eq!(
            fs::read(stage.dir.path().join("previous").join(BINARY)).unwrap(),
            b"old"
        );
    }
}
