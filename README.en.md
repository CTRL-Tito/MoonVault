# MoonVault

<p align="center">
  <img src="logos/moonvault-logo.png" alt="MoonVault" width="280">
</p>

<p align="center">
  <a href="https://github.com/CTRL-Tito/MoonVault/releases/latest/download/MoonVault-Windows-x64-With-Tools.zip"><img src="https://img.shields.io/badge/Download_for_Windows-7C3AED?style=for-the-badge" alt="Download MoonVault for Windows (64-bit, with tools included)"></a>
  <a href="https://github.com/CTRL-Tito/MoonVault/releases/latest/download/MoonVault-Linux-x64.AppImage"><img src="https://img.shields.io/badge/Download_for_Linux-334155?style=for-the-badge" alt="Download MoonVault for Linux (64-bit AppImage)"></a>
</p>

[Português (Brasil)](README.md) · **English**

I built MoonVault for personal use, with no intention of making a profit, and decided to share it publicly on GitHub. It's just another graphical interface for yt-dlp, with FFmpeg handling track merging, format conversion, and trimming. [CTRL-Tito](https://github.com/CTRL-Tito) · [yt-dlp](https://github.com/yt-dlp/yt-dlp) · [FFmpeg](https://ffmpeg.org/)

The first version used Electron because it was easy to develop with. Later, following the trend of building desktop apps in Rust, I decided to rewrite MoonVault in Rust with GPUI. [GPUI](https://gpui.rs/)

![MoonVault download screen](assets/screenshots/moonvault_download_main.png)

## Use a prebuilt release on Windows

The 64-bit Windows (x64) packages are portable. In the release's **Assets** section, choose one of the ZIP files below. Both contain the compiled app and run without Rust or Visual Studio. [MoonVault Releases](https://github.com/CTRL-Tito/MoonVault/releases)

### With bundled tools

1. Download `MoonVault-Windows-x64-With-Tools.zip`.
2. Extract the entire ZIP to a folder. Keep the `bin` folder next to `moonvault.exe`.
3. Open `moonvault.exe`.

The package includes yt-dlp, FFmpeg, ffprobe, and QuickJS. QuickJS is the JavaScript runtime used by yt-dlp for YouTube. MoonVault finds these tools in the `bin` folder without a `PATH` change.

### Without bundled tools

1. Download `MoonVault-Windows-x64-App-Only.zip` and extract the entire archive.
2. Open `moonvault.exe`. If tools are missing, choose **Download and install** to add them to the `bin` folder next to the app. Use a folder where you have permission to write.
3. If you dismiss the prompt, you can reopen it under **Settings → Tools → Install missing tools**.

The installer uses GitHub for yt-dlp and Deno, and Gyan for FFmpeg and ffprobe. It installs missing tools and uses your existing Deno, Node.js, or QuickJS installation when available. You can also install the tools manually.

If these tools are already on your `PATH`, you can use your existing installations. To install them with WinGet, run the following in PowerShell.

```powershell
winget install --id yt-dlp.yt-dlp -e
winget install --id Gyan.FFmpeg -e
```

Then open a new PowerShell window and check the installations with `yt-dlp --version`, `ffmpeg -version`, and `ffprobe -version`.

To keep the tools alongside the app, download `yt-dlp.exe` and extract `ffmpeg.exe` and `ffprobe.exe` from the FFmpeg ZIP's `bin` folder. Place the three executables in the layout below. [Official yt-dlp executable](https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe) · [FFmpeg builds for Windows](https://www.gyan.dev/ffmpeg/builds/)

```text
MoonVault/
├── moonvault.exe
└── bin/
    ├── yt-dlp.exe
    ├── ffmpeg.exe
    └── ffprobe.exe
```

To download from YouTube with this package, also install a compatible JavaScript runtime. yt-dlp recommends Deno, which you can install with `winget install --id DenoLand.Deno -e`. MoonVault also detects compatible versions of Node.js and QuickJS (`qjs.exe`). [yt-dlp's JavaScript setup guide for YouTube](https://github.com/yt-dlp/yt-dlp/wiki/EJS) · [Deno installation](https://docs.deno.com/runtime/getting_started/installation/)

## Use the AppImage on Linux

Download `MoonVault-Linux-x64.AppImage` from the release's **Assets** section. The package uses yt-dlp, FFmpeg, and ffprobe from your `PATH`. For YouTube, also install a compatible JavaScript runtime such as Deno. [MoonVault Releases](https://github.com/CTRL-Tito/MoonVault/releases) · [yt-dlp's JavaScript setup guide](https://github.com/yt-dlp/yt-dlp/wiki/EJS)

```bash
chmod +x MoonVault-Linux-x64.AppImage
./MoonVault-Linux-x64.AppImage
```

On systems without FUSE, run `./MoonVault-Linux-x64.AppImage --appimage-extract-and-run`. [Running AppImages without FUSE](https://docs.appimage.org/user-guide/troubleshooting/fuse.html)

## Download media

1. In **Download**, paste a link, choose **Video** or **Audio**, and pick an output format. Click **View qualities** to see the formats offered by the site or **Read playlist**to select items.
2. Under **More options**, you can choose a destination folder, set a file name, trim a time range, and include subtitles, chapters, a thumbnail, or a description where available.
3. Click **Download** or **Add to queue**. The **Queue** tab shows the percentage complete and transfer speed. In **History**, you can find a download, open the file when available, or repeat the task.

The app exports MP4, WebM, MKV, or MOV video and MP3, M4A, Opus, FLAC, or WAV audio. Clicking a completion or failure notification opens the history. You can turn notifications off in settings.

In **Settings**, you can also set the number of simultaneous downloads, check the tools, update the standalone yt-dlp executable, and choose themes such as Catppuccin Mocha, Rosé Pine Dawn, AMOLED, Nord, Everforest, and Tokyo Night.

## Build MoonVault on your PC

<details>
<summary>View prerequisites and commands for Windows x64</summary>

### 1. Install the prerequisites

- **Visual Studio Build Tools**. In Visual Studio Installer, select **Desktop development with C++**. Make sure the MSVC x64/x86 build tools and Windows 11 SDK 10.0.26100 are selected. GPUI uses `fxc.exe` from that SDK to compile shaders. [Visual Studio downloads](https://visualstudio.microsoft.com/downloads/) · [Build Tools components](https://learn.microsoft.com/en-us/visualstudio/install/workload-component-id-vs-build-tools)
- **Git for Windows** and **Rustup**, which installs Rust and Cargo. Use the official installers or run the commands below in PowerShell. [Git for Windows](https://git-scm.com/install/windows) · [Rustup](https://rustup.rs/)

```powershell
winget install --id Git.Git -e
winget install --id Rustlang.Rustup -e
```

Open a new PowerShell window and install the stable Rust toolchain for Windows x64 with MSVC. [Rustup on Windows](https://rust-lang.github.io/rustup/installation/windows.html)

```powershell
rustup toolchain install stable-x86_64-pc-windows-msvc
```

### 2. Get the source and build

```powershell
git clone https://github.com/CTRL-Tito/MoonVault.git
Set-Location MoonVault
cargo +stable-x86_64-pc-windows-msvc build --locked --release
```

Cargo fetches the Rust dependencies on the first build and produces `target\release\moonvault.exe`. To build and open the app in one step, run this command from the project root.

```powershell
cargo +stable-x86_64-pc-windows-msvc run --locked --release
```

If the build reports that it cannot find `fxc.exe`, check that the SDK is installed. If the SDK is in a different directory, set `GPUI_FXC_PATH` to the full path of `fxc.exe` before retrying the build.

### 3. Set up the download tools

Cargo builds the application. To download media, install the tools by following [Without bundled tools](#without-bundled-tools). You can put them on your `PATH`, in `target\release\bin` next to the executable, or in a `bin` folder at the project root when launching the app from there.

Release tags use `vDD.MM.YYYY` (day, month, year). In `Cargo.toml`, omit leading zeroes from the day and month because Cargo requires SemVer. For example, `1.2.2027` corresponds to the tag `v01.02.2027`. After changing the package version, run `cargo update --workspace` to update the lockfile before tagging.

</details>

## Privacy policy

I do not collect or retain personal data or usage statistics. MoonVault sends no telemetry to me. I have no access to your activity in the app, the links you enter, your files, or the communications between your computer and the services the software accesses.

Preferences, the queue, and download history, when enabled, are stored on your computer at `%APPDATA%\moonvault\native.json` on Windows. You can turn off history in settings and clear it in **History**. If a `config.json` file from the Electron version is present, the app can import that data on its first run. Set the `MOONVAULT_DATA_DIR` environment variable to choose a different folder.

yt-dlp connects to websites to look up and download media, and the app fetches thumbnails from their hosts when available. If a site requires sign-in, you can select a `cookies.txt` file or a browser under **Settings → Authentication**. yt-dlp reads the cookies to authenticate the request. External services handle these requests according to their own policies.

On startup on Windows, MoonVault checks the public GitHub API for a newer release. The request contains no media links, download history, or authentication data. If you approve tool installation, MoonVault contacts GitHub and Gyan to fetch the packages and their checksums.

## Responsibility for downloaded content

I take no responsibility for the content individual users choose to download. I have no access to downloaded files and no way to block downloads. MoonVault users are responsible for obtaining any necessary permissions and complying with copyright rules, the services' terms, and applicable law.

## Request themes and improvements

To request a theme, suggest an improvement, or report a problem, open a GitHub issue. For themes, include the palette name or a visual reference. For problems, include your MoonVault version and the steps to reproduce the issue. [MoonVault Issues](https://github.com/CTRL-Tito/MoonVault/issues)

## License

MoonVault is distributed under the MIT license. The Instrument Sans and Fira Code fonts use the SIL Open Font License. The text input was adapted from a GPUI example under Apache 2.0. [MIT](LICENSE) · [Instrument Sans](assets/fonts/InstrumentSans-OFL.txt) · [Fira Code](assets/fonts/FiraCode-OFL.txt) · [Apache 2.0](assets/GPUI-LICENSE-APACHE)
