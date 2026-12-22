//! Only stable x64 packages from the game's own release feed are eligible.
use serde::Deserialize;
use std::io::{Read, Write};

const LATEST: &str = "https://api.github.com/repos/duxbuse/waryes/releases/latest";
const DOWNLOAD: &str = "https://github.com/duxbuse/waryes/releases/download";
const MAX_PACKAGE: u64 = 192 * 1024 * 1024;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
}

#[derive(Debug)]
pub(super) struct Package {
    pub version: String,
    url: String,
    size: u64,
    sha256: String,
}

const INVALID: &str = "Invalid release";
const NETWORK: &str = "GitHub unavailable";
const STORAGE: &str = "Check disk space";
type Result<T> = std::result::Result<T, &'static str>;

impl Release {
    fn newer(self, installed: &str, windows: bool) -> Result<Option<Package>> {
        let tag = self.tag_name.strip_prefix('v').ok_or(INVALID)?;
        let version = semver::Version::parse(tag).map_err(|_| INVALID)?;
        if self.prerelease || self.draft || !version.pre.is_empty() || !version.build.is_empty() {
            return Err(INVALID);
        }
        if version <= semver::Version::parse(installed).map_err(|_| INVALID)? {
            return Ok(None);
        }
        let suffix = if windows {
            "windows-x64.zip"
        } else {
            "linux-x64.tar.gz"
        };
        let name = format!("stellar-siege-{tag}-{suffix}");
        let asset = self
            .assets
            .into_iter()
            .find(|a| a.name == name)
            .ok_or("Build unavailable")?;
        let sha256 = asset
            .digest
            .as_deref()
            .and_then(|s| s.strip_prefix("sha256:"))
            .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or("Missing checksum")?;
        if !(1..=MAX_PACKAGE).contains(&asset.size) {
            return Err(INVALID);
        }
        Ok(Some(Package {
            version: tag.to_owned(),
            url: format!("{DOWNLOAD}/v{tag}/{name}"),
            size: asset.size,
            sha256: sha256.to_ascii_lowercase(),
        }))
    }
}

fn get(url: &str, seconds: u64) -> Result<reqwest::blocking::Response> {
    use std::time::Duration;
    // Reuse the network client’s embedded roots and provider without changing process defaults.
    let tls = iroh_relay::tls::CaTlsConfig::embedded()
        .client_config(iroh_relay::tls::default_provider())
        .map_err(|_| NETWORK)?;
    let response = reqwest::blocking::Client::builder()
        .tls_backend_preconfigured(tls)
        .https_only(true)
        .user_agent(concat!("stellar-siege/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(seconds))
        .build()
        .map_err(|_| NETWORK)?
        .get(url)
        .send()
        .map_err(|_| NETWORK)?;
    match response.status().as_u16() {
        200 => Ok(response),
        403 | 429 => Err("GitHub busy, try later"),
        _ => Err(NETWORK),
    }
}

pub(super) fn check(installed: &str, windows: bool) -> Result<Option<Package>> {
    let mut body = Vec::new();
    get(LATEST, 20)?
        .take(1024 * 1024)
        .read_to_end(&mut body)
        .map_err(|_| NETWORK)?;
    let release: Release = serde_json::from_slice(&body).map_err(|_| INVALID)?;
    release.newer(installed, windows)
}

impl Package {
    pub(super) fn download(&self, progress: impl FnMut(u8) -> bool) -> Result<std::fs::File> {
        use std::io::Seek;
        let mut file = tempfile::tempfile().map_err(|_| STORAGE)?;
        self.verify(get(&self.url, 600)?, &mut file, progress)?;
        file.rewind().map_err(|_| STORAGE)?;
        Ok(file)
    }

    fn verify(
        &self,
        mut input: impl Read,
        mut output: impl Write,
        mut progress: impl FnMut(u8) -> bool,
    ) -> Result<()> {
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::new();
        let mut total = 0;
        let mut buffer = [0; 64 * 1024];
        loop {
            if !progress((total * 99 / self.size) as u8) {
                return Err("Cancelled");
            }
            let n = input
                .read(&mut buffer)
                .map_err(|_| "Download interrupted")?;
            if n == 0 {
                break;
            }
            total += n as u64;
            if total > self.size {
                return Err("Wrong download size");
            }
            output.write_all(&buffer[..n]).map_err(|_| STORAGE)?;
            hash.update(&buffer[..n]);
        }
        use std::fmt::Write as _;
        let mut actual = String::with_capacity(64);
        for byte in hash.finalize() {
            write!(actual, "{byte:02x}").unwrap();
        }
        if total != self.size || actual != self.sha256 {
            return Err("Verification failed");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example(tag: &str) -> Release {
        let file = |suffix| Asset {
            name: format!("stellar-siege-0.5.10-{suffix}"),
            digest: Some(format!("sha256:{}", "a".repeat(64))),
            size: 64,
        };
        Release {
            tag_name: tag.into(),
            draft: false,
            prerelease: false,
            assets: vec![
                file("windows-x64-self-signed.zip"),
                file("windows-x64.zip"),
                file("linux-x64.tar.gz"),
            ],
        }
    }

    #[test]
    fn download_requires_the_published_length_and_checksum_and_can_be_cancelled() {
        let mut pkg = example("v0.5.10").newer("0.5.0", false).unwrap().unwrap();
        pkg.sha256 = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into();
        pkg.size = 3;
        for invalid in ["", "ab", "bad", "abcd"] {
            assert!(
                pkg.verify(invalid.as_bytes(), Vec::new(), |_| true)
                    .is_err()
            );
        }
        let mut bytes = vec![];
        assert!(pkg.verify(&b"abc"[..], &mut bytes, |_| false).is_err());
        assert!(bytes.is_empty());
        pkg.verify(&b"abc"[..], &mut bytes, |_| true).unwrap();
        assert_eq!(bytes, b"abc");
    }

    #[test]
    fn picks_the_exact_package_for_a_newer_stable_version() {
        for (windows, suffix) in [(true, "windows-x64.zip"), (false, "linux-x64.tar.gz")] {
            let pkg = example("v0.5.10").newer("0.5.9", windows).unwrap().unwrap();
            assert_eq!(pkg.version, "0.5.10");
            assert_eq!(
                pkg.url,
                format!("{DOWNLOAD}/v0.5.10/stellar-siege-0.5.10-{suffix}")
            );
        }
        for version in ["0.5.10", "0.6.0"] {
            assert!(example("v0.5.10").newer(version, false).unwrap().is_none());
        }
    }

    #[test]
    fn refuses_unpublished_invalid_or_unverified_releases() {
        for tag in ["v0.6.0-beta", "v0.5.10/other", "v1.2.3+build", "v.5"] {
            assert!(example(tag).newer("0.5.0", true).is_err());
        }
        for mutate in [
            |r: &mut Release| r.draft = true,
            |r: &mut Release| r.prerelease = true,
            |r: &mut Release| {
                r.assets.remove(1);
            },
            |r: &mut Release| r.assets[1].size = MAX_PACKAGE + 1,
            |r: &mut Release| r.assets[1].size = 0,
            |r: &mut Release| r.assets[1].digest = None,
            |r: &mut Release| r.assets[1].digest = Some("sha256:no".into()),
        ] {
            let mut release = example("v0.5.10");
            mutate(&mut release);
            assert!(release.newer("0.5.0", true).is_err());
        }
    }
}
