use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::Arc,
    thread,
};

use gpui::{
    AppContext, Context, Entity, FocusHandle, Focusable, Image, ImageFormat, PathPromptOptions,
    RenderImage, Window,
};

use crate::{
    input::TextInput,
    language::{Language, LanguageSetting, Text, message},
    releases,
    store::{ActiveDownloadClose, History, Job, Settings, State, Store},
    tool_setup::{self, MissingTools},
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

pub const PAGES: &[(Page, (&str, &str))] = &[
    (Page::Downloader, ("Baixar", "Download")),
    (Page::Queue, ("Fila", "Queue")),
    (Page::History, ("Histórico", "History")),
    (Page::Settings, ("Configurações", "Settings")),
    (Page::About, ("Sobre", "About")),
];

fn interface_logo() -> Arc<RenderImage> {
    // The largest use is 56 logical pixels, so 256px also covers 400% DPI.
    let mut pixels = image::load_from_memory_with_format(
        include_bytes!("../logos/moonvault-icon.png"),
        image::ImageFormat::Png,
    )
    .expect("embedded MoonVault icon is a valid PNG")
    .thumbnail(256, 256)
    .into_rgba8();
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Arc::new(RenderImage::new([image::Frame::new(pixels)]))
}

pub enum JobStatus {
    Pending,
    Downloading {
        percent: f32,
        details: Text,
        speed: String,
    },
    Done(PathBuf),
    Failed(Text),
    Cancelled,
}

pub struct QueueItem {
    pub id: usize,
    pub job: Job,
    pub status: JobStatus,
    pub control: Option<Control>,
    pub requested: bool,
    title_requested: bool,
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
    pub language: Language,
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
    pub logs: VecDeque<Text>,
    pub console: bool,
    pub console_scroll: gpui::ScrollHandle,
    pub advanced: bool,
    pub format_picker: bool,
    pub queue_running: bool,
    pub sidebar_collapsed: bool,
    pub logo: Arc<RenderImage>,
    pub wordmark: Arc<Image>,
    pub notice: Text,
    pub notice_file: Option<PathBuf>,
    pub error: bool,
    pub disk_label: Text,
    pub tool_label: Text,
    pub pending_analysis: Option<Control>,
    pub pending_tool: Option<Control>,
    pending_title: Option<(usize, Control)>,
    pub available_update: Option<releases::Update>,
    pub missing_tools: Option<MissingTools>,
    pub close_confirmation: Option<bool>,
    pub dialog_buttons: [FocusHandle; 3],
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
            Ok(data) => (data, Text::default()),
            Err(error) => (
                State::default(),
                message!(
                    "Falha ao ler os dados locais: {error}",
                    "Could not read local data: {error}"
                ),
            ),
        };
        let storage_error = !notice.is_empty();
        let mut settings = data.settings;
        let language = settings.language.resolve();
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
                title_requested: false,
            })
            .collect();
        let input = |cx: &mut Context<Self>, portuguese, english| {
            cx.new(|cx| TextInput::new(Text::new(portuguese, english), language, cx))
        };
        let url = input(
            cx,
            "Cole o link de um vídeo ou playlist",
            "Paste a video or playlist link",
        );
        let search = input(cx, "Buscar por título ou URL", "Search by title or URL");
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
            language,
            url,
            search,
            filename: input(cx, "Nome do arquivo (opcional)", "File name (optional)"),
            start: input(cx, "Início · 00:00:00", "Start · 00:00:00"),
            end: input(cx, "Fim · 00:00:00", "End · 00:00:00"),
            languages: input(
                cx,
                "Idiomas das legendas · pt.*,en.*",
                "Subtitle languages · pt.*,en.*",
            ),
            extra_args: input(
                cx,
                "Argumentos do yt-dlp (opcional)",
                "yt-dlp arguments (optional)",
            ),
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
            logo: interface_logo(),
            wordmark: Arc::new(Image::from_bytes(
                ImageFormat::Png,
                include_bytes!("../logos/moonvault-name.png").to_vec(),
            )),
            notice,
            notice_file: None,
            error: storage_error,
            disk_label: Text::default(),
            tool_label: Text::default(),
            pending_analysis: None,
            pending_tool: None,
            pending_title: None,
            available_update: None,
            missing_tools: None,
            close_confirmation: None,
            dialog_buttons: std::array::from_fn(|_| cx.focus_handle()),
            analysis_url: String::new(),
            analyzed_url: String::new(),
            disk_request: 0,
            store,
            storage_error,
            #[cfg(windows)]
            notifications,
        };
        app.refresh_disk(cx);
        app.offer_tool_setup(window, cx, false);
        let window_handle = window.window_handle();
        cx.spawn(async move |weak, cx| {
            if let Some(update) = releases::check().await {
                let _ = window_handle.update(cx, |_, window, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.available_update = Some(update);
                        if app.close_confirmation.is_none() && app.missing_tools.is_none() {
                            window.focus(&app.dialog_buttons[0]);
                        }
                        cx.notify();
                    });
                });
            }
        })
        .detach();
        app
    }

    pub fn switch(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.page = page;
        if page == Page::Downloader {
            self.url.read(cx).focus_handle(cx).focus(window);
        } else if page == Page::Queue {
            self.lookup_next_title(cx);
        }
        cx.notify();
    }

    pub fn set_language(&mut self, setting: LanguageSetting, cx: &mut Context<Self>) {
        self.settings.language = setting;
        let language = setting.resolve();
        if self.language != language {
            self.language = language;
            for input in [
                &self.url,
                &self.search,
                &self.filename,
                &self.start,
                &self.end,
                &self.languages,
                &self.extra_args,
            ] {
                input.update(cx, |input, cx| input.set_language(language, cx));
            }
        }
        self.save(cx);
    }

    pub fn result(&mut self, message: impl Into<Text>, error: bool) {
        self.notice = message.into();
        self.notice_file = None;
        self.error = error;
    }

    pub fn save(&mut self, cx: &mut Context<Self>) {
        if self.storage_error {
            self.result(
                Text::new(
                    "Dados locais indisponíveis. As alterações desta sessão não foram gravadas.",
                    "Local data is unavailable. Changes from this session were not saved.",
                ),
                true,
            );
        } else {
            let persisted_queue = self
                .queue
                .iter()
                .filter(|item| {
                    matches!(
                        item.status,
                        JobStatus::Pending | JobStatus::Downloading { .. }
                    )
                })
                .map(|item| &item.job)
                .collect();
            if let Err(error) = self
                .store
                .save(&self.settings, persisted_queue, &self.history)
            {
                self.result(
                    message!(
                        "Falha ao salvar os dados locais: {error}",
                        "Could not save local data: {error}"
                    ),
                    true,
                );
            }
        }
        cx.notify();
    }

    pub fn refresh_disk(&mut self, cx: &mut Context<Self>) {
        self.disk_request += 1;
        let request_id = self.disk_request;
        self.disk_label = Text::default();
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
                        let gib = bytes as f64 / 1_073_741_824.;
                        app.disk_label = message!("{gib:.1} GiB livres", "{gib:.1} GiB free");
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
                self.language
                    .text("Selecionar cookies.txt", "Select cookies.txt")
                    .into()
            } else {
                self.language
                    .text("Selecionar pasta", "Select folder")
                    .into()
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
            self.result(
                Text::new(
                    "Cole um link HTTP ou HTTPS válido.",
                    "Paste a valid HTTP or HTTPS link.",
                ),
                true,
            );
            cx.notify();
            return;
        }
        self.media = None;
        self.playlist.clear();
        self.draft.format_id.clear();
        self.draft.max_height = None;
        self.analysis_url.clone_from(&url);
        self.analyzed_url.clear();
        self.result(Text::default(), false);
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
                    app.result(Text::new("Análise cancelada.", "Analysis canceled."), false);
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
            self.result(
                Text::new(
                    "Cole um link HTTP ou HTTPS válido.",
                    "Paste a valid HTTP or HTTPS link.",
                ),
                true,
            );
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
            self.result(
                Text::new(
                    "Confira as aspas nos argumentos do yt-dlp.",
                    "Check the quotation marks in the yt-dlp arguments.",
                ),
                true,
            );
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
                    let url = entry.link()?;
                    Some(Job {
                        url: url.to_owned(),
                        title: if entry.title.trim().is_empty() {
                            url.to_owned()
                        } else {
                            entry.title.clone()
                        },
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
                    .filter(|title| !title.trim().is_empty())
                    .unwrap_or_else(|| url.clone()),
                thumbnail: media.and_then(|media| media.thumbnail.clone()),
                url,
                ..draft
            }]
        };
        if jobs.is_empty() {
            self.result(
                Text::new(
                    "Selecione pelo menos um item da playlist.",
                    "Select at least one playlist item.",
                ),
                true,
            );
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
                title_requested: false,
            });
            self.next_id += 1;
        }
        self.result(
            if start_now {
                Text::new("Download solicitado.", "Download requested.")
            } else if count == 1 {
                Text::new("Item adicionado à fila.", "Item added to the queue.")
            } else {
                message!(
                    "{count} itens adicionados à fila.",
                    "{count} items added to the queue."
                )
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

    pub fn remove_queue_item(&mut self, id: usize, cx: &mut Context<Self>) {
        self.queue
            .retain(|item| item.id != id || !matches!(item.status, JobStatus::Pending));
        self.lookup_next_title(cx);
        self.save(cx);
    }

    fn lookup_next_title(&mut self, cx: &mut Context<Self>) {
        if let Some((id, control)) = &self.pending_title {
            if !self
                .queue
                .iter()
                .any(|item| item.id == *id && matches!(item.status, JobStatus::Pending))
            {
                control.cancel();
            }
            return;
        }
        let Some(item) = self.queue.iter_mut().find(|item| {
            matches!(item.status, JobStatus::Pending)
                && !item.title_requested
                && item.job.needs_title()
        }) else {
            return;
        };
        item.title_requested = true;
        let id = item.id;
        let job = item.job.clone();
        let settings = self.settings.clone();
        let control = Control::default();
        self.pending_title = Some((id, control.clone()));
        let (send, receive) = async_channel::bounded(1);
        thread::spawn(move || {
            let title = worker::lookup_title(&job, &settings, &control);
            let _ = send.send_blocking(title);
        });
        cx.spawn(async move |weak, cx| {
            let title = receive.recv().await.ok().flatten();
            let _ = weak.update(cx, |app, cx| {
                app.pending_title = None;
                if let Some(title) = title
                    && let Some(item) = app.queue.iter_mut().find(|item| {
                        item.id == id
                            && matches!(item.status, JobStatus::Pending)
                            && item.job.needs_title()
                    })
                {
                    item.job.title = title;
                    app.save(cx);
                }
                app.lookup_next_title(cx);
            });
        })
        .detach();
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
        self.lookup_next_title(cx);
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
            details: Text::new("Preparando…", "Preparing…"),
            speed: String::new(),
        };
        let job = item.job.clone();
        let settings = self.settings.clone();
        let format = if job.is_audio_only {
            &job.audio_format
        } else {
            &job.video_format
        };
        let format = format.to_uppercase();
        self.add_log(message!(
            "#{} · Iniciando {} ({})",
            "#{} · Starting {} ({})",
            id + 1,
            job.title,
            format
        ));
        self.add_log(message!(
            "#{} · Destino: {}",
            "#{} · Destination: {}",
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
                        Text::new("Baixando…", "Downloading…")
                    } else {
                        message!("Tempo restante: {eta}", "Time remaining: {eta}")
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
                        Text::new("Recortando arquivo…", "Trimming file…")
                    } else {
                        Text::new("Processando arquivo…", "Processing file…")
                    },
                    speed: String::new(),
                }
            }
            Progress::Title(title) => item.job.title = title,
            Progress::Thumbnail(url) => item.job.thumbnail = Some(url),
            Progress::Log(lines) => {
                for line in lines {
                    self.add_log(line.map(|line| format!("#{} · {line}", id + 1)));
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
        outcome: Result<PathBuf, Text>,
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
                (
                    message!("Cancelado · {}", "Canceled · {}", item.job.title),
                    false,
                    None,
                )
            }
            Ok(path) => {
                item.status = JobStatus::Done(path.clone());
                if item.job.save_history {
                    self.history
                        .insert(0, History::completed(item.job.clone(), path.clone()));
                    self.history.truncate(100);
                }
                (
                    message!("Concluído · {}", "Completed · {}", item.job.title),
                    false,
                    Some(path),
                )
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
            format!("{} · {}", item.job.title, message.get(self.language))
        } else {
            item.job.title.clone()
        };
        if let Some(file) = file.as_ref() {
            self.add_log(message!(
                "#{} · Arquivo final: {}",
                "#{} · Final file: {}",
                id + 1,
                file.display()
            ));
        }
        self.add_log(message.map(|message| format!("#{} · {message}", id + 1)));
        self.result(message, error);
        self.notice_file = file;
        #[cfg(windows)]
        if self.settings.notifications && !cancelled {
            if !self
                .notifications
                .as_ref()
                .is_some_and(|native| native.show(!error, &notification_body, self.language))
            {
                self.add_log(Text::new(
                    "O Windows não aceitou o aviso de notificação.",
                    "Windows did not accept the notification.",
                ));
            }
        }
        self.save(cx);
        self.pump_queue(cx);
    }

    fn add_log(&mut self, message: Text) {
        if self.console {
            self.console_scroll.scroll_to_bottom();
        }
        if self.logs.len() == 120 {
            self.logs.pop_front();
        }
        let now = time::OffsetDateTime::now_utc();
        self.logs.push_back(message.map(|message| {
            format!(
                "{:02}:{:02}:{:02}  {message}",
                now.hour(),
                now.minute(),
                now.second()
            )
        }));
    }

    pub fn request_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.queue.iter().any(|item| item.control.is_some()) {
            match self.settings.active_download_close {
                ActiveDownloadClose::Ask => {
                    self.close_confirmation.get_or_insert(false);
                    window.focus(&self.dialog_buttons[0]);
                    cx.notify();
                    return false;
                }
                ActiveDownloadClose::Background => {
                    window.minimize_window();
                    return false;
                }
                ActiveDownloadClose::Exit => {}
            }
        }
        self.cancel_processes();
        true
    }

    pub fn confirm_close(
        &mut self,
        choice: ActiveDownloadClose,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.close_confirmation == Some(true) {
            self.settings.active_download_close = choice;
            self.save(cx);
        }
        match choice {
            ActiveDownloadClose::Exit => {
                self.cancel_processes();
                window.remove_window();
            }
            ActiveDownloadClose::Background => {
                self.dismiss_dialog(window, cx);
                window.minimize_window();
            }
            ActiveDownloadClose::Ask => {}
        }
    }

    pub fn dismiss_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.close_confirmation.take().is_none() && self.missing_tools.take().is_none() {
            self.available_update = None;
        }
        if self.missing_tools.is_some() || self.available_update.is_some() {
            window.focus(&self.dialog_buttons[0]);
        } else {
            match self.page {
                Page::Downloader => self.url.read(cx).focus_handle(cx).focus(window),
                Page::History => self.search.read(cx).focus_handle(cx).focus(window),
                _ => window.blur(),
            }
        }
        cx.notify();
    }

    pub fn open_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(update) = &self.available_update else {
            return;
        };
        if let Err(error) = open::that_detached(&update.url) {
            self.result(
                message!(
                    "Não foi possível abrir a página da atualização: {error}",
                    "Could not open the update page: {error}"
                ),
                true,
            );
        }
        self.dismiss_dialog(window, cx);
    }

    fn cancel_processes(&self) {
        for control in self
            .queue
            .iter()
            .filter_map(|item| item.control.as_ref())
            .chain(self.pending_analysis.as_ref())
            .chain(self.pending_tool.as_ref())
            .chain(self.pending_title.as_ref().map(|(_, control)| control))
        {
            control.cancel();
        }
    }

    pub fn offer_tool_setup(&mut self, window: &mut Window, cx: &mut Context<Self>, manual: bool) {
        if !tool_setup::SUPPORTED || self.pending_tool.is_some() {
            return;
        }
        let window_handle = window.window_handle();
        let detection = cx
            .background_executor()
            .spawn(async { MissingTools::detect() });
        cx.spawn(async move |weak, cx| {
            let missing = detection.await;
            let _ = window_handle.update(cx, |_, window, cx| {
                let _ = weak.update(cx, |app, cx| {
                    if app.pending_tool.is_some() {
                        return;
                    }
                    if let Some(missing) = missing {
                        app.missing_tools = Some(missing);
                        if app.close_confirmation.is_none() {
                            window.focus(&app.dialog_buttons[0]);
                        }
                    } else if manual {
                        app.tool_label = Text::new(
                            "As ferramentas já estão disponíveis.",
                            "The tools are already available.",
                        );
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    #[cfg(all(windows, target_arch = "x86_64"))]
    pub fn install_tools(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.missing_tools.is_none() || self.pending_tool.is_some() {
            return;
        }
        self.dismiss_dialog(window, cx);
        let control = Control::default();
        self.pending_tool = Some(control.clone());
        self.tool_label = Text::new(
            "Baixando e instalando ferramentas…",
            "Downloading and installing tools…",
        );
        self.result(self.tool_label.clone(), false);
        let (send, receive) = async_channel::bounded(1);
        let started = thread::Builder::new()
            .name("moonvault-tool-setup".into())
            .spawn(move || {
                let result = tool_setup::install(&control).map_err(|error| error.to_string());
                let _ = send.send_blocking(result);
            });
        if let Err(error) = started {
            self.pending_tool = None;
            self.tool_label = message!(
                "Não foi possível iniciar a instalação: {error}",
                "Could not start tool installation: {error}"
            );
            self.result(self.tool_label.clone(), true);
            cx.notify();
            return;
        }
        cx.spawn(async move |weak, cx| {
            let result = receive.recv().await;
            let _ = weak.update(cx, |app, cx| {
                app.pending_tool = None;
                let (notice, failed) = match result {
                    Ok(Ok(())) => (Text::new(
                        "Ferramentas instaladas. Você já pode iniciar um download.",
                        "Tools installed. You can now start a download.",
                    ), false),
                    Ok(Err(error)) => {
                        let details = message!(
                            "Falha na instalação das ferramentas: {error}",
                            "Tool installation failed: {error}"
                        );
                        app.add_log(details.clone());
                        app.tool_label = details;
                        let notice = Text::new(
                            "A instalação falhou. Use uma pasta gravável e tente novamente em Configurações → Ferramentas.",
                            "Installation failed. Use a writable folder and try again in Settings → Tools.",
                        );
                        app.result(notice, true);
                        cx.notify();
                        return;
                    }
                    Err(_) => (Text::new(
                        "A instalação das ferramentas foi interrompida.",
                        "Tool installation was interrupted.",
                    ), true),
                };
                app.tool_label = notice.clone();
                app.result(notice, failed);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn check_tools(&mut self, update: bool, cx: &mut Context<Self>) {
        if self.pending_tool.is_some() {
            return;
        }
        let control = Control::default();
        self.pending_tool = Some(control.clone());
        self.tool_label = if update {
            Text::new("Atualizando yt-dlp…", "Updating yt-dlp…")
        } else {
            Text::new("Verificando ferramentas…", "Checking tools…")
        };
        let (send, receive) = async_channel::bounded(1);
        thread::spawn(move || {
            let result = if update {
                worker::tool_output("yt-dlp", &["--ignore-config", "-U"], &control).map(Text::from)
            } else {
                let yt = worker::tool_output("yt-dlp", &["--ignore-config", "--version"], &control);
                let ffmpeg = worker::tool_output("ffmpeg", &["-hide_banner", "-version"], &control);
                let runtimes = worker::javascript_runtimes()
                    .map(|(name, _)| name)
                    .collect::<Vec<_>>();
                let runtimes = runtimes.join(", ");
                let describe = |language: Language| {
                    let unavailable = language.text("indisponível", "unavailable");
                    let yt = yt.as_deref().unwrap_or(unavailable);
                    let ffmpeg = if ffmpeg.is_ok() {
                        language.text("disponível", "available")
                    } else {
                        unavailable
                    };
                    let js = if runtimes.is_empty() {
                        unavailable
                    } else {
                        &runtimes
                    };
                    format!("yt-dlp {yt} · FFmpeg {ffmpeg} · JavaScript {js}")
                };
                Ok(Text::new(
                    describe(Language::Portuguese),
                    describe(Language::English),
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
            self.result(
                message!(
                    "Não foi possível abrir o destino: {error}",
                    "Could not open the destination: {error}"
                ),
                true,
            );
            cx.notify();
        }
    }
}
