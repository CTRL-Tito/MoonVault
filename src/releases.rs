use std::{cmp::Ordering, fmt};

use semver::Version;
use serde::Deserialize;
use time::{Date, Month};

use crate::network;

const GITHUB_RELEASES: &str = "https://github.com/CTRL-Tito/MoonVault/releases";
const LATEST_RELEASE: &str = "https://api.github.com/repos/CTRL-Tito/MoonVault/releases/latest";
const MAX_RESPONSE_BYTES: usize = 256 * 1024;
const WINDOWS_PACKAGES: &[&str] = &[
    "MoonVault-Windows-x64-With-Tools.zip",
    "MoonVault-Windows-x64-App-Only.zip",
    "MoonVault-windows-x64-com-ferramentas.zip",
    "MoonVault-windows-x64-sem-ferramentas.zip",
];

pub struct Update {
    pub version: ReleaseVersion,
    pub url: String,
}

pub enum ReleaseVersion {
    Legacy(Version),
    Calendar(Date),
}

impl ReleaseVersion {
    fn parse(value: &str) -> Option<Self> {
        let value = value.strip_prefix('v').unwrap_or(value);
        if let Some((day, rest)) = value.split_once('.')
            && let Some((month, year)) = rest.split_once('.')
            && year.len() == 4
            && let Ok(year) = year.parse::<i32>()
            && year >= 2000
        {
            return Date::from_calendar_date(
                year,
                Month::try_from(month.parse::<u8>().ok()?).ok()?,
                day.parse().ok()?,
            )
            .ok()
            .map(Self::Calendar);
        }
        let legacy = Version::parse(value).ok()?;
        legacy.pre.is_empty().then_some(Self::Legacy(legacy))
    }

    fn is_newer_than(&self, installed: &Self) -> bool {
        match (self, installed) {
            (Self::Calendar(new), Self::Calendar(old)) => new > old,
            (Self::Legacy(new), Self::Legacy(old)) => new.cmp_precedence(old) == Ordering::Greater,
            (Self::Calendar(_), Self::Legacy(_)) => true,
            (Self::Legacy(_), Self::Calendar(_)) => false,
        }
    }
}

impl fmt::Display for ReleaseVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Legacy(version) => version.fmt(formatter),
            Self::Calendar(date) => write!(
                formatter,
                "{:02}.{:02}.{:04}",
                date.day(),
                u8::from(date.month()),
                date.year()
            ),
        }
    }
}

pub fn installed_version() -> ReleaseVersion {
    ReleaseVersion::parse(env!("CARGO_PKG_VERSION")).expect("valid MoonVault version")
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
}

impl Release {
    fn update(self, installed: &ReleaseVersion) -> Option<Update> {
        let version = ReleaseVersion::parse(&self.tag_name)?;
        if self.prerelease
            || !version.is_newer_than(installed)
            || !self.assets.iter().any(|asset| {
                asset.state == "uploaded" && WINDOWS_PACKAGES.contains(&asset.name.as_str())
            })
        {
            return None;
        }
        let url = format!("{GITHUB_RELEASES}/tag/{}", self.tag_name);
        Some(Update { version, url })
    }
}

pub async fn check() -> Option<Update> {
    if !cfg!(windows) {
        return None;
    }
    // The startup check is a single request. Leave the persistent thumbnail
    // runtime and client uninitialized until they're needed.
    let (send, receive) = async_channel::bounded(1);
    std::thread::Builder::new()
        .name("moonvault-update-check".into())
        .spawn(move || {
            let update = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .ok()
                .and_then(|runtime| runtime.block_on(fetch()));
            let _ = send.try_send(update);
        })
        .ok()?;
    receive.recv().await.ok()?
}

async fn fetch() -> Option<Update> {
    let client = network::new_client()?;
    let mut response = client
        .get(LATEST_RELEASE)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if data.len() + chunk.len() > MAX_RESPONSE_BYTES {
            return None;
        }
        data.extend_from_slice(&chunk);
    }
    let release: Release = serde_json::from_slice(&data).ok()?;
    release.update(&installed_version())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, asset: &str) -> Release {
        Release {
            tag_name: tag.into(),
            prerelease: false,
            assets: vec![Asset {
                name: asset.into(),
                state: "uploaded".into(),
            }],
        }
    }

    #[test]
    fn only_offers_newer_stable_releases_with_a_windows_package() {
        let installed = ReleaseVersion::parse("3.9.0").unwrap();
        let package = "MoonVault-Windows-x64-With-Tools.zip";
        let update = release("v3.10.0", package).update(&installed).unwrap();
        assert_eq!(update.version.to_string(), "3.10.0");
        assert_eq!(update.url, format!("{GITHUB_RELEASES}/tag/v3.10.0"));
        for tag in [
            "v3.8.0",
            "v3.9.0",
            "v3.9.0+rebuild",
            "v4.0.0-rc.1",
            "latest",
        ] {
            assert!(release(tag, package).update(&installed).is_none(), "{tag}");
        }
        for asset in [
            "MoonVault-Windows-x64-App-Only.zip",
            "MoonVault-windows-x64-com-ferramentas.zip",
            "MoonVault-windows-x64-sem-ferramentas.zip",
        ] {
            assert!(
                release("v3.10.0", asset).update(&installed).is_some(),
                "{asset}"
            );
        }
        for asset in ["source.zip", "MoonVault-Linux-x64.AppImage"] {
            assert!(
                release("v3.10.0", asset).update(&installed).is_none(),
                "{asset}"
            );
        }
    }

    #[test]
    fn compares_calendar_releases_in_chronological_order() {
        let package = "MoonVault-Windows-x64-With-Tools.zip";
        let installed = ReleaseVersion::parse("31.12.2026").unwrap();
        let update = release("v01.01.2027", package).update(&installed).unwrap();
        assert_eq!(update.version.to_string(), "01.01.2027");
        assert_eq!(
            ReleaseVersion::parse("1.1.2027").unwrap().to_string(),
            "01.01.2027"
        );
        for tag in ["v30.12.2026", "v31.12.2026", "v31.02.2027", "v3.10.0"] {
            assert!(release(tag, package).update(&installed).is_none(), "{tag}");
        }
        let legacy = ReleaseVersion::parse("3.10.0").unwrap();
        assert!(release("v01.01.2027", package).update(&legacy).is_some());
        let mut prerelease = release("v01.01.2027", package);
        prerelease.prerelease = true;
        assert!(prerelease.update(&installed).is_none());
    }
}
