//! Installation runs only on the last, explicit restart click.
use std::{fs, io, path::Path, process::Command};

const DOCS: [&str; 3] = ["START-HERE.txt", "THIRD-PARTY.txt", "LICENSE-DejaVu.txt"];
const BINARY: &str = if cfg!(windows) {
    "stellar-siege.exe"
} else {
    "stellar-siege"
};

pub(super) struct Staged {
    exe: std::path::PathBuf,
    dir: tempfile::TempDir,
}

impl Staged {
    pub(super) fn new() -> Result<Self, &'static str> {
        let exe = std::env::current_exe().map_err(|_| "Game path unavailable")?;
        let folder = exe.parent().ok_or("Game path unavailable")?;
        if exe.file_name() != Some(BINARY.as_ref()) || !packaged(folder) {
            return Err("Extract the full release");
        }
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

fn packaged(folder: &Path) -> bool {
    DOCS.into_iter().chain([BINARY]).all(|name| {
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
    let folder = exe
        .parent()
        .ok_or_else(|| io::Error::other("Missing game directory"))?;
    if !packaged(folder) || !packaged(stage) {
        return Err(io::Error::other("Incomplete game package"));
    }
    // Windows may have to move the running executable before replacing it.
    // Back up the four release files before changing any of them.
    let previous = stage.join("previous");
    fs::create_dir(&previous)?;
    for name in DOCS.into_iter().chain([BINARY]) {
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
        for name in DOCS {
            fs::rename(stage.join(name), folder.join(name))?;
            changed.push(name);
        }
        changed.push(BINARY);
        replace(&stage.join(BINARY))?;
        restart(exe)
    })();
    if result.is_err() {
        let mut failed = None;
        for name in changed.into_iter().rev() {
            if let Err(error) = fs::rename(previous.join(name), folder.join(name)) {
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

    #[test]
    fn keeps_the_old_package_if_replace_or_restart_fails() {
        for failure in ["locked", "replace", "restart", "none"] {
            let game = tempfile::tempdir().unwrap();
            let stage = tempfile::tempdir_in(game.path()).unwrap();
            for name in DOCS.into_iter().chain([BINARY]) {
                fs::write(game.path().join(name), b"old").unwrap();
                fs::write(stage.path().join(name), b"new").unwrap();
            }
            let decks = game.path().join("custom-decks");
            fs::write(&decks, b"mine").unwrap();
            let exe = game.path().join(BINARY);
            let result = apply(
                &exe,
                stage.path(),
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
            for name in DOCS.into_iter().chain([BINARY]) {
                assert_eq!(
                    fs::read(game.path().join(name)).unwrap(),
                    if result.is_ok() { b"new" } else { b"old" }
                );
            }
            assert_eq!(fs::read(decks).unwrap(), b"mine");
        }
    }

    #[test]
    fn a_blocked_restore_keeps_the_backup_but_still_restores_documents() {
        let game = tempfile::tempdir().unwrap();
        let stage = tempfile::tempdir_in(game.path()).unwrap();
        for name in DOCS.into_iter().chain([BINARY]) {
            fs::write(game.path().join(name), b"old").unwrap();
            fs::write(stage.path().join(name), b"new").unwrap();
        }
        let exe = game.path().join(BINARY);
        let result = apply(
            &exe,
            stage.path(),
            |_| {
                fs::remove_file(&exe)?;
                fs::create_dir(&exe)?;
                Err(io::Error::other("Blocked"))
            },
            |_| panic!("must not start an incomplete update"),
        );
        assert!(result.is_err());
        for name in DOCS {
            assert_eq!(fs::read(game.path().join(name)).unwrap(), b"old");
        }
        assert_eq!(
            fs::read(stage.path().join("previous").join(BINARY)).unwrap(),
            b"old"
        );
    }
}
