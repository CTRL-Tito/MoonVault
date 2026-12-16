use std::{
    fs,
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use directories::{BaseDirs, UserDirs};
use serde::{Deserialize, Serialize};

use crate::language::LanguageSetting;

pub const VIDEO_FORMATS: &[&str] = &["mp4", "webm", "mkv", "mov"];
pub const AUDIO_FORMATS: &[&str] = &["mp3", "m4a", "opus", "flac", "wav"];

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ActiveDownloadClose {
    #[default]
    Ask,
    Background,
    Exit,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub video_download_path: PathBuf,
    pub audio_download_path: PathBuf,
    pub cookies_file: PathBuf,
    pub cookies_from_browser: String,
    pub max_concurrent: usize,
    pub preferred_video_format: String,
    pub preferred_audio_format: String,
    pub theme: String,
    pub language: LanguageSetting,
    pub save_history: bool,
    pub notifications: bool,
    pub active_download_close: ActiveDownloadClose,
}

impl Default for Settings {
    fn default() -> Self {
        let dirs = UserDirs::new();
        let fallback = dirs
            .as_ref()
            .map(|d| d.home_dir().join("Downloads"))
            .unwrap_or_else(|| PathBuf::from("Downloads"));
        Self {
            video_download_path: dirs
                .as_ref()
                .and_then(UserDirs::video_dir)
                .map(Path::to_owned)
                .unwrap_or_else(|| fallback.clone()),
            audio_download_path: dirs
                .as_ref()
                .and_then(UserDirs::audio_dir)
                .map(Path::to_owned)
                .unwrap_or(fallback),
            cookies_file: PathBuf::new(),
            cookies_from_browser: String::new(),
            max_concurrent: 1,
            preferred_video_format: "mp4".into(),
            preferred_audio_format: "mp3".into(),
            theme: "default".into(),
            language: LanguageSetting::System,
            save_history: true,
            notifications: true,
            active_download_close: ActiveDownloadClose::Ask,
        }
    }
}

// Electron serialized most optional download controls as JSON null.
fn nullable<'de, D: serde::Deserializer<'de>, T: Default + Deserialize<'de>>(
    d: D,
) -> Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Job {
    pub url: String,
    pub title: String,
    pub thumbnail: Option<String>,
    pub is_audio_only: bool,
    pub audio_format: String,
    pub video_format: String,
    #[serde(deserialize_with = "nullable")]
    pub format_id: String,
    pub max_height: Option<u32>,
    pub embed_chapters: bool,
    pub embed_subs: bool,
    #[serde(deserialize_with = "nullable")]
    pub sub_langs: Vec<String>,
    pub save_thumbnail: bool,
    pub save_description: bool,
    pub no_overwrites: bool,
    pub save_history: bool,
    #[serde(deserialize_with = "nullable")]
    pub custom_filename: String,
    #[serde(deserialize_with = "nullable")]
    pub output_dir_override: PathBuf,
    #[serde(deserialize_with = "nullable")]
    pub cookies_file: PathBuf,
    #[serde(deserialize_with = "nullable")]
    pub cookies_from_browser: String,
    #[serde(deserialize_with = "nullable")]
    pub start_timestamp: String,
    #[serde(deserialize_with = "nullable")]
    pub end_timestamp: String,
    pub fast_trim: bool,
    pub adv_dl_subs: bool,
    #[serde(deserialize_with = "nullable")]
    pub adv_subs_langs: String,
    #[serde(deserialize_with = "nullable")]
    pub extra_args: Vec<String>,
}

impl Default for Job {
    fn default() -> Self {
        Self {
            url: String::new(),
            title: String::new(),
            thumbnail: None,
            is_audio_only: false,
            audio_format: "mp3".into(),
            video_format: "mp4".into(),
            format_id: String::new(),
            max_height: None,
            embed_chapters: false,
            embed_subs: false,
            sub_langs: vec![],
            save_thumbnail: false,
            save_description: false,
            no_overwrites: true,
            save_history: true,
            custom_filename: String::new(),
            output_dir_override: PathBuf::new(),
            cookies_file: PathBuf::new(),
            cookies_from_browser: String::new(),
            start_timestamp: String::new(),
            end_timestamp: String::new(),
            fast_trim: false,
            adv_dl_subs: false,
            adv_subs_langs: String::new(),
            extra_args: Vec::new(),
        }
    }
}

impl Job {
    pub fn needs_title(&self) -> bool {
        let title = self.title.trim();
        title.is_empty() || title == self.url.trim()
    }

    pub fn destination<'a>(&'a self, settings: &'a Settings) -> &'a Path {
        if !self.output_dir_override.as_os_str().is_empty() {
            &self.output_dir_override
        } else if self.is_audio_only {
            &settings.audio_download_path
        } else {
            &settings.video_download_path
        }
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct History {
    pub title: String,
    pub url: String,
    pub thumbnail: Option<String>,
    pub date: String,
    pub timestamp: u64,
    pub format: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub failed: bool,
    pub job: Option<Job>,
    #[serde(deserialize_with = "nullable")]
    pub file: PathBuf,
}

impl History {
    pub fn completed(job: Job, file: PathBuf) -> Self {
        Self {
            title: job.title.clone(),
            url: job.url.clone(),
            thumbnail: job.thumbnail.clone(),
            timestamp: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            format: if job.is_audio_only {
                job.audio_format.clone()
            } else {
                job.video_format.clone()
            },
            kind: if job.is_audio_only { "audio" } else { "video" }.into(),
            job: Some(job),
            file,
            ..Self::default()
        }
    }

    pub fn repeat(&self, settings: &Settings) -> Job {
        self.job.clone().unwrap_or_else(|| Job {
            url: self.url.clone(),
            title: self.title.clone(),
            thumbnail: self.thumbnail.clone(),
            is_audio_only: self.kind == "audio" || AUDIO_FORMATS.contains(&self.format.as_str()),
            audio_format: if AUDIO_FORMATS.contains(&self.format.as_str()) {
                self.format.clone()
            } else {
                settings.preferred_audio_format.clone()
            },
            video_format: if VIDEO_FORMATS.contains(&self.format.as_str()) {
                self.format.clone()
            } else {
                settings.preferred_video_format.clone()
            },
            save_history: settings.save_history,
            ..Job::default()
        })
    }
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct State {
    #[serde(flatten)]
    pub settings: Settings,
    pub persisted_queue: Vec<Job>,
    pub history: Vec<History>,
}

pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new() -> Self {
        if let Some(directory) = std::env::var_os("MOONVAULT_DATA_DIR") {
            return Self {
                path: PathBuf::from(directory).join("native.json"),
            };
        }
        let root = BaseDirs::new()
            .map(|d| d.config_dir().to_owned())
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            path: root.join("moonvault").join("native.json"),
        }
    }

    pub fn load(&self) -> io::Result<State> {
        let legacy = self.path.with_file_name("config.json");
        let (bytes, from_legacy) = match fs::read(&self.path) {
            Ok(bytes) => (bytes, false),
            Err(e) if e.kind() == io::ErrorKind::NotFound => match fs::read(legacy) {
                Ok(bytes) => (bytes, true),
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(State::default()),
                Err(e) => return Err(e),
            },
            Err(e) => return Err(e),
        };
        let mut data: State = serde_json::from_slice(&bytes)?;
        if from_legacy {
            data.settings.theme = match data.settings.theme.as_str() {
                "dark" => "default".into(),
                "light" => "default-light".into(),
                _ => data.settings.theme,
            };
            for item in &mut data.persisted_queue {
                item.video_format
                    .clone_from(&data.settings.preferred_video_format);
                item.save_history = data.settings.save_history;
            }
        }
        data.history.truncate(100);
        Ok(data)
    }

    pub fn save(
        &self,
        settings: &Settings,
        persisted_queue: Vec<&Job>,
        history: &[History],
    ) -> io::Result<()> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Snapshot<'a> {
            #[serde(flatten)]
            settings: &'a Settings,
            persisted_queue: Vec<&'a Job>,
            history: &'a [History],
        }

        let directory = self.path.parent().expect("store path has a parent");
        fs::create_dir_all(directory)?;
        let mut file = tempfile::NamedTempFile::new_in(directory)?;
        let snapshot = Snapshot {
            settings,
            persisted_queue,
            history,
        };
        {
            let mut writer = BufWriter::new(file.as_file_mut());
            serde_json::to_writer(&mut writer, &snapshot)?;
            writer.flush()?;
        }
        file.as_file().sync_all()?;
        file.persist(&self.path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_during_download_asks_by_default_and_remembers_the_choice() {
        let defaults: Settings = serde_json::from_str("{}").unwrap();
        assert!(matches!(
            defaults.active_download_close,
            ActiveDownloadClose::Ask
        ));

        let directory = tempfile::tempdir().unwrap();
        let store = Store {
            path: directory.path().join("native.json"),
        };
        for choice in [ActiveDownloadClose::Background, ActiveDownloadClose::Exit] {
            let mut state = State::default();
            state.settings.active_download_close = choice;
            let job = Job {
                url: "https://example.org/media".into(),
                title: "Mídia".into(),
                ..Job::default()
            };
            let history = [History::completed(job.clone(), PathBuf::from("media.mp4"))];
            store.save(&state.settings, vec![&job], &history).unwrap();
            let restored = store.load().unwrap();
            assert!(restored.settings.active_download_close == choice);
            assert_eq!(restored.persisted_queue[0].url, job.url);
            assert_eq!(restored.history[0].title, job.title);
        }
    }

    #[test]
    fn imports_the_electron_queue_and_leaves_its_config_in_place() {
        let directory = tempfile::tempdir().unwrap();
        let legacy = directory.path().join("config.json");
        let raw = r#"{
            "preferredAudioFormat": "opus", "preferredVideoFormat": "webm", "theme": "light", "maxConcurrent": 2,
            "persistedQueue": [{"id":"qi0","url":"https://example.org/media","isAudioOnly":true,
              "audioFormat":"opus","title":"Música","formatId":null,"outputDirOverride":null,
              "customFilename":null,"startTimestamp":null,"endTimestamp":null,"status":"pending"}],
            "history": [{"title":"Vídeo","url":"https://example.org/other","type":"video","format":"video"}]
        }"#;
        fs::write(&legacy, raw).unwrap();
        let store = Store {
            path: directory.path().join("native.json"),
        };
        let state = store.load().unwrap();
        assert_eq!(state.settings.theme, "default-light");
        assert_eq!(state.settings.preferred_audio_format, "opus");
        assert_eq!(state.persisted_queue[0].title, "Música");
        assert!(state.persisted_queue[0].format_id.is_empty());
        assert!(state.persisted_queue[0].is_audio_only);
        assert_eq!(state.persisted_queue[0].video_format, "webm");
        assert_eq!(
            state.history[0].repeat(&state.settings).video_format,
            "webm"
        );
        store
            .save(
                &state.settings,
                state.persisted_queue.iter().collect(),
                &state.history,
            )
            .unwrap();
        assert_eq!(fs::read_to_string(legacy).unwrap(), raw);
        assert_eq!(store.load().unwrap().persisted_queue.len(), 1);
        store.save(&Settings::default(), Vec::new(), &[]).unwrap();
        assert!(store.load().unwrap().persisted_queue.is_empty());
    }
}
