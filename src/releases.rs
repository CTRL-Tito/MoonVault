use semver::Version;
use serde::Deserialize;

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
    pub version: Version,
    pub url: String,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
}

impl Release {
    fn update(self, installed: &Version) -> Option<Update> {
        let version =
            Version::parse(self.tag_name.strip_prefix('v').unwrap_or(&self.tag_name)).ok()?;
        if !version.pre.is_empty()
            || !version.cmp_precedence(installed).is_gt()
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
    release.update(&Version::parse(env!("CARGO_PKG_VERSION")).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, asset: &str) -> Release {
        Release {
            tag_name: tag.into(),
            assets: vec![Asset {
                name: asset.into(),
                state: "uploaded".into(),
            }],
        }
    }

    #[test]
    fn only_offers_newer_stable_releases_with_a_windows_package() {
        let installed = Version::parse("3.9.0").unwrap();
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
}
