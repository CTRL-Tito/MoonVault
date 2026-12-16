use std::{
    collections::VecDeque,
    env, fs,
    io::{self, BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use async_channel::Sender;
use command_group::{CommandGroup, GroupChild};
use serde::Deserialize;
use url::Url;

use crate::{
    language::{Language, Text, message},
    store::{AUDIO_FORMATS, Job, Settings, VIDEO_FORMATS},
};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const JS_RUNTIMES: &[(&str, &str)] = &[("deno", "deno"), ("node", "node"), ("quickjs", "qjs")];
const MAX_TOOL_LINE_BYTES: usize = 8 * 1024 * 1024;
const FFMPEG_OUTPUT_LIMITS: &str = "-threads 1 -filter_threads 1 -filter_complex_threads 1";
const VIDEO_LOOKAHEAD: &str = "8";

#[derive(Default, Deserialize)]
pub struct Media {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub uploader: Option<String>,
    pub duration: Option<f64>,
    pub thumbnail: Option<String>,
    #[serde(default)]
    pub formats: Vec<Format>,
}

#[derive(Deserialize)]
pub struct Format {
    pub height: Option<u32>,
    pub vcodec: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub title: String,
    pub url: Option<String>,
    pub webpage_url: Option<String>,
    pub duration: Option<f64>,
    pub thumbnail: Option<String>,
}

pub enum Analysis {
    Media(Media),
    Playlist(Vec<Entry>),
}

#[derive(Clone, Default)]
pub struct Control(Arc<Process>);

#[derive(Default)]
struct Process {
    cancelled: AtomicBool,
    child: Mutex<Option<GroupChild>>,
}

impl Control {
    pub fn cancel(&self) {
        self.0.cancelled.store(true, Ordering::Release);
        self.stop_child();
    }

    fn stop_child(&self) {
        if let Some(child) = self.0.child.lock().expect("child lock").as_mut() {
            let _ = child.kill();
        }
    }

    pub fn cancelled(&self) -> bool {
        self.0.cancelled.load(Ordering::Acquire)
    }

    fn run(&self, mut command: Command, mut line: impl FnMut(&str)) -> Result<(), Text> {
        let (reader, writer) = os_pipe::pipe().map_err(|e| e.to_string())?;
        command
            .stdout(writer.try_clone().map_err(|e| e.to_string())?)
            .stderr(writer);
        {
            let mut child = self.0.child.lock().expect("child lock");
            if self.cancelled() {
                return Err(Text::new("Cancelado", "Canceled"));
            }
            let mut group = command.group();
            // The group builder replaces Command's creation flags when it spawns on Windows.
            #[cfg(windows)]
            group.creation_flags(CREATE_NO_WINDOW).kill_on_drop(true);
            *child = Some(group.spawn().map_err(|e| {
                if e.kind() == io::ErrorKind::NotFound {
                    message!(
                        "{} não encontrado. Confira o PATH ou a pasta bin.",
                        "{} was not found. Check the PATH or the bin folder.",
                        command.get_program().to_string_lossy()
                    )
                } else {
                    e.to_string().into()
                }
            })?);
        }
        drop(command);

        let mut reader = BufReader::new(reader);
        let mut bytes = Vec::new();
        let mut last_error = String::new();
        let output_error = loop {
            match read_tool_line(&mut reader, &mut bytes, MAX_TOOL_LINE_BYTES) {
                Ok(0) => break None,
                Ok(_) => {
                    let text = String::from_utf8_lossy(&bytes);
                    let text = text.trim_end();
                    if text.starts_with("ERROR:") {
                        last_error = text.chars().take(1200).collect();
                    }
                    line(text);
                }
                Err(error) => {
                    self.stop_child();
                    break Some(if error.kind() == io::ErrorKind::InvalidData {
                        Text::new(
                            "A ferramenta retornou uma linha de saída grande demais.",
                            "The tool returned an oversized output line.",
                        )
                    } else {
                        error.to_string().into()
                    });
                }
            }
        };
        let mut child = self
            .0
            .child
            .lock()
            .expect("child lock")
            .take()
            .expect("spawned process");
        let status = child.wait().map_err(|e| e.to_string())?;
        if self.cancelled() {
            Err(Text::new("Cancelado", "Canceled"))
        } else if let Some(error) = output_error {
            Err(error)
        } else if status.success() {
            Ok(())
        } else if last_error.is_empty() {
            Err(message!(
                "O processo terminou com {status}.",
                "The process ended with {status}."
            ))
        } else {
            Err(last_error.into())
        }
    }
}

fn read_tool_line(
    reader: &mut impl BufRead,
    bytes: &mut Vec<u8>,
    max_bytes: usize,
) -> io::Result<usize> {
    bytes.clear();
    let length = reader.take(max_bytes as u64 + 1).read_until(b'\n', bytes)?;
    if length > max_bytes {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(length)
}

pub fn web_url(value: &str) -> Option<Url> {
    Url::parse(value.trim())
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https") && url.host().is_some())
}

pub fn binary(name: &str) -> PathBuf {
    let filename = format!("{name}{}", env::consts::EXE_SUFFIX);
    if let Ok(exe) = env::current_exe() {
        let root = exe.parent().expect("executable directory");
        let candidates = [
            root.join("bin").join(&filename),
            root.join("resources").join("bin").join(&filename),
            root.join(&filename),
        ];
        if let Some(path) = candidates.into_iter().find(|path| path.is_file()) {
            return path;
        }
    }
    if let Ok(root) = env::current_dir() {
        let path = root.join("bin").join(&filename);
        if path.is_file() {
            return path;
        }
    }
    if let Some(path) = env::var_os("PATH") {
        if let Some(found) = env::split_paths(&path)
            .map(|dir| dir.join(&filename))
            .find(|p| p.is_file())
        {
            return found;
        }
    }
    PathBuf::from(filename)
}

fn command(name: &str) -> Command {
    let mut command = Command::new(binary(name));
    command.stdin(Stdio::null()).env("PYTHONUTF8", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

fn ytdlp(url: &str, settings: &Settings, job: Option<&Job>) -> Command {
    let mut cmd = command("yt-dlp");
    cmd.args([
        "--ignore-config",
        "--encoding",
        "utf-8",
        "--socket-timeout",
        "30",
    ]);
    if is_youtube(url) {
        for (runtime, path) in javascript_runtimes() {
            cmd.arg("--js-runtimes")
                .arg(format!("{runtime}:{}", path.display()));
        }
    }
    let file = job
        .filter(|job| !job.cookies_file.as_os_str().is_empty())
        .map_or(&settings.cookies_file, |job| &job.cookies_file);
    let browser = job
        .filter(|job| !job.cookies_from_browser.is_empty())
        .map_or(&settings.cookies_from_browser, |job| {
            &job.cookies_from_browser
        });
    if !file.as_os_str().is_empty() {
        cmd.arg("--cookies").arg(file);
    } else if !browser.is_empty() {
        cmd.args(["--cookies-from-browser", browser]);
    }
    cmd
}

pub fn javascript_runtimes() -> impl Iterator<Item = (&'static str, PathBuf)> {
    JS_RUNTIMES.iter().filter_map(|&(runtime, executable)| {
        let path = binary(executable);
        path.is_absolute().then_some((runtime, path))
    })
}

fn is_youtube(link: &str) -> bool {
    web_url(link).is_some_and(|url| {
        url.host_str().is_some_and(|host| {
            host == "youtube.com" || host.ends_with(".youtube.com") || host == "youtu.be"
        })
    })
}

pub fn youtube_thumbnail(link: &str) -> Option<String> {
    if !is_youtube(link) {
        return None;
    }
    let url = web_url(link)?;
    let mut segments = url.path_segments()?;
    let head = segments.next()?;
    let id = if url.host_str() == Some("youtu.be") {
        head.to_owned()
    } else if matches!(head, "shorts" | "embed" | "live") {
        segments.next()?.to_owned()
    } else {
        url.query_pairs()
            .find(|(key, _)| key == "v")?
            .1
            .into_owned()
    };
    if id.len() != 11
        || !id
            .bytes()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, b'-' | b'_'))
    {
        return None;
    }
    Some(format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"))
}

pub fn analyze(
    url: &str,
    playlist: bool,
    settings: &Settings,
    control: &Control,
) -> Result<Analysis, Text> {
    let mut cmd = ytdlp(url, settings, None);
    // Extraction should still succeed when the default download selector finds no match.
    cmd.args(["--dump-json", "--no-warnings", "--ignore-no-formats-error"]);
    if playlist {
        cmd.args(["--flat-playlist", "--yes-playlist"]);
    } else {
        cmd.arg("--no-playlist");
    }
    cmd.args(["--", url]);
    let mut media = None;
    let mut entries = Vec::new();
    let result = control.run(cmd, |line| {
        if !line.starts_with('{') {
            return;
        }
        if playlist {
            if let Ok(entry) = serde_json::from_str::<Entry>(line) {
                if entry.link().is_some() {
                    entries.push(entry);
                }
            }
        } else if media.is_none() {
            media = serde_json::from_str(line).ok();
        }
    });
    if playlist && !entries.is_empty() && !control.cancelled() {
        return Ok(Analysis::Playlist(entries));
    }
    result?;
    media.map(Analysis::Media).ok_or_else(|| {
        Text::new(
            "Nenhuma mídia encontrada neste link.",
            "No media found at this link.",
        )
    })
}

impl Entry {
    pub fn link(&self) -> Option<&str> {
        self.webpage_url
            .as_deref()
            .filter(|url| web_url(url).is_some())
            .or_else(|| self.url.as_deref().filter(|url| web_url(url).is_some()))
    }
}

pub fn lookup_title(job: &Job, settings: &Settings, control: &Control) -> Option<String> {
    web_url(&job.url)?;
    let mut cmd = ytdlp(&job.url, settings, Some(job));
    cmd.args([
        "--no-playlist",
        "--playlist-items",
        "1",
        "--simulate",
        "--no-warnings",
        "--ignore-no-formats-error",
        "--socket-timeout",
        "8",
        "--retries",
        "0",
        "--extractor-retries",
        "0",
        "--print",
        TITLE_TEMPLATE,
        "--",
        &job.url,
    ]);
    let mut title = None;
    let _ = control.run(cmd, |line| {
        if title.is_none() {
            title = line.strip_prefix(TITLE_PREFIX).and_then(parse_title);
        }
    });
    title
}

fn parse_title(value: &str) -> Option<String> {
    let title: String = serde_json::from_str(value).ok()?;
    let title = title.trim();
    (!title.is_empty()).then(|| title.to_owned())
}

pub enum Progress {
    Download {
        percent: f32,
        speed: String,
        eta: String,
    },
    Processing,
    Trimming,
    Title(String),
    Thumbnail(String),
    Log(Vec<Text>),
}

const FILE_PREFIX: &str = "MOONVAULT_FILE\t";
const PROGRESS_PREFIX: &str = "MOONVAULT_PROGRESS\t";
const THUMBNAIL_PREFIX: &str = "MOONVAULT_THUMBNAIL\t";
const TITLE_PREFIX: &str = "MOONVAULT_TITLE\t";
const TITLE_TEMPLATE: &str = "pre_process:MOONVAULT_TITLE\t%(title)j";

pub fn download(
    job: &Job,
    settings: &Settings,
    control: &Control,
    tx: &Sender<Progress>,
) -> Result<PathBuf, Text> {
    if web_url(&job.url).is_none() {
        return Err(Text::new(
            "Use um link HTTP ou HTTPS válido.",
            "Use a valid HTTP or HTTPS link.",
        ));
    }
    let output = job.destination(settings);
    fs::create_dir_all(output)
        .map_err(|e| message!("Pasta de destino: {e}", "Destination folder: {e}"))?;
    let output = std::path::absolute(output).map_err(|e| e.to_string())?;
    let trim = section(&job.start_timestamp, &job.end_timestamp)?;
    let staging = trim
        .map(|_| {
            tempfile::Builder::new()
                .prefix(".moonvault-")
                .tempdir_in(&output)
        })
        .transpose()
        .map_err(|e| {
            message!(
                "Pasta temporária do recorte: {e}",
                "Temporary trim folder: {e}"
            )
        })?;
    let download_dir = staging.as_ref().map_or(output.as_path(), |dir| dir.path());
    let custom_ffmpeg_args = job.extra_args.iter().any(|arg| {
        matches!(
            arg.split_once('=')
                .map_or(arg.as_str(), |(option, _)| option),
            "--postprocessor-args" | "--ppa" | "--downloader-args" | "--external-downloader-args"
        )
    });
    let mut cmd = ytdlp(&job.url, settings, Some(job));
    cmd.args(["--no-playlist", "--newline", "--progress", "--progress-delta", "0.5",
        "--progress-template", "download:MOONVAULT_PROGRESS\t%(progress._percent_str)s\t%(progress._speed_str)s\t%(progress._eta_str)s",
        "--print", TITLE_TEMPLATE,
        "--print", "before_dl:MOONVAULT_THUMBNAIL\t%(thumbnail)j",
        "--print", "before_dl:Formato selecionado: %(format_id)s",
        "--print", "after_move:MOONVAULT_FILE\t%(filepath)j", "--no-simulate", "--no-quiet",
        "--continue", "--windows-filenames"]);
    if custom_ffmpeg_args {
        // Scoped defaults can take precedence over the user's generic FFmpeg args.
        cmd.args([
            "--postprocessor-args",
            "ffmpeg_o:-threads 2",
            "--downloader-args",
            "ffmpeg_o:-threads 2",
        ]);
    } else {
        cmd.args([
            "--postprocessor-args",
            &format!("ffmpeg:{FFMPEG_OUTPUT_LIMITS}"),
            "--postprocessor-args",
            "VideoConvertor+ffmpeg_i:-threads 1",
            "--postprocessor-args",
            "ExtractAudio+ffmpeg_i:-threads 1",
            "--downloader-args",
            "ffmpeg_i:-threads 1",
            "--downloader-args",
            &format!("ffmpeg_o:{FFMPEG_OUTPUT_LIMITS}"),
        ]);
    }
    let ffmpeg = binary("ffmpeg");
    if ffmpeg.is_absolute() {
        cmd.arg("--ffmpeg-location").arg(ffmpeg);
    }
    cmd.arg("-P")
        .arg(download_dir)
        .arg("-o")
        .arg(output_name(&job.custom_filename));
    if job.no_overwrites {
        cmd.arg("--no-overwrites");
    } else {
        cmd.arg("--force-overwrites");
    }

    if job.is_audio_only {
        let format = supported(&job.audio_format, AUDIO_FORMATS);
        cmd.args([
            "-f",
            "ba/b/best*[acodec!=?none]",
            "-x",
            "--audio-format",
            format,
            "--audio-quality",
            "0",
        ]);
    } else {
        let format = supported(&job.video_format, VIDEO_FORMATS);
        let selector = video_selector(&job.format_id, job.max_height);
        let merge = match format {
            "mp4" | "mov" => "mp4/mkv",
            "webm" => "webm/mkv",
            _ => "mkv",
        };
        cmd.args([
            "-f",
            &selector,
            "--merge-output-format",
            merge,
            if format == "mkv" {
                "--remux-video"
            } else {
                "--recode-video"
            },
            format,
        ]);
        let lookahead = match format {
            "mp4" | "mov" => Some("-rc-lookahead"),
            "webm" => Some("-lag-in-frames"),
            _ => None,
        };
        if !custom_ffmpeg_args && let Some(lookahead) = lookahead {
            // Scope encoder-specific options to transcoding so remuxing and
            // embedding can continue to copy existing streams.
            cmd.arg("--postprocessor-args").arg(format!(
                "VideoConvertor+ffmpeg_o:{FFMPEG_OUTPUT_LIMITS} {lookahead} {VIDEO_LOOKAHEAD}"
            ));
        }
        match format {
            "mp4" | "mov" => cmd.args(["-S", "res,vext:mp4,aext:m4a"]),
            "webm" => cmd.args(["-S", "res,vext:webm,aext:webm"]),
            _ => &mut cmd,
        };
    }
    if job.embed_chapters {
        cmd.arg("--embed-chapters");
    }
    if job.embed_subs || job.adv_dl_subs {
        let langs = if job.adv_dl_subs && !job.adv_subs_langs.is_empty() {
            job.adv_subs_langs.clone()
        } else if job.sub_langs.is_empty() {
            "pt.*,en.*".into()
        } else {
            job.sub_langs.join(",")
        };
        cmd.args(["--write-subs", "--sub-langs", &langs]);
        if !job.is_audio_only {
            cmd.arg("--embed-subs");
        }
    }
    if job.save_thumbnail {
        cmd.args(["--write-thumbnail", "--convert-thumbnails", "jpg"]);
        let can_embed = if job.is_audio_only {
            matches!(job.audio_format.as_str(), "mp3" | "m4a" | "opus" | "flac")
        } else {
            matches!(job.video_format.as_str(), "mp4" | "mkv")
        };
        if can_embed {
            cmd.arg("--embed-thumbnail");
        }
    }
    if job.save_description {
        cmd.arg("--write-description");
    }
    cmd.args(
        job.extra_args
            .iter()
            .filter(|arg| !arg.is_empty() && *arg != "--" && web_url(arg).is_none()),
    );
    cmd.args(["--", &job.url]);

    let mut file = None;
    let mut pending = VecDeque::with_capacity(12);
    let mut last_log = Instant::now();
    let mut reported_percent = -10.;
    let result = control.run(cmd, |line| {
        if let Some(path) = line.strip_prefix(FILE_PREFIX) {
            file = serde_json::from_str::<PathBuf>(path).ok();
        } else if let Some(value) = line.strip_prefix(TITLE_PREFIX) {
            if let Some(title) = parse_title(value) {
                let _ = tx.send_blocking(Progress::Title(title));
            }
        } else if let Some(value) = line.strip_prefix(THUMBNAIL_PREFIX) {
            if let Ok(url) = serde_json::from_str::<String>(value) {
                if web_url(&url).is_some() {
                    let _ = tx.send_blocking(Progress::Thumbnail(url));
                }
            }
        } else if let Some(progress) = line.strip_prefix(PROGRESS_PREFIX) {
            let mut parts = progress.split('\t').map(str::trim);
            let percent = parts
                .next()
                .and_then(|n| n.trim_end_matches('%').parse::<f32>().ok());
            if let Some(percent) = percent.filter(|n| n.is_finite()) {
                let speed = parts.next().unwrap_or("");
                let eta = parts.next().unwrap_or("");
                if percent < reported_percent
                    || percent >= reported_percent + 10.
                    || (percent >= 100. && reported_percent < 100.)
                {
                    reported_percent = percent;
                    let _ = tx.try_send(Progress::Log(vec![message!(
                        "Transferência: {percent:.1}% · {speed} · ETA {eta}",
                        "Transfer: {percent:.1}% · {speed} · ETA {eta}"
                    )]));
                }
                let _ = tx.try_send(Progress::Download {
                    percent: percent.clamp(0., 100.),
                    speed: speed.into(),
                    eta: eta.into(),
                });
            }
        } else if !line.is_empty() {
            if line.starts_with("[Merger]")
                || line.starts_with("[ExtractAudio]")
                || line.starts_with("[VideoConvertor]")
                || line.starts_with("[VideoRemuxer]")
            {
                let _ = tx.try_send(Progress::Processing);
            }
            if pending.len() == 12 {
                pending.pop_front();
            }
            pending.push_back(line.chars().take(1200).collect::<String>().into());
            if last_log.elapsed() >= Duration::from_millis(500) {
                let _ = tx.try_send(Progress::Log(pending.drain(..).collect()));
                last_log = Instant::now();
            }
        }
    });
    if !pending.is_empty() {
        let _ = tx.try_send(Progress::Log(pending.into()));
    }
    result.map_err(|error| {
        if !error.get(Language::English).to_ascii_lowercase().contains("requested format is not available") {
            return error;
        }
        if is_youtube(&job.url) {
            return Text::new(
                "O YouTube não forneceu uma faixa compatível. Confira o yt-dlp e o runtime JavaScript em Configurações → Ferramentas.",
                "YouTube did not provide a compatible track. Check yt-dlp and the JavaScript runtime in Settings → Tools.",
            );
        }
        if job.is_audio_only {
            Text::new("Nenhuma faixa de áudio está disponível para este link.", "No audio track is available at this link.")
        } else {
            Text::new("Nenhuma faixa de vídeo está disponível para este link.", "No video track is available at this link.")
        }
    })?;
    let file = file.filter(|file| file.is_file()).ok_or_else(|| {
        Text::new(
            "O yt-dlp terminou sem indicar um arquivo final.",
            "yt-dlp finished without reporting an output file.",
        )
    })?;
    if let (Some(staging), Some((start, end))) = (staging, trim) {
        return trim_download(
            job,
            control,
            tx,
            staging.path(),
            &output,
            &file,
            (start, end),
        );
    }
    Ok(file)
}

fn trim_download(
    job: &Job,
    control: &Control,
    tx: &Sender<Progress>,
    staging: &Path,
    output: &Path,
    file: &Path,
    (start, end): (u64, Option<u64>),
) -> Result<PathBuf, Text> {
    let name = file
        .file_name()
        .ok_or_else(|| Text::new("Arquivo de mídia inválido.", "Invalid media file."))?;
    if !fs::canonicalize(file)
        .map_err(|e| e.to_string())?
        .starts_with(fs::canonicalize(staging).map_err(|e| e.to_string())?)
    {
        return Err(Text::new(
            "O arquivo do recorte está fora da pasta temporária.",
            "The trim input is outside the temporary folder.",
        ));
    }
    let destination = output.join(name);
    if job.no_overwrites && destination.is_file() {
        return Ok(destination);
    }
    let extension = file
        .extension()
        .and_then(|ext| ext.to_str())
        .ok_or_else(|| {
            Text::new(
                "A mídia baixada não tem uma extensão reconhecível.",
                "The downloaded media has no recognizable extension.",
            )
        })?;
    let candidate = tempfile::Builder::new()
        .prefix(".moonvault-cut-")
        .suffix(&format!(".{extension}"))
        .tempfile_in(output)
        .map_err(|e| e.to_string())?
        .into_temp_path();
    let mut ffmpeg = command("ffmpeg");
    ffmpeg
        .args([
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "warning",
            "-y",
            "-ss",
            &start.to_string(),
            "-threads",
            "1",
        ])
        .arg("-i")
        .arg(file);
    if let Some(end) = end {
        ffmpeg.args(["-t", &(end - start).to_string()]);
    }
    // One input contains every track, so seeking and duration apply to both audio and video.
    ffmpeg.args(["-map", "0", "-c", "copy"]);
    if !job.fast_trim {
        ffmpeg.args(FFMPEG_OUTPUT_LIMITS.split_ascii_whitespace());
        if !job.is_audio_only {
            let (codec, lookahead) = if extension == "webm" {
                ("libvpx-vp9", "-lag-in-frames")
            } else {
                ("libx264", "-rc-lookahead")
            };
            ffmpeg.args(["-c:V", codec, lookahead, VIDEO_LOOKAHEAD]);
        }
        let audio_codec = match extension {
            "mp3" => "libmp3lame",
            "webm" | "opus" => "libopus",
            "flac" => "flac",
            "wav" => "pcm_s16le",
            _ => "aac",
        };
        ffmpeg.args(["-c:a", audio_codec]);
    }
    ffmpeg.arg(candidate.as_os_str());
    let _ = tx.try_send(Progress::Trimming);
    let _ = tx.try_send(Progress::Log(vec![Text::new(
        "FFmpeg: recortando áudio e vídeo.",
        "FFmpeg: trimming audio and video.",
    )]));
    control
        .run(ffmpeg, |line| {
            if !line.is_empty() {
                let _ = tx.try_send(Progress::Log(vec![format!("[FFmpeg] {line}").into()]));
            }
        })
        .map_err(|error| {
            Text::new(
                format!("Falha no recorte: {}", error.get(Language::Portuguese)),
                format!("Trim failed: {}", error.get(Language::English)),
            )
        })?;

    if fs::metadata(&candidate).map_err(|e| e.to_string())?.len() == 0 {
        return Err(Text::new(
            "O intervalo do recorte não contém mídia.",
            "The trim range contains no media.",
        ));
    }
    for entry in fs::read_dir(staging).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        if entry.path() == file || !entry.file_type().map_err(|e| e.to_string())?.is_file() {
            continue;
        }
        let target = output.join(entry.file_name());
        if job.no_overwrites {
            let sidecar =
                tempfile::TempPath::try_from_path(entry.path()).map_err(|e| e.to_string())?;
            match sidecar.persist_noclobber(target) {
                Ok(()) => {}
                Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error.to_string().into()),
            }
        } else {
            fs::rename(entry.path(), target).map_err(|e| e.to_string())?;
        }
    }
    let published = if job.no_overwrites {
        candidate.persist_noclobber(&destination)
    } else {
        candidate.persist(&destination)
    };
    match published {
        Ok(()) => Ok(destination),
        Err(error) if job.no_overwrites && error.error.kind() == io::ErrorKind::AlreadyExists => {
            Ok(destination)
        }
        Err(error) => Err(error.to_string().into()),
    }
}

fn video_selector(format_id: &str, max_height: Option<u32>) -> String {
    // Analyzed format IDs are preferences: sites can change them between requests.
    let exact = (!format_id.is_empty()
        && format_id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c)))
    .then_some(format_id);
    let mut formats = Vec::new();
    if let Some(id) = exact {
        formats.extend([format!("{id}+ba"), format!("{id}[acodec!=none]")]);
    }
    if let Some(height) = max_height {
        formats.extend([
            format!("bv[height<={height}]+ba"),
            format!("b[height<={height}]"),
            "wv+ba".into(),
            "w".into(),
        ]);
    } else {
        formats.extend(["bv+ba".into(), "b".into()]);
    }
    if let Some(id) = exact {
        formats.push(id.into());
    }
    if let Some(height) = max_height {
        formats.extend([format!("bv*[height<={height}]"), "wv*".into()]);
    } else {
        formats.push("bv*".into());
    }
    formats.join("/")
}

fn supported<'a>(value: &'a str, options: &[&'a str]) -> &'a str {
    if options.contains(&value) {
        value
    } else {
        options[0]
    }
}

fn output_name(input: &str) -> String {
    let name: String = input
        .trim()
        .chars()
        .take(160)
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let name = name.trim_matches([' ', '.']);
    if name.is_empty() {
        "%(title).160B.%(ext)s".into()
    } else {
        format!("{}.%(ext)s", name.replace('%', "%%"))
    }
}

pub fn section(start: &str, end: &str) -> Result<Option<(u64, Option<u64>)>, Text> {
    fn seconds(value: &str) -> Option<u64> {
        let parts: Vec<_> = value
            .split(':')
            .map(str::parse::<u64>)
            .collect::<Result<_, _>>()
            .ok()?;
        if parts.len() > 3 || (parts.len() > 1 && parts[1..].iter().any(|part| *part > 59)) {
            return None;
        }
        parts.iter().try_fold(0u64, |total, part| {
            total.checked_mul(60)?.checked_add(*part)
        })
    }
    let (start, end) = (start.trim(), end.trim());
    if start.is_empty() && end.is_empty() {
        return Ok(None);
    }
    let invalid = || {
        Text::new(
            "Use segundos inteiros ou HH:MM:SS para cortar o vídeo.",
            "Use whole seconds or HH:MM:SS to trim the video.",
        )
    };
    let start = if start.is_empty() {
        0
    } else {
        seconds(start).ok_or_else(invalid)?
    };
    let end = if end.is_empty() {
        None
    } else {
        Some(seconds(end).ok_or_else(invalid)?)
    };
    if end.is_some_and(|end| end <= start) {
        return Err(Text::new(
            "O fim do corte precisa ser posterior ao início.",
            "The trim end must be after the start.",
        ));
    }
    Ok(Some((start, end)))
}

pub fn tool_output(name: &str, args: &[&str], control: &Control) -> Result<String, Text> {
    let mut cmd = command(name);
    cmd.args(args);
    let mut tail = VecDeque::new();
    control.run(cmd, |line| {
        if line.is_empty() {
            return;
        }
        if tail.len() == 6 {
            tail.pop_front();
        }
        tail.push_back(line.chars().take(350).collect::<String>());
    })?;
    Ok(tail.into_iter().collect::<Vec<_>>().join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };

    #[test]
    fn tool_output_reader_caps_a_line_before_buffering_the_rest() {
        let mut buffer = Vec::new();
        let mut regular = io::Cursor::new(b"media\ndone");
        assert_eq!(read_tool_line(&mut regular, &mut buffer, 6).unwrap(), 6);
        assert_eq!(buffer, b"media\n");
        assert_eq!(read_tool_line(&mut regular, &mut buffer, 6).unwrap(), 4);
        assert_eq!(buffer, b"done");

        let mut oversized = io::Cursor::new(b"0123456789\n");
        let error = read_tool_line(&mut oversized, &mut buffer, 6).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert_eq!(oversized.position(), 7);
        assert_eq!(buffer.len(), 7);
    }

    #[test]
    fn validates_cut_sections_and_literal_output_names() {
        assert_eq!(section("01:23", "1:00:00").unwrap(), Some((83, Some(3600))));
        assert_eq!(section("4", "").unwrap(), Some((4, None)));
        assert!(section("1:99", "200").is_err());
        assert!(section("5", "4").is_err());
        assert_eq!(output_name("Meu 100%/vídeo"), "Meu 100%%_vídeo.%(ext)s");
        assert!(web_url("--exec").is_none());
    }

    #[cfg(windows)]
    #[test]
    fn grouped_console_process_has_no_console() {
        let mut cmd = command("powershell");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            r#"
            $ErrorActionPreference = 'Stop'
            Add-Type -Namespace MoonVault -Name ConsoleProbe -MemberDefinition @'
            [System.Runtime.InteropServices.DllImport("kernel32.dll")]
            public static extern System.IntPtr GetConsoleWindow();
            [System.Runtime.InteropServices.DllImport("user32.dll")]
            public static extern bool IsWindowVisible(System.IntPtr hwnd);
'@
            $hwnd = [MoonVault.ConsoleProbe]::GetConsoleWindow()
            if ($hwnd -ne [IntPtr]::Zero -and [MoonVault.ConsoleProbe]::IsWindowVisible($hwnd)) {
                throw 'Unexpected visible console window'
            }
            Write-Output 'No console'
        "#,
        ]);
        let mut output = Vec::new();
        Control::default()
            .run(cmd, |line| output.push(line.to_owned()))
            .unwrap_or_else(|error| panic!("{}: {output:?}", error.get(Language::English)));
        assert!(output.iter().any(|line| line == "No console"));
    }

    #[test]
    #[ignore = "requires yt-dlp, ffmpeg and ffprobe, and loopback network access"]
    fn downloads_and_converts_local_media() {
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("fixture.mp4");
        let status = command("ffmpeg")
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=c=purple:s=96x64:r=12",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:sample_rate=44100",
                "-t",
                "3",
                "-c:v",
                "libx264",
                "-c:a",
                "aac",
                "-movflags",
                "+faststart",
            ])
            .arg(&source)
            .status()
            .unwrap();
        assert!(status.success());
        let bytes = fs::read(source).unwrap();
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/fixture.mp4", server.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            for mut stream in server.incoming().map_while(Result::ok) {
                let mut request = Vec::new();
                let _ = (&mut stream).take(8192).bytes().try_for_each(|byte| {
                    request.push(byte.ok()?);
                    (!request.ends_with(b"\r\n\r\n")).then_some(())
                });
                let head = request.starts_with(b"HEAD ");
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    bytes.len()
                );
                if !head {
                    let _ = stream.write_all(&bytes);
                }
            }
        });
        let settings = Settings::default();
        let Analysis::Media(media) = analyze(&url, false, &settings, &Control::default()).unwrap()
        else {
            panic!("expected a media item");
        };
        assert!(!media.title.is_empty());
        let waiting = Job {
            url: url.clone(),
            title: url.clone(),
            ..Job::default()
        };
        let queue_title = lookup_title(&waiting, &settings, &Control::default()).unwrap();
        assert_eq!(queue_title, media.title);

        let (tx, rx) = async_channel::unbounded();
        let title = "Mídia 100% – São João à Noël, Łódź, İğdır";
        for (
            video_format,
            audio_format,
            is_audio_only,
            extension,
            format_id,
            max_height,
            trimmed,
        ) in [
            ("mp4", "", false, "mp4", "missing-format", None, false),
            ("mkv", "", false, "mkv", "", Some(16), false),
            ("mov", "", false, "mov", "", None, false),
            ("webm", "", false, "webm", "", None, false),
            ("mp4", "mp3", true, "mp3", "", None, false),
            ("mp4", "", false, "mp4", "", None, true),
        ] {
            let job = Job {
                url: url.clone(),
                video_format: video_format.into(),
                audio_format: audio_format.into(),
                is_audio_only,
                format_id: format_id.into(),
                max_height,
                output_dir_override: folder.path().join(if trimmed { "cut" } else { extension }),
                custom_filename: title.into(),
                start_timestamp: if trimmed { "1".into() } else { String::new() },
                end_timestamp: if trimmed { "2".into() } else { String::new() },
                ..Job::default()
            };
            let path = download(&job, &settings, &Control::default(), &tx).unwrap();
            let mut received_title = None;
            while let Ok(progress) = rx.try_recv() {
                if let Progress::Title(title) = progress {
                    received_title = Some(title);
                }
            }
            assert_eq!(received_title.as_deref(), Some(media.title.as_str()));
            assert_eq!(
                path.file_name().unwrap(),
                format!("{title}.{extension}").as_str()
            );
            let output = command("ffprobe")
                .args(["-v", "error", "-show_streams"])
                .arg(path)
                .output()
                .unwrap();
            assert!(output.status.success());
            let streams = String::from_utf8_lossy(&output.stdout);
            assert!(streams.contains("codec_type=audio"));
            assert_eq!(streams.contains("codec_type=video"), !is_audio_only);
            if trimmed {
                for kind in ["video", "audio"] {
                    let stream = streams
                        .split("[STREAM]")
                        .find(|block| block.contains(&format!("codec_type={kind}")))
                        .unwrap();
                    let duration = stream
                        .lines()
                        .find_map(|line| line.strip_prefix("duration="))
                        .unwrap()
                        .parse::<f64>()
                        .unwrap();
                    assert!(
                        (0.90..=1.10).contains(&duration),
                        "{kind} duration {duration}"
                    );
                }
            }
        }
        drop(server);
    }
}
