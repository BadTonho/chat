use crate::{UpdateAction, UpdateStatus};
use reqwest::{Client, StatusCode, redirect::Policy};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
    process::Command,
    time::Duration,
};
use tauri::{AppHandle, Manager};
use url::Url;

const INSTALLER: &str = "chat-reader-windows-x64-setup.exe";
const MAX_INSTALLER_BYTES: u64 = 50 * 1024 * 1024;
type UpdateResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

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
    digest: Option<String>,
    size: u64,
}

impl Release {
    fn update_for(&self, installed: &Version) -> Option<(&Asset, &str)> {
        let version = Version::parse(self.tag_name.strip_prefix('v')?).ok()?;
        if self.draft || self.prerelease || !version.pre.is_empty() || version <= *installed {
            return None;
        }
        let asset = self.assets.iter().find(|asset| asset.name == INSTALLER)?;
        let sha256 = asset.digest.as_deref()?.strip_prefix("sha256:")?;
        if !(1..=MAX_INSTALLER_BYTES).contains(&asset.size)
            || sha256.len() != 64
            || !sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return None;
        }
        Some((asset, sha256))
    }
}

fn digest_matches(actual: &[u8], expected: &str) -> bool {
    const HEX: &[u8] = b"0123456789abcdef";
    expected.len() == actual.len() * 2
        && actual
            .iter()
            .zip(expected.as_bytes().chunks_exact(2))
            .all(|(&byte, pair)| {
                pair[0].eq_ignore_ascii_case(&HEX[(byte >> 4) as usize])
                    && pair[1].eq_ignore_ascii_case(&HEX[(byte & 15) as usize])
            })
}

fn cached_installer_matches(path: &Path, asset: &Asset, expected_hash: &str) -> io::Result<bool> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    if file.metadata()?.len() != asset.size {
        return Ok(false);
    }
    let mut hash = Sha256::new();
    let mut file = file.take(asset.size + 1);
    let mut chunk = [0; 16 * 1024];
    let mut bytes = 0;
    loop {
        let count = file.read(&mut chunk)?;
        if count == 0 {
            break;
        }
        bytes += count as u64;
        hash.update(&chunk[..count]);
    }
    Ok(bytes == asset.size && digest_matches(hash.finalize().as_ref(), expected_hash))
}

fn should_install(action: UpdateAction, cached: bool) -> bool {
    match action {
        UpdateAction::Startup => cached,
        UpdateAction::Check => false,
        UpdateAction::Install => true,
    }
}

pub(super) async fn run(app: &AppHandle, action: UpdateAction) -> UpdateResult<UpdateStatus> {
    let Some(repo) = option_env!("CHAT_READER_UPDATE_REPOSITORY").filter(|repo| !repo.is_empty())
    else {
        return Ok(UpdateStatus::Unavailable);
    };
    let client = Client::builder()
        .https_only(true)
        .user_agent("Chat-Reader")
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(60))
        .redirect(Policy::custom(|attempt| {
            let is_asset_host = matches!(
                attempt.url().host_str(),
                Some("release-assets.githubusercontent.com" | "objects.githubusercontent.com")
            );
            if attempt.previous().len() <= 3 && is_asset_host {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()?;

    let response = client
        .get(format!(
            "https://api.github.com/repos/{repo}/releases/latest"
        ))
        .header("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(10))
        .send()
        .await?;
    if response.status() == StatusCode::NOT_FOUND {
        return Ok(UpdateStatus::Current);
    }
    let release: Release = response.error_for_status()?.json().await?;
    let Some((asset, expected_hash)) = release.update_for(&app.package_info().version) else {
        return Ok(UpdateStatus::Current);
    };

    let cache = app.path().app_cache_dir()?.join("updates");
    fs::create_dir_all(&cache)?;
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(cache.join("update.lock"))?;
    lock.try_lock()?;

    let installer = cache.join(INSTALLER);
    let cached = cached_installer_matches(&installer, asset, expected_hash)?;
    if !cached {
        let mut url = Url::parse(&format!("https://github.com/{repo}/releases/download/"))?;
        url.path_segments_mut()
            .expect("URL base do GitHub")
            .pop_if_empty()
            .extend([release.tag_name.as_str(), INSTALLER]);
        download_installer(&client, url, asset, expected_hash, &installer).await?;
    }

    if should_install(action, cached) {
        Command::new(&installer)
            .args(["/P", "/R", "/UPDATE"])
            .spawn()?;
        app.exit(0);
        return Ok(UpdateStatus::Installing);
    }

    Ok(UpdateStatus::Ready {
        version: release.tag_name,
    })
}

async fn download_installer(
    client: &Client,
    url: Url,
    asset: &Asset,
    expected_hash: &str,
    installer: &Path,
) -> UpdateResult<()> {
    let mut download = client.get(url).send().await?.error_for_status()?;
    let mut file =
        tempfile::NamedTempFile::new_in(installer.parent().expect("pasta do instalador"))?;
    let mut hash = Sha256::new();
    let mut bytes = 0;
    while let Some(chunk) = download.chunk().await? {
        bytes += chunk.len() as u64;
        if bytes > asset.size {
            return Err("O instalador excedeu o tamanho informado pelo GitHub".into());
        }
        hash.update(&chunk);
        file.write_all(&chunk)?;
    }
    if bytes != asset.size || !digest_matches(hash.finalize().as_ref(), expected_hash) {
        return Err("O instalador não corresponde ao SHA-256 do GitHub".into());
    }

    file.persist(installer)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_downloads_with_a_different_sha256() {
        let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(digest_matches(Sha256::digest(b"abc").as_ref(), expected));
        assert!(!digest_matches(Sha256::digest(b"abd").as_ref(), expected));
    }

    #[test]
    fn checks_the_cached_installer_before_reusing_it() {
        let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let asset = Asset {
            name: INSTALLER.into(),
            digest: None,
            size: 3,
        };
        let cache = tempfile::tempdir().unwrap();
        let installer = cache.path().join(INSTALLER);
        assert!(!cached_installer_matches(&installer, &asset, expected).unwrap());
        fs::write(&installer, b"abc").unwrap();
        assert!(cached_installer_matches(&installer, &asset, expected).unwrap());
        fs::write(&installer, b"abd").unwrap();
        assert!(!cached_installer_matches(&installer, &asset, expected).unwrap());
        fs::write(&installer, b"ab").unwrap();
        assert!(!cached_installer_matches(&installer, &asset, expected).unwrap());
    }

    #[test]
    fn defers_background_downloads_to_the_next_startup() {
        assert!(!should_install(UpdateAction::Startup, false));
        assert!(should_install(UpdateAction::Startup, true));
        assert!(!should_install(UpdateAction::Check, true));
        assert!(should_install(UpdateAction::Install, true));
        assert!(should_install(UpdateAction::Install, false));
    }

    #[test]
    fn accepts_only_new_stable_release_with_expected_asset_and_digest() {
        let mut release = Release {
            tag_name: "v0.2.0".into(),
            draft: false,
            prerelease: false,
            assets: vec![Asset {
                name: INSTALLER.into(),
                digest: Some(format!("sha256:{}", "a".repeat(64))),
                size: 1,
            }],
        };
        let current = Version::new(0, 1, 0);
        assert!(release.update_for(&current).is_some());
        assert!(release.update_for(&Version::new(0, 2, 0)).is_none());
        release.draft = true;
        assert!(release.update_for(&current).is_none());
        release.draft = false;
        release.prerelease = true;
        assert!(release.update_for(&current).is_none());
        release.prerelease = false;
        release.assets[0].digest = None;
        assert!(release.update_for(&current).is_none());
    }
}
