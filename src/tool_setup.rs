use crate::worker;

pub const SUPPORTED: bool = cfg!(all(windows, target_arch = "x86_64"));

#[derive(Clone, Copy)]
pub struct MissingTools {
    yt_dlp: bool,
    ffmpeg: bool,
    deno: bool,
}

impl MissingTools {
    pub fn detect() -> Option<Self> {
        if !SUPPORTED {
            return None;
        }
        let missing = Self {
            yt_dlp: !worker::binary("yt-dlp").is_absolute(),
            ffmpeg: !worker::binary("ffmpeg").is_absolute()
                || !worker::binary("ffprobe").is_absolute(),
            deno: worker::javascript_runtimes().next().is_none(),
        };
        (missing.yt_dlp || missing.ffmpeg || missing.deno).then_some(missing)
    }

    pub fn names(self) -> String {
        [
            self.yt_dlp.then_some("yt-dlp"),
            self.ffmpeg.then_some("FFmpeg / ffprobe"),
            self.deno.then_some("Deno"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ")
    }
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub use windows::install;

#[cfg(all(windows, target_arch = "x86_64"))]
mod windows {
    use std::{
        env, fs,
        io::{self, Write},
        os::windows::process::CommandExt,
        path::{Path, PathBuf},
        process::{Command, Stdio},
        time::Duration,
    };

    use reqwest::{Client, Url};
    use serde::Deserialize;
    use sha2::{Digest, Sha256};
    use tempfile::{NamedTempFile, TempPath};

    use super::{MissingTools, worker::Control};

    type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
    const MAX_PACKAGE_BYTES: u64 = 512 * 1024 * 1024;
    const FFMPEG_URL: &str = "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip";

    #[derive(Deserialize)]
    struct GitHubRelease {
        assets: Vec<GitHubAsset>,
    }

    #[derive(Deserialize)]
    struct GitHubAsset {
        name: String,
        browser_download_url: String,
        digest: Option<String>,
    }

    pub fn install(control: &Control) -> Result<()> {
        let Some(missing) = MissingTools::detect() else {
            return Ok(());
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        runtime.block_on(install_missing(missing, control))
    }

    async fn install_missing(missing: MissingTools, control: &Control) -> Result<()> {
        let exe = env::current_exe()?;
        let bin = exe
            .parent()
            .ok_or("MoonVault directory unavailable")?
            .join("bin");
        fs::create_dir_all(&bin)?;
        NamedTempFile::new_in(&bin)?.close()?;
        let staging = tempfile::tempdir()?;
        let client = Client::builder()
            .https_only(true)
            .connect_timeout(Duration::from_secs(20))
            .timeout(Duration::from_secs(600))
            .user_agent("MoonVault")
            .build()?;

        if missing.yt_dlp {
            let (url, digest) = github_asset(&client, "yt-dlp/yt-dlp", "yt-dlp.exe").await?;
            let executable = staging.path().join("yt-dlp.exe");
            download(&client, url, &digest, &executable, control).await?;
            publish(&executable, &bin.join("yt-dlp.exe"), control)?;
        }
        if missing.ffmpeg {
            let checksum = metadata(&client, &format!("{FFMPEG_URL}.sha256"), 4096).await?;
            let digest = std::str::from_utf8(&checksum)?
                .split_whitespace()
                .next()
                .ok_or("FFmpeg checksum unavailable")?;
            let archive = staging.path().join("ffmpeg.zip");
            download(&client, Url::parse(FFMPEG_URL)?, digest, &archive, control).await?;
            extract(
                &archive,
                staging.path(),
                &["ffmpeg.exe", "ffprobe.exe"],
                control,
            )?;
            publish(
                &staging.path().join("ffprobe.exe"),
                &bin.join("ffprobe.exe"),
                control,
            )?;
            publish(
                &staging.path().join("ffmpeg.exe"),
                &bin.join("ffmpeg.exe"),
                control,
            )?;
        }
        if missing.deno {
            let (url, digest) =
                github_asset(&client, "denoland/deno", "deno-x86_64-pc-windows-msvc.zip").await?;
            let archive = staging.path().join("deno.zip");
            download(&client, url, &digest, &archive, control).await?;
            extract(&archive, staging.path(), &["deno.exe"], control)?;
            publish(
                &staging.path().join("deno.exe"),
                &bin.join("deno.exe"),
                control,
            )?;
        }
        Ok(())
    }

    async fn metadata(client: &Client, url: &str, limit: usize) -> Result<Vec<u8>> {
        let mut response = client
            .get(url)
            .timeout(Duration::from_secs(30))
            .send()
            .await?
            .error_for_status()?;
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            if bytes.len() + chunk.len() > limit {
                return Err("Package metadata exceeds the size limit".into());
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(bytes)
    }

    async fn github_asset(client: &Client, repo: &str, name: &str) -> Result<(Url, String)> {
        let api = format!("https://api.github.com/repos/{repo}/releases/latest");
        let body = metadata(client, &api, 1024 * 1024).await?;
        let release: GitHubRelease = serde_json::from_slice(&body)?;
        let asset = release
            .assets
            .into_iter()
            .find(|asset| asset.name == name)
            .ok_or_else(|| format!("{name} unavailable in the latest release"))?;
        let url = Url::parse(&asset.browser_download_url)?;
        if !url
            .as_str()
            .starts_with(&format!("https://github.com/{repo}/releases/download/"))
        {
            return Err("Unexpected package download URL".into());
        }
        let digest = asset
            .digest
            .as_deref()
            .and_then(|digest| digest.strip_prefix("sha256:"))
            .ok_or_else(|| format!("SHA-256 unavailable for {name}"))?;
        Ok((url, digest.to_owned()))
    }

    async fn download(
        client: &Client,
        url: Url,
        digest: &str,
        path: &Path,
        control: &Control,
    ) -> Result<()> {
        ensure_running(control)?;
        if digest.len() != 64 || !digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("Invalid SHA-256 checksum".into());
        }
        let mut response = client.get(url).send().await?.error_for_status()?;
        let mut size = 0;
        let mut hash = Sha256::new();
        let mut file = fs::File::create_new(path)?;
        while let Some(chunk) = response.chunk().await? {
            ensure_running(control)?;
            size += chunk.len() as u64;
            if size > MAX_PACKAGE_BYTES {
                return Err("Package exceeds the download size limit".into());
            }
            hash.update(&chunk);
            file.write_all(&chunk)?;
        }
        if !digest.eq_ignore_ascii_case(&format!("{:x}", hash.finalize())) {
            return Err(format!("SHA-256 mismatch for {}", path.display()).into());
        }
        Ok(())
    }

    fn extract(archive: &Path, directory: &Path, names: &[&str], control: &Control) -> Result<()> {
        ensure_running(control)?;
        let powershell =
            PathBuf::from(env::var_os("SystemRoot").ok_or("Windows directory unavailable")?)
                .join("System32/WindowsPowerShell/v1.0/powershell.exe");
        let output = Command::new(powershell)
            .args(["-NoProfile", "-NonInteractive", "-Command", EXTRACT])
            .env("MOONVAULT_TOOL_ARCHIVE", archive)
            .env("MOONVAULT_TOOL_STAGING", directory)
            .env("MOONVAULT_TOOL_FILES", names.join(","))
            .creation_flags(0x0800_0000)
            .stdin(Stdio::null())
            .output()?;
        if !output.status.success() {
            return Err(format!(
                "ZIP extraction failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )
            .into());
        }
        Ok(())
    }

    // Extract only known executables to fixed filenames in a private directory.
    const EXTRACT: &str = r#"
        $ErrorActionPreference = 'Stop'
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $zip = [IO.Compression.ZipFile]::OpenRead($env:MOONVAULT_TOOL_ARCHIVE)
        try {
            foreach ($name in $env:MOONVAULT_TOOL_FILES.Split(',')) {
                $leaf = [regex]::Escape($name)
                $entries = @($zip.Entries | Where-Object { $_.FullName -cmatch "^(?:ffmpeg-[^/]+/bin/)?$leaf\z" })
                if ($entries.Count -ne 1 -or $entries[0].Length -le 0 -or $entries[0].Length -gt 256MB) {
                    throw "Unexpected ZIP entry: $name"
                }
                $path = Join-Path $env:MOONVAULT_TOOL_STAGING $name
                [IO.Compression.ZipFileExtensions]::ExtractToFile($entries[0], $path)
            }
        } finally {
            $zip.Dispose()
        }
    "#;

    fn publish(source: &Path, destination: &Path, control: &Control) -> Result<()> {
        ensure_running(control)?;
        if destination.is_file() {
            return Ok(());
        }
        // A temporary file in bin allows publishing the complete executable atomically.
        let mut staged =
            NamedTempFile::new_in(destination.parent().ok_or("bin directory unavailable")?)?;
        io::copy(&mut fs::File::open(source)?, &mut staged)?;
        ensure_running(control)?;
        let temporary: TempPath = staged.into_temp_path();
        match temporary.persist_noclobber(destination) {
            Ok(()) => Ok(()),
            Err(error)
                if error.error.kind() == io::ErrorKind::AlreadyExists && destination.is_file() =>
            {
                Ok(())
            }
            Err(error) => Err(error.into()),
        }
    }

    fn ensure_running(control: &Control) -> Result<()> {
        if control.cancelled() {
            return Err("Installation cancelled".into());
        }
        Ok(())
    }
}
