use gpui::{
    Context, Div, Focusable, FontWeight, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Styled, div, prelude::*, px, rgb, uniform_list,
};

use crate::{
    app::{Folder, MoonVault},
    store::{AUDIO_FORMATS, VIDEO_FORMATS},
    theme::Theme,
    worker::Media,
};

use super::{
    action, card, column, duration, field, heading, icon, label, pill, row, scroll_page, section,
    toggle, wrap,
};

impl MoonVault {
    pub(super) fn downloader(&self, t: Theme, cx: &Context<Self>) -> impl IntoElement {
        let lang = self.language;
        let analyzed = self.url.read(cx).text().trim() == self.analyzed_url;
        let media = self.media.as_ref().filter(|_| analyzed);
        let has_playlist = analyzed && !self.playlist.is_empty();

        scroll_page("downloader")
            .on_key_down(cx.listener(|app, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "enter"
                    && app.url.read(cx).focus_handle(cx).is_focused(window)
                {
                    app.stage(true, cx);
                }
            }))
            .child(
                column()
                    .w_full()
                    .max_w(px(790.))
                    .mx_auto()
                    .gap_5()
                    .child(heading(lang.text("Baixar mídia", "Download media")).text_size(px(34.)))
                    .child(
                        card(t)
                            .p_5()
                            .gap_4()
                            .rounded(px(18.))
                            .child(self.link_field(t, cx))
                            .when_some(
                                media.filter(|media| !media.title.is_empty()),
                                |card, media| {
                                    let info =
                                        [media.uploader.clone(), media.duration.map(duration)]
                                            .into_iter()
                                            .flatten()
                                            .collect::<Vec<_>>()
                                            .join(" · ");
                                    card.child(
                                        column()
                                            .gap_1()
                                            .py_2()
                                            .child(
                                                div()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .child(media.title.clone()),
                                            )
                                            .when(!info.is_empty(), |col| {
                                                col.child(label(info, t))
                                            }),
                                    )
                                },
                            )
                            .when(has_playlist, |card| card.child(self.playlist_picker(t, cx)))
                            .child(self.output_picker(t, cx))
                            .children(self.quality_picker(media, has_playlist, t, cx))
                            .when(self.advanced, |card| {
                                card.child(self.advanced_options(has_playlist, t, cx))
                            })
                            .child(
                                wrap()
                                    .border_t_1()
                                    .border_color(rgb(t.elevated))
                                    .pt_4()
                                    .child(
                                        action(
                                            "advanced",
                                            if self.advanced {
                                                lang.text("Ocultar opções", "Hide options")
                                            } else {
                                                lang.text("Mais opções", "More options")
                                            },
                                            t,
                                            false,
                                            cx,
                                            |app, _, cx| {
                                                app.advanced = !app.advanced;
                                                cx.notify();
                                            },
                                        )
                                        .border_color(gpui::transparent_black())
                                        .child(icon("settings", t.secondary)),
                                    )
                                    .child(div().flex_1())
                                    .child(action(
                                        "enqueue",
                                        lang.text("Adicionar à fila", "Add to queue"),
                                        t,
                                        false,
                                        cx,
                                        |app, _, cx| app.stage(false, cx),
                                    ))
                                    .child(
                                        action(
                                            "download",
                                            lang.text("Baixar", "Download"),
                                            t,
                                            true,
                                            cx,
                                            |app, _, cx| app.stage(true, cx),
                                        )
                                        .h(px(40.))
                                        .px_4()
                                        .child(icon("download", t.accent_text)),
                                    ),
                            ),
                    )
                    .children(
                        self.queue
                            .iter()
                            .filter(|item| item.control.is_some())
                            .map(|item| self.queue_row(item.id, t, cx)),
                    ),
            )
    }

    fn link_field(&self, t: Theme, cx: &Context<Self>) -> Div {
        let lang = self.language;
        column()
            .gap_2()
            .child(section(lang.text(
                "Link do vídeo ou da playlist",
                "Video or playlist link",
            )))
            .child(
                row()
                    .gap_2()
                    .px_3()
                    .py_1()
                    .bg(rgb(t.bg))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(rgb(t.elevated))
                    .child(icon("link", t.accent))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .child(self.url.clone()),
                    )
                    .child(
                        action(
                            "paste-link",
                            lang.text("Colar", "Paste"),
                            t,
                            false,
                            cx,
                            |app, window, cx| {
                                if let Some(text) =
                                    cx.read_from_clipboard().and_then(|item| item.text())
                                {
                                    app.url
                                        .update(cx, |input, cx| input.set_text(text.trim(), cx));
                                }
                                app.url.read(cx).focus_handle(cx).focus(window);
                            },
                        )
                        .border_color(gpui::transparent_black())
                        .h(px(30.)),
                    ),
            )
            .child(
                row()
                    .gap_2()
                    .when(self.pending_analysis.is_none(), |row| {
                        row.child(
                            action(
                                "analyze",
                                lang.text("Ver qualidades", "View qualities"),
                                t,
                                false,
                                cx,
                                |app, _, cx| app.analyze(false, cx),
                            )
                            .border_color(gpui::transparent_black())
                            .h(px(30.)),
                        )
                        .child(
                            action(
                                "playlist",
                                lang.text("Ler playlist", "Read playlist"),
                                t,
                                false,
                                cx,
                                |app, _, cx| app.analyze(true, cx),
                            )
                            .border_color(gpui::transparent_black())
                            .h(px(30.)),
                        )
                    })
                    .when(self.pending_analysis.is_some(), |row| {
                        row.child(label(lang.text("Analisando link…", "Analyzing link…"), t))
                            .child(action(
                                "cancel-analysis",
                                lang.text("Cancelar", "Cancel"),
                                t,
                                false,
                                cx,
                                |app, _, _| {
                                    if let Some(control) = &app.pending_analysis {
                                        control.cancel();
                                    }
                                },
                            ))
                    }),
            )
    }

    fn output_picker(&self, t: Theme, cx: &Context<Self>) -> Div {
        let lang = self.language;
        let audio = self.draft.is_audio_only;
        let selected = if audio {
            &self.draft.audio_format
        } else {
            &self.draft.video_format
        };
        let formats = if audio { AUDIO_FORMATS } else { VIDEO_FORMATS };
        column()
            .gap_2()
            .child(
                wrap()
                    .justify_between()
                    .child(
                        row().gap_1().p_1().rounded(px(11.)).bg(rgb(t.bg)).children(
                            [
                                (false, lang.text("Vídeo", "Video"), "video"),
                                (true, lang.text("Áudio", "Audio"), "audio"),
                            ]
                            .into_iter()
                            .map(|(is_audio, title, glyph)| {
                                let active = audio == is_audio;
                                pill(glyph, title, active, t, cx, move |app, _, cx| {
                                    if app.draft.is_audio_only != is_audio {
                                        app.draft.is_audio_only = is_audio;
                                        app.refresh_disk(cx);
                                    }
                                    cx.notify();
                                })
                                .min_w(px(86.))
                                .border_color(gpui::transparent_black())
                                .when(!active, |button| button.bg(rgb(t.bg)))
                                .child(icon(glyph, if active { t.accent } else { t.secondary }))
                            }),
                        ),
                    )
                    .child(
                        action(
                            "format-picker",
                            format!(
                                "{}   {}",
                                lang.text("Formato", "Format"),
                                selected.to_ascii_uppercase()
                            ),
                            t,
                            false,
                            cx,
                            |app, _, cx| {
                                app.format_picker = !app.format_picker;
                                cx.notify();
                            },
                        )
                        .h(px(38.))
                        .child(icon("chevron", t.secondary)),
                    ),
            )
            .when(self.format_picker, |col| {
                col.child(
                    wrap().children(formats.iter().enumerate().map(|(index, &value)| {
                        pill(
                            ("format", index),
                            value.to_ascii_uppercase(),
                            selected == value,
                            t,
                            cx,
                            move |app, _, cx| {
                                if app.draft.is_audio_only {
                                    app.draft.audio_format = value.into();
                                } else {
                                    app.draft.video_format = value.into();
                                }
                                app.format_picker = false;
                                cx.notify();
                            },
                        )
                    })),
                )
            })
    }

    fn quality_picker(
        &self,
        media: Option<&Media>,
        has_playlist: bool,
        t: Theme,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let lang = self.language;
        if self.draft.is_audio_only {
            return None;
        }
        let qualities: Vec<u32> = if has_playlist {
            vec![480, 720, 1080, 2160]
        } else {
            media
                .into_iter()
                .flat_map(|media| media.formats.iter().filter_map(|format| format.height))
                .collect()
        };
        if qualities.is_empty() {
            return None;
        }
        Some(
            column()
                .gap_2()
                .child(label(
                    lang.text("Qualidade preferida", "Preferred quality"),
                    t,
                ))
                .child(
                    wrap()
                        .child(pill(
                            "auto-quality",
                            lang.text("Automática", "Automatic"),
                            self.draft.max_height.is_none(),
                            t,
                            cx,
                            |app, _, cx| {
                                app.draft.max_height = None;
                                app.draft.format_id.clear();
                                cx.notify();
                            },
                        ))
                        .children(qualities.into_iter().map(|height| {
                            pill(
                                ("quality", height as usize),
                                format!("{height}p"),
                                self.draft.max_height == Some(height),
                                t,
                                cx,
                                move |app, _, cx| {
                                    app.draft.max_height = Some(height);
                                    app.draft.format_id.clear();
                                    cx.notify();
                                },
                            )
                        })),
                ),
        )
    }

    fn advanced_options(&self, has_playlist: bool, t: Theme, cx: &Context<Self>) -> Div {
        let lang = self.language;
        let destination = self.draft.destination(&self.settings).display().to_string();
        column()
            .gap_3()
            .rounded(px(12.))
            .bg(rgb(t.bg))
            .p_3()
            .when(!has_playlist, |col| {
                col.child(field(&self.filename, t, false))
            })
            .child(
                wrap()
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(label(
                                lang.text("Pasta de destino", "Destination folder"),
                                t,
                            ))
                            .child(div().truncate().child(destination))
                            .when(!self.disk_label.is_empty(), |col| {
                                col.child(label(self.disk_label.get(lang).to_owned(), t))
                            }),
                    )
                    .child(action(
                        "destination",
                        lang.text("Trocar pasta", "Change folder"),
                        t,
                        false,
                        cx,
                        |app, _, cx| app.choose_path(Folder::Current, cx),
                    ))
                    .when(
                        !self.draft.output_dir_override.as_os_str().is_empty(),
                        |row| {
                            row.child(action(
                                "default-path",
                                lang.text("Usar padrão", "Use default"),
                                t,
                                false,
                                cx,
                                |app, _, cx| {
                                    app.draft.output_dir_override.clear();
                                    app.refresh_disk(cx);
                                    cx.notify();
                                },
                            ))
                        },
                    ),
            )
            .child(
                wrap()
                    .child(toggle(
                        "chapters",
                        lang.text("Capítulos", "Chapters"),
                        self.draft.embed_chapters,
                        t,
                        cx,
                        |app| &mut app.draft.embed_chapters,
                    ))
                    .child(toggle(
                        "subtitles",
                        lang.text("Legendas", "Subtitles"),
                        self.draft.embed_subs,
                        t,
                        cx,
                        |app| &mut app.draft.embed_subs,
                    ))
                    .child(toggle(
                        "thumbnail",
                        lang.text("Miniatura", "Thumbnail"),
                        self.draft.save_thumbnail,
                        t,
                        cx,
                        |app| &mut app.draft.save_thumbnail,
                    ))
                    .child(toggle(
                        "description",
                        lang.text("Descrição", "Description"),
                        self.draft.save_description,
                        t,
                        cx,
                        |app| &mut app.draft.save_description,
                    )),
            )
            .when(self.draft.embed_subs, |col| {
                col.child(field(&self.languages, t, false))
            })
            .child(
                row()
                    .gap_2()
                    .child(field(&self.start, t, false).flex_1())
                    .child(field(&self.end, t, false).flex_1()),
            )
            .child(
                wrap()
                    .child(toggle(
                        "fast-trim",
                        lang.text("Corte rápido", "Quick trim"),
                        self.draft.fast_trim,
                        t,
                        cx,
                        |app| &mut app.draft.fast_trim,
                    ))
                    .child(toggle(
                        "preserve-files",
                        lang.text("Preservar arquivos", "Keep existing files"),
                        self.draft.no_overwrites,
                        t,
                        cx,
                        |app| &mut app.draft.no_overwrites,
                    ))
                    .child(toggle(
                        "keep-history",
                        lang.text("Salvar no histórico", "Save to history"),
                        self.draft.save_history,
                        t,
                        cx,
                        |app| &mut app.draft.save_history,
                    )),
            )
            .child(field(&self.extra_args, t, false))
    }

    fn playlist_picker(&self, t: Theme, cx: &Context<Self>) -> Div {
        let lang = self.language;
        let selected = self
            .playlist
            .iter()
            .filter(|(_, selected)| *selected)
            .count();
        let count = self.playlist.len();
        column()
            .gap_2()
            .border_t_1()
            .border_color(rgb(t.elevated))
            .pt_3()
            .child(
                wrap()
                    .child(
                        label(
                            format!(
                                "{selected} {} {count} {}",
                                lang.text("de", "of"),
                                lang.text("selecionados", "selected")
                            ),
                            t,
                        )
                        .flex_1(),
                    )
                    .child(action(
                        "select-all",
                        lang.text("Selecionar todos", "Select all"),
                        t,
                        false,
                        cx,
                        |app, _, cx| {
                            for (_, selected) in &mut app.playlist {
                                *selected = true;
                            }
                            cx.notify();
                        },
                    ))
                    .child(action(
                        "select-none",
                        lang.text("Desmarcar todos", "Deselect all"),
                        t,
                        false,
                        cx,
                        |app, _, cx| {
                            for (_, selected) in &mut app.playlist {
                                *selected = false;
                            }
                            cx.notify();
                        },
                    )),
            )
            .child(
                uniform_list(
                    "playlist-items",
                    count,
                    cx.processor(move |app, range: std::ops::Range<usize>, _, cx| {
                        range
                            .map(|index| {
                                let (entry, selected) = &app.playlist[index];
                                row()
                                    .w_full()
                                    .h(px(37.))
                                    .gap_2()
                                    .child(
                                        pill(
                                            ("playlist-item", index),
                                            if *selected { "✓" } else { "○" },
                                            *selected,
                                            t,
                                            cx,
                                            move |app, _, cx| {
                                                app.playlist[index].1 = !app.playlist[index].1;
                                                cx.notify();
                                            },
                                        )
                                        .w(px(36.)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .child(entry.title.clone()),
                                    )
                                    .when_some(entry.duration, |row, seconds| {
                                        row.child(label(duration(seconds), t))
                                    })
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .w_full()
                .h(px((count.min(5) * 37) as f32)),
            )
    }
}
