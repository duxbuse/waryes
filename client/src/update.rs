//! On-demand updates from the public desktop releases.
mod archive;
mod install;
mod release;

use std::{
    sync::{
        Arc, Weak,
        atomic::{AtomicU8, Ordering},
    },
    thread::{Builder, JoinHandle},
};

enum Outcome {
    Checked(Option<release::Package>),
    Downloaded(String, install::Staged),
}

struct Job {
    progress: Arc<AtomicU8>,
    worker: JoinHandle<Result<Outcome, &'static str>>,
}

#[derive(Default, Debug, PartialEq)]
pub(super) enum Status {
    #[default]
    Idle,
    Checking,
    Current,
    Available(String),
    Downloading(u8),
    Ready(String),
    Failed(&'static str),
}

#[derive(Default)]
pub(super) struct Updater {
    status: Status,
    job: Option<Job>,
    package: Option<release::Package>,
    staged: Option<install::Staged>,
}

impl Updater {
    pub(super) fn status(&self) -> &Status {
        &self.status
    }

    pub(super) fn cancel(&mut self) {
        // Drop the last progress owner to stop the stream. A detached worker
        // can never install a build or change a subsequent request's status.
        *self = Self::default();
    }

    fn start(
        &mut self,
        status: Status,
        work: impl FnOnce(Weak<AtomicU8>) -> Result<Outcome, &'static str> + Send + 'static,
    ) {
        let progress = Arc::new(AtomicU8::new(0));
        let weak = Arc::downgrade(&progress);
        match Builder::new()
            .name("update".into())
            .spawn(move || work(weak))
        {
            Ok(worker) => {
                self.job = Some(Job { progress, worker });
                self.status = status;
            }
            Err(_) => self.status = Status::Failed("Cannot start updater"),
        }
    }

    /// Exit the current process only after the new process has started.
    pub(super) fn click(&mut self) -> bool {
        match self.status {
            Status::Idle | Status::Current | Status::Failed(_) => {
                if cfg!(all(
                    target_arch = "x86_64",
                    any(windows, target_os = "linux")
                )) {
                    self.start(Status::Checking, |_| {
                        release::check(env!("CARGO_PKG_VERSION"), cfg!(windows))
                            .map(Outcome::Checked)
                    });
                } else {
                    self.status = Status::Failed("Unsupported platform");
                }
            }
            Status::Available(_) => {
                let Some(package) = self.package.take() else {
                    return false;
                };
                self.start(Status::Downloading(0), move |progress| {
                    let staged = install::Staged::new()?;
                    let file = package.download(|percent| {
                        let Some(progress) = progress.upgrade() else {
                            return false;
                        };
                        progress.store(percent, Ordering::Relaxed);
                        true
                    })?;
                    staged.unpack(file, &package.version)?;
                    Ok(Outcome::Downloaded(package.version, staged))
                });
            }
            Status::Ready(_) => {
                let Some(staged) = self.staged.take() else {
                    return false;
                };
                match staged.restart() {
                    Ok(()) => return true,
                    Err(reason) => self.status = Status::Failed(reason),
                }
            }
            Status::Checking | Status::Downloading(_) => {}
        }
        false
    }

    pub(super) fn poll(&mut self) {
        let Some(job) = &self.job else {
            return;
        };
        if !job.worker.is_finished() {
            if let Status::Downloading(percent) = &mut self.status {
                *percent = job.progress.load(Ordering::Relaxed);
            }
            return;
        }
        let job = self.job.take().unwrap();
        self.status = match job.worker.join().unwrap_or(Err("Update interrupted")) {
            Ok(Outcome::Checked(None)) => Status::Current,
            Ok(Outcome::Checked(Some(package))) => {
                let version = package.version.clone();
                self.package = Some(package);
                Status::Available(version)
            }
            Ok(Outcome::Downloaded(version, staged)) => {
                self.staged = Some(staged);
                Status::Ready(version)
            }
            Err(reason) => Status::Failed(reason),
        };
    }

    #[cfg(test)]
    pub(super) fn show_for_test(&mut self, status: Status) {
        self.status = status;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelled_worker_cannot_offer_a_late_result() {
        let mut updater = Updater::default();
        updater.start(Status::Checking, |_| Ok(Outcome::Checked(None)));
        assert_eq!(*updater.status(), Status::Checking);
        updater.cancel();
        updater.poll();
        assert_eq!(*updater.status(), Status::Idle);
        assert!(updater.job.is_none());
    }

    #[test]
    fn reports_a_completed_check_and_allows_retry_after_an_error() {
        let mut updater = Updater::default();
        for (result, expected) in [
            (Err("Offline"), Status::Failed("Offline")),
            (Ok(Outcome::Checked(None)), Status::Current),
        ] {
            updater.start(Status::Checking, |_| result);
            while updater.job.is_some() {
                updater.poll();
                std::thread::yield_now();
            }
            assert_eq!(*updater.status(), expected);
        }
    }
}
