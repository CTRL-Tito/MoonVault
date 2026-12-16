use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::Arc,
    thread,
};

use gpui::{AppContext, Context, Entity, Focusable, Image, ImageFormat, PathPromptOptions, Window};

use crate::{
    input::TextInput,
    store::{History, Job, Settings, State, Store},
    worker::{self, Analysis, Control, Entry, Media, Progress},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Downloader,
    Queue,
    History,
    Settings,
    About,
}

pub const PAGES: &[(Page, &str)] = &[
    (Page::Downloader, "Baixar"),
    (Page::Queue, "Fila"),
    (Page::History, "Histórico"),
    (Page::Settings, "Configurações"),
    (Page::About, "Sobre"),
];

pub enum JobStatus {
    Pending,
    Downloading {
        percent: f32,
        details: String,
        speed: String,
    },
    Done(PathBuf),
    Failed(String),
    Cancelled,
}

pub struct QueueItem {
    pub id: usize,
    pub job: Job,
    pub status: JobStatus,
    pub control: Option<Control>,
    pub requested: bool,
}

#[derive(Clone, Copy)]
pub enum Folder {
    Video,
    Audio,
    Current,
    Cookies,
}

pub struct MoonVault {
    pub page: Page,
    pub settings: Settings,
    pub draft: Job,
    pub url: Entity<TextInput>,
    pub filename: Entity<TextInput>,
    pub start: Entity<TextInput>,
    pub end: Entity<TextInput>,
    pub languages: Entity<TextInput>,
    pub extra_args: Entity<TextInput>,
    pub search: Entity<TextInput>,
    pub media: Option<Media>,
    pub playlist: Vec<(Entry, bool)>,
    pub queue: Vec<QueueItem>,
    pub history: Vec<History>,
    pub logs: VecDeque<String>,
    pub console: bool,
    pub console_scroll: gpui::ScrollHandle,
    pub advanced: bool,
    pub format_picker: bool,
    pub queue_running: bool,
    pub sidebar_collapsed: bool,
    pub logo: Arc<Image>,
    pub wordmark: Arc<Image>,
    pub notice: String,
    pub notice_file: Option<PathBuf>,
    pub error: bool,
    pub disk_label: String,
    pub tool_label: String,
    pub pending_analysis: Option<Control>,
    pub pending_tool: Option<Control>,
    analysis_url: String,
    pub analyzed_url: String,
    disk_request: u64,
    next_id: usize,
    store: Store,
    storage_error: bool,
    #[cfg(windows)]
    notifications: Option<crate::notifications::Notifications>,
}

impl MoonVault {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = Store::new();
        let (data, notice) = match store.load() {
            Ok(data) => (data, String::new()),
            Err(error) => (
                State::default(),
                format!("Falha ao ler os dados locais: {error}"),
            ),
        };
        let storage_error = !notice.is_empty();
        let mut settings = data.settings;
        settings.max_concurrent = settings.max_concurrent.clamp(1, 5);
        let draft = Job {
            video_format: settings.preferred_video_format.clone(),
            audio_format: settings.preferred_audio_format.clone(),
            save_history: settings.save_history,
            ..Job::default()
        };
        let queue: Vec<_> = data
            .persisted_queue
            .into_iter()
            .enumerate()
            .map(|(id, job)| QueueItem {
                id,
                job,
                status: JobStatus::Pending,
                control: None,
                requested: false,
            })
            .collect();
        let url = cx.new(|cx| TextInput::new("Cole o link de um vídeo ou playlist", cx));
        let search = cx.new(|cx| TextInput::new("Buscar por título ou URL", cx));
        cx.observe(&url, |_, _, cx| cx.notify()).detach();
        cx.observe(&search, |_, _, cx| cx.notify()).detach();
        cx.observe_window_appearance(window, |_, _, cx| cx.notify())
            .detach();
        url.read(cx).focus_handle(cx).focus(window);
        #[cfg(windows)]
        let notifications =
            crate::notifications::Notifications::install(window).map(|(native, receive)| {
                let window = window.window_handle();
                cx.spawn(async move |weak, cx| {
                    while receive.recv().await.is_ok() {
                        let _ = window.update(cx, |_, window, cx| {
                            let _ =
                                weak.update(cx, |app, cx| app.switch(Page::History, window, cx));
                            window.activate_window();
                        });
                    }
                })
                .detach();
                native
            });
        let mut app = Self {
            page: Page::Downloader,
            draft,
            settings,
            url,
            search,
            filename: cx.new(|cx| TextInput::new("Nome do arquivo (opcional)", cx)),
            start: cx.new(|cx| TextInput::new("Início · 00:00:00", cx)),
            end: cx.new(|cx| TextInput::new("Fim · 00:00:00", cx)),
            languages: cx.new(|cx| TextInput::new("Idiomas das legendas · pt.*,en.*", cx)),
            extra_args: cx.new(|cx| TextInput::new("Argumentos do yt-dlp (opcional)", cx)),
            media: None,
            playlist: Vec::new(),
            next_id: queue.len(),
            queue,
            history: data.history,
            logs: VecDeque::new(),
            console: false,
            console_scroll: gpui::ScrollHandle::new(),
            advanced: false,
            format_picker: false,
            queue_running: false,
            sidebar_collapsed: false,
            logo: Arc::new(Image::from_bytes(
                ImageFormat::Png,
                include_bytes!("../logos/moonvault-icon.png").to_vec(),
            )),
            wordmark: Arc::new(Image::from_bytes(
                ImageFormat::Png,
                include_bytes!("../logos/moonvault-name.png").to_vec(),
            )),
            notice,
            notice_file: None,
            error: storage_error,
            disk_label: String::new(),
            tool_label: String::new(),
            pending_analysis: None,
            pending_tool: None,
            analysis_url: String::new(),
            analyzed_url: String::new(),
            disk_request: 0,
            store,
            storage_error,
            #[cfg(windows)]
            notifications,
        };
        app.refresh_disk(cx);
        app
    }

    pub fn switch(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.page = page;
        if page == Page::Downloader {
            self.url.read(cx).focus_handle(cx).focus(window);
        }
        cx.notify();
    }

    pub fn result(&mut self, message: impl Into<String>, error: bool) {
        self.notice = message.into();
        self.notice_file = None;
        self.error = error;
    }

    pub fn save(&mut self, cx: &mut Context<Self>) {
        if self.storage_error {
            self.result(
                "Dados locais indisponíveis. As alterações desta sessão não foram gravadas.",
                true,
            );
        } else {
            let snapshot = State {
                settings: self.settings.clone(),
                persisted_queue: self
                    .queue
                    .iter()
                    .filter(|item| {
                        matches!(
                            item.status,
                            JobStatus::Pending | JobStatus::Downloading { .. }
                        )
                    })
                    .map(|item| item.job.clone())
                    .collect(),
                history: self.history.clone(),
            };
            if let Err(error) = self.store.save(snapshot) {
                self.result(format!("Falha ao salvar os dados locais: {error}"), true);
            }
        }
        cx.notify();
    }

    pub fn refresh_disk(&mut self, cx: &mut Context<Self>) {
        self.disk_request += 1;
        let request_id = self.disk_request;
        self.disk_label.clear();
        let path = self.draft.destination(&self.settings).to_owned();
        let (send, receive) = async_channel::bounded(1);
        thread::spawn(move || {
            let free = path
                .ancestors()
                .find(|p| p.is_dir())
                .and_then(|p| fs2::available_space(p).ok());
            let _ = send.send_blocking(free);
        });
        cx.spawn(async move |weak, cx| {
            if let Ok(Some(bytes)) = receive.recv().await {
                let _ = weak.update(cx, |app, cx| {
                    if app.disk_request == request_id {
                        app.disk_label = format!("{:.1} GiB livres", bytes as f64 / 1_073_741_824.);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub fn choose_path(&mut self, purpose: Folder, cx: &mut Context<Self>) {
        let files = matches!(purpose, Folder::Cookies);
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files,
            directories: !files,
            multiple: false,
            prompt: Some(if files {
                "Selecionar cookies.txt".into()
            } else {
                "Selecionar pasta".into()
            }),
        });
        cx.spawn(async move |weak, cx| {
            let Ok(result) = prompt.await else {
                return;
            };
            let _ = weak.update(cx, |app, cx| match result {
                Ok(Some(paths)) => {
                    let Some(path) = paths.into_iter().next() else {
                        return;
                    };
                    match purpose {
                        Folder::Video => app.settings.video_download_path = path,
                        Folder::Audio => app.settings.audio_download_path = path,
                        Folder::Cookies => app.settings.cookies_file = path,
                        Folder::Current => app.draft.output_dir_override = path,
                    }
                    if !files {
                        app.refresh_disk(cx);
                    }
                    if matches!(purpose, Folder::Current) {
                        cx.notify();
                    } else {
                        app.save(cx);
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    app.result(error.to_string(), true);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn analyze(&mut self, playlist: bool, cx: &mut Context<Self>) {
        if self.pending_analysis.is_some() {
            return;
        }
        let url = self.url.read(cx).text().trim().to_owned();
        if worker::web_url(&url).is_none() {
            self.result("Cole um link HTTP ou HTTPS válido.", true);
            cx.notify();
            return;
        }
        self.media = None;
        self.playlist.clear();
        self.draft.format_id.clear();
        self.draft.max_height = None;
        self.analysis_url.clone_from(&url);
        self.analyzed_url.clear();
        self.result("", false);
        let control = Control::default();
        self.pending_analysis = Some(control.clone());
        let settings = self.settings.clone();
        let (send, receive) = async_channel::bounded(1);
        thread::spawn(move || {
            let outcome = worker::analyze(&url, playlist, &settings, &control);
            let _ = send.send_blocking((outcome, control.cancelled()));
        });
        cx.spawn(async move |weak, cx| {
            let Ok((result, cancelled)) = receive.recv().await else {
                return;
            };
            let _ = weak.update(cx, |app, cx| {
                app.pending_analysis = None;
                if cancelled {
                    app.result("Análise cancelada.", false);
                } else if app.url.read(cx).text().trim() == app.analysis_url {
                    match result {
                        Ok(Analysis::Media(mut media)) => {
                            media.formats.retain(|format| {
                                format.height.is_some() && format.vcodec.as_deref() != Some("none")
                            });
                            media.formats.sort_by_key(|f| std::cmp::Reverse(f.height));
                            media.formats.dedup_by_key(|f| f.height);
                            app.media = Some(media);
                            app.analyzed_url.clone_from(&app.analysis_url);
                        }
                        Ok(Analysis::Playlist(entries)) => {
                            app.playlist = entries.into_iter().map(|entry| (entry, true)).collect();
                            app.analyzed_url.clone_from(&app.analysis_url);
                        }
                        Err(error) => app.result(error, true),
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn stage(&mut self, start_now: bool, cx: &mut Context<Self>) {
        let url = self.url.read(cx).text().trim().to_owned();
        if worker::web_url(&url).is_none() {
            self.result("Cole um link HTTP ou HTTPS válido.", true);
            cx.notify();
            return;
        }
        let mut draft = self.draft.clone();
        draft.custom_filename = self.filename.read(cx).text().trim().to_owned();
        draft.start_timestamp = self.start.read(cx).text().trim().to_owned();
        draft.end_timestamp = self.end.read(cx).text().trim().to_owned();
        draft.sub_langs = self
            .languages
            .read(cx)
            .text()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
        let Some(extra_args) = shlex::split(self.extra_args.read(cx).text()) else {
            self.result("Confira as aspas nos argumentos do yt-dlp.", true);
            cx.notify();
            return;
        };
        draft.extra_args = extra_args;
        if let Err(error) = worker::section(&draft.start_timestamp, &draft.end_timestamp) {
            self.result(error, true);
            cx.notify();
            return;
        }
        let same_url = url == self.analyzed_url;
        let jobs = if same_url && !self.playlist.is_empty() {
            self.playlist
                .iter()
                .filter(|(_, selected)| *selected)
                .filter_map(|(entry, _)| {
                    Some(Job {
                        url: entry.link()?.to_owned(),
                        title: entry.title.clone(),
                        thumbnail: entry.thumbnail.clone(),
                        custom_filename: String::new(),
                        format_id: String::new(),
                        ..draft.clone()
                    })
                })
                .collect::<Vec<_>>()
        } else {
            let media = self.media.as_ref().filter(|_| same_url);
            if !same_url {
                draft.format_id.clear();
                draft.max_height = None;
            }
            vec![Job {
                title: media
                    .map(|m| m.title.clone())
                    .filter(|title| !title.is_empty())
                    .unwrap_or_else(|| url.clone()),
                thumbnail: media.and_then(|media| media.thumbnail.clone()),
                url,
                ..draft
            }]
        };
        if jobs.is_empty() {
            self.result("Selecione pelo menos um item da playlist.", true);
            cx.notify();
            return;
        }
        self.enqueue(jobs, start_now, cx);
    }

    pub fn enqueue(&mut self, jobs: Vec<Job>, start_now: bool, cx: &mut Context<Self>) {
        let count = jobs.len();
        for job in jobs {
            self.queue.push(QueueItem {
                id: self.next_id,
                job,
                status: JobStatus::Pending,
                control: None,
                requested: start_now,
            });
            self.next_id += 1;
        }
        self.result(
            if start_now {
                "Download solicitado.".into()
            } else if count == 1 {
                "Item adicionado à fila.".into()
            } else {
                format!("{count} itens adicionados à fila.")
            },
            false,
        );
        self.save(cx);
        self.pump_queue(cx);
    }

    pub fn start_queue(&mut self, cx: &mut Context<Self>) {
        self.queue_running = true;
        self.pump_queue(cx);
    }

    pub fn pump_queue(&mut self, cx: &mut Context<Self>) {
        let active = self
            .queue
            .iter()
            .filter(|item| item.control.is_some())
            .count();
        let free = self.settings.max_concurrent.saturating_sub(active);
        let pending: Vec<_> = self
            .queue
            .iter()
            .filter(|item| {
                matches!(item.status, JobStatus::Pending) && (self.queue_running || item.requested)
            })
            .take(free)
            .map(|item| item.id)
            .collect();
        if active == 0 && pending.is_empty() {
            self.queue_running = false;
        }
        for id in pending {
            self.start_job(id, cx);
        }
        cx.notify();
    }

    fn start_job(&mut self, id: usize, cx: &mut Context<Self>) {
        let Some(item) = self.queue.iter_mut().find(|item| item.id == id) else {
            return;
        };
        let control = Control::default();
        item.control = Some(control.clone());
        item.requested = false;
        item.status = JobStatus::Downloading {
            percent: 0.,
            details: "Preparando…".into(),
            speed: String::new(),
        };
        let job = item.job.clone();
        let settings = self.settings.clone();
        let format = if job.is_audio_only {
            &job.audio_format
        } else {
            &job.video_format
        };
        self.add_log(format!(
            "#{} · Iniciando {} ({})",
            id + 1,
            job.title,
            format.to_uppercase()
        ));
        self.add_log(format!(
            "#{} · Destino: {}",
            id + 1,
            job.destination(&settings).display()
        ));
        let (progress_tx, progress_rx) = async_channel::bounded(32);
        let (done_tx, done_rx) = async_channel::bounded(1);
        thread::spawn(move || {
            let result = worker::download(&job, &settings, &control, &progress_tx);
            drop(progress_tx);
            let _ = done_tx.send_blocking((result, control.cancelled()));
        });
        cx.spawn(async move |weak, cx| {
            while let Ok(progress) = progress_rx.recv().await {
                if weak
                    .update(cx, |app, cx| app.progress(id, progress, cx))
                    .is_err()
                {
                    return;
                }
            }
            if let Ok((result, cancelled)) = done_rx.recv().await {
                let _ = weak.update(cx, |app, cx| app.finish_job(id, result, cancelled, cx));
            }
        })
        .detach();
    }

    fn progress(&mut self, id: usize, progress: Progress, cx: &mut Context<Self>) {
        let Some(item) = self.queue.iter_mut().find(|item| item.id == id) else {
            return;
        };
        match progress {
            Progress::Download {
                percent,
                speed,
                eta,
            } => {
                item.status = JobStatus::Downloading {
                    percent,
                    details: if eta == "NA" || eta.is_empty() {
                        "Baixando…".into()
                    } else {
                        format!("Tempo restante: {eta}")
                    },
                    speed: if speed == "NA" || speed == "Unknown" {
                        String::new()
                    } else {
                        speed
                    },
                };
            }
            Progress::Processing | Progress::Trimming => {
                item.status = JobStatus::Downloading {
                    percent: 100.,
                    details: if matches!(progress, Progress::Trimming) {
                        "Recortando arquivo…".into()
                    } else {
                        "Processando arquivo…".into()
                    },
                    speed: String::new(),
                }
            }
            Progress::Thumbnail(url) => item.job.thumbnail = Some(url),
            Progress::Log(lines) => {
                for line in lines {
                    self.add_log(format!("#{} · {line}", id + 1));
                }
                if !self.console {
                    return;
                }
            }
        }
        if self.page == Page::Queue || self.page == Page::Downloader || self.console {
            cx.notify();
        }
    }

    fn finish_job(
        &mut self,
        id: usize,
        outcome: Result<PathBuf, String>,
        cancelled: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.queue.iter_mut().find(|item| item.id == id) else {
            return;
        };
        item.control = None;
        let (message, error, file) = match outcome {
            _ if cancelled => {
                item.status = JobStatus::Cancelled;
                (format!("Cancelado · {}", item.job.title), false, None)
            }
            Ok(path) => {
                item.status = JobStatus::Done(path.clone());
                if item.job.save_history {
                    self.history
                        .insert(0, History::completed(item.job.clone(), path.clone()));
                    self.history.truncate(100);
                }
                (format!("Concluído · {}", item.job.title), false, Some(path))
            }
            Err(error) => {
                item.status = JobStatus::Failed(error.clone());
                if item.job.save_history {
                    let mut entry = History::completed(item.job.clone(), PathBuf::new());
                    entry.failed = true;
                    self.history.insert(0, entry);
                    self.history.truncate(100);
                }
                (error, true, None)
            }
        };
        #[cfg(windows)]
        let notification_body = if error {
            format!("{} · {message}", item.job.title)
        } else {
            item.job.title.clone()
        };
        if let Some(file) = file.as_ref() {
            self.add_log(format!("#{} · Arquivo final: {}", id + 1, file.display()));
        }
        self.add_log(format!("#{} · {message}", id + 1));
        self.result(message, error);
        self.notice_file = file;
        #[cfg(windows)]
        if self.settings.notifications && !cancelled {
            if !self
                .notifications
                .as_ref()
                .is_some_and(|native| native.show(!error, &notification_body))
            {
                self.add_log("O Windows não aceitou o aviso de notificação.".into());
            }
        }
        self.save(cx);
        self.pump_queue(cx);
    }

    pub fn add_log(&mut self, message: String) {
        if self.console {
            self.console_scroll.scroll_to_bottom();
        }
        if self.logs.len() == 120 {
            self.logs.pop_front();
        }
        let now = time::OffsetDateTime::now_utc();
        self.logs.push_back(format!(
            "{:02}:{:02}:{:02}  {message}",
            now.hour(),
            now.minute(),
            now.second()
        ));
    }

    pub fn cancel_processes(&self) {
        for control in self
            .queue
            .iter()
            .filter_map(|item| item.control.as_ref())
            .chain(self.pending_analysis.as_ref())
            .chain(self.pending_tool.as_ref())
        {
            control.cancel();
        }
    }

    pub fn check_tools(&mut self, update: bool, cx: &mut Context<Self>) {
        if self.pending_tool.is_some() {
            return;
        }
        let control = Control::default();
        self.pending_tool = Some(control.clone());
        self.tool_label = if update {
            "Atualizando yt-dlp…"
        } else {
            "Verificando ferramentas…"
        }
        .into();
        let (send, receive) = async_channel::bounded(1);
        thread::spawn(move || {
            let result = if update {
                worker::tool_output("yt-dlp", &["--ignore-config", "-U"], &control)
            } else {
                let yt = worker::tool_output("yt-dlp", &["--ignore-config", "--version"], &control);
                let ffmpeg = worker::tool_output("ffmpeg", &["-hide_banner", "-version"], &control);
                let runtimes = worker::javascript_runtimes()
                    .map(|(name, _)| name)
                    .collect::<Vec<_>>();
                Ok(format!(
                    "yt-dlp {} · FFmpeg {} · JavaScript {}",
                    yt.unwrap_or_else(|_| "indisponível".into()),
                    if ffmpeg.is_ok() {
                        "disponível"
                    } else {
                        "indisponível"
                    },
                    if runtimes.is_empty() {
                        "indisponível".into()
                    } else {
                        runtimes.join(", ")
                    },
                ))
            };
            let _ = send.send_blocking(result);
        });
        cx.spawn(async move |weak, cx| {
            let Ok(result) = receive.recv().await else {
                return;
            };
            let _ = weak.update(cx, |app, cx| {
                app.pending_tool = None;
                match result {
                    Ok(message) => app.tool_label = message,
                    Err(error) => {
                        app.result(error.clone(), true);
                        app.tool_label = error;
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn open(&mut self, path: &Path, cx: &mut Context<Self>) {
        if let Err(error) = open::that_detached(path) {
            self.result(format!("Não foi possível abrir o destino: {error}"), true);
            cx.notify();
        }
    }
}
