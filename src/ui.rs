mod downloader;
mod thumbnail;

use std::{path::PathBuf, rc::Rc};

use thumbnail::thumbnail;

use gpui::{
    ClickEvent, Context, Div, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, img, prelude::*, px,
    relative, rgb, uniform_list,
};

use crate::{
    app::{Folder, JobStatus, MoonVault, PAGES, Page},
    input::TextInput,
    store::{AUDIO_FORMATS, VIDEO_FORMATS},
    theme::{THEMES, Theme, theme},
};

const MONO: &str = "Fira Code";
const RELEASES: &str = "https://github.com/CTRL-Tito/MoonVault/releases/latest";

fn icon(name: &'static str, color: u32) -> gpui::Svg {
    gpui::svg()
        .path(name)
        .size(px(16.))
        .flex_shrink_0()
        .text_color(rgb(color))
}

impl Render for MoonVault {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(&self.settings.theme, window.appearance());
        for input in [
            &self.url,
            &self.filename,
            &self.start,
            &self.end,
            &self.languages,
            &self.extra_args,
            &self.search,
        ] {
            if !input.read(cx).has_colors(t.accent, t.muted) {
                input.update(cx, |input, cx| {
                    input.colors(t.accent, t.muted);
                    cx.notify();
                });
            }
        }
        let screen = match self.page {
            Page::Downloader => self.downloader(t, cx).into_any_element(),
            Page::Queue => self.queue_page(t, cx).into_any_element(),
            Page::History => self.history_page(t, cx).into_any_element(),
            Page::Settings => self.settings_page(t, cx).into_any_element(),
            Page::About => self.about_page(t, cx).into_any_element(),
        };
        let layout = column()
            .size_full()
            .bg(rgb(t.bg))
            .text_color(rgb(t.text))
            .font_family("Instrument Sans")
            .text_size(px(14.));
        #[cfg(windows)]
        let layout = layout.when(!window.is_fullscreen(), |layout| {
            layout.child(self.title_bar(window, t))
        });
        layout.child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .child(self.sidebar(t, cx))
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .child(screen)
                        .when(self.console, |root| root.child(self.console_panel(t, cx)))
                        .when(!self.notice.is_empty(), |root| {
                            root.child(
                                row()
                                    .flex_shrink_0()
                                    .gap_2()
                                    .px_5()
                                    .py_2()
                                    .bg(rgb(t.surface))
                                    .border_t_1()
                                    .border_color(rgb(t.elevated))
                                    .text_color(rgb(if self.error { t.error } else { t.secondary }))
                                    .text_size(px(12.))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .line_clamp(2)
                                            .child(self.notice.clone()),
                                    )
                                    .child(action(
                                        "dismiss-notice",
                                        "Fechar",
                                        t,
                                        false,
                                        cx,
                                        |app, _, cx| {
                                            app.notice.clear();
                                            app.notice_file = None;
                                            cx.notify();
                                        },
                                    ))
                                    .when_some(self.notice_file.clone(), |row, file| {
                                        row.child(action(
                                            "open-notice",
                                            "Abrir",
                                            t,
                                            false,
                                            cx,
                                            move |app, _, cx| app.open(&file, cx),
                                        ))
                                    }),
                            )
                        }),
                ),
        )
    }
}

impl MoonVault {
    #[cfg(windows)]
    fn title_bar(&self, window: &Window, t: Theme) -> Div {
        use gpui::WindowControlArea::{Close, Drag, Max, Min};

        let control = |name, area, hover| {
            row()
                .w(px(46.))
                .h_full()
                .justify_center()
                .hover(move |style| style.bg(rgb(hover)))
                .window_control_area(area)
                .child(icon(name, t.text))
        };
        row()
            .h(px(35.))
            .flex_shrink_0()
            .bg(rgb(t.surface))
            .border_b_1()
            .border_color(rgb(t.elevated))
            .child(
                row()
                    .flex_1()
                    .h_full()
                    .gap_2()
                    .px_3()
                    .window_control_area(Drag)
                    .child(img(self.logo.clone()).size(px(16.)))
                    .child(div().text_size(px(12.)).child("MoonVault")),
            )
            .child(control("minimize", Min, t.elevated))
            .child(control(
                if window.is_maximized() {
                    "restore"
                } else {
                    "maximize"
                },
                Max,
                t.elevated,
            ))
            .child(control("close", Close, t.hover))
    }

    fn sidebar(&self, t: Theme, cx: &Context<Self>) -> Div {
        let pending = self
            .queue
            .iter()
            .filter(|item| {
                matches!(
                    item.status,
                    JobStatus::Pending | JobStatus::Downloading { .. }
                )
            })
            .count();
        let collapsed = self.sidebar_collapsed;
        let button_style = |button: Stateful<Div>| {
            button
                .w_full()
                .h(px(41.))
                .border_color(gpui::transparent_black())
                .when(!collapsed, |button| button.justify_start())
        };
        column()
            .w(px(if collapsed { 66. } else { 174. }))
            .flex_shrink_0()
            .h_full()
            .p_2()
            .gap_5()
            .bg(rgb(t.surface))
            .border_r_1()
            .border_color(rgb(t.elevated))
            .child(
                row()
                    .h(px(48.))
                    .gap_2()
                    .when(collapsed, |row| row.justify_center())
                    .when(!collapsed, |row| row.px_2())
                    .child(img(self.logo.clone()).size(px(30.)))
                    .when(!collapsed, |row| {
                        row.child(img(self.wordmark.clone()).w(px(98.)).h(px(19.)))
                    }),
            )
            .child(column().gap_1().children(PAGES.iter().enumerate().map(
                |(index, &(page, label))| {
                    let active = self.page == page;
                    let glyph = match page {
                        Page::Downloader => "download",
                        Page::Queue => "queue",
                        Page::History => "history",
                        Page::Settings => "settings",
                        Page::About => "info",
                    };
                    let ink = if active { t.accent } else { t.secondary };
                    button_style(action(
                        ("nav", index),
                        "",
                        t,
                        false,
                        cx,
                        move |app, window, cx| app.switch(page, window, cx),
                    ))
                    .text_color(rgb(ink))
                    .when(active, |button| button.bg(rgb(t.elevated)))
                    .child(
                        div()
                            .relative()
                            .size(px(18.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(glyph, ink))
                            .when(page == Page::Queue && pending != 0, |tile| {
                                tile.child(
                                    row()
                                        .absolute()
                                        .top(px(-8.))
                                        .right(px(-9.))
                                        .min_w(px(15.))
                                        .h(px(15.))
                                        .px(px(3.))
                                        .justify_center()
                                        .rounded_full()
                                        .bg(rgb(t.accent))
                                        .text_color(rgb(t.accent_text))
                                        .text_size(px(9.))
                                        .child(if pending > 99 {
                                            "99+".into()
                                        } else {
                                            pending.to_string()
                                        }),
                                )
                            }),
                    )
                    .when(!collapsed, |button| button.child(div().ml_1().child(label)))
                },
            )))
            .child(div().flex_1())
            .child(
                column()
                    .gap_1()
                    .child(
                        button_style(action("toggle-sidebar", "", t, false, cx, |app, _, cx| {
                            app.sidebar_collapsed = !app.sidebar_collapsed;
                            cx.notify();
                        }))
                        .child(icon("sidebar", t.secondary))
                        .when(!collapsed, |button| button.child("Recolher menu")),
                    )
                    .child(
                        button_style(action("console", "", t, false, cx, |app, _, cx| {
                            app.console = !app.console;
                            if app.console {
                                app.console_scroll.scroll_to_bottom();
                            }
                            cx.notify();
                        }))
                        .child(icon("logs", t.secondary))
                        .when(!collapsed, |button| {
                            button.child(if self.console {
                                "Ocultar registros"
                            } else {
                                "Diagnóstico"
                            })
                        }),
                    ),
            )
    }

    fn queue_page(&self, t: Theme, cx: &Context<Self>) -> Div {
        let len = self.queue.len();
        let waiting = self
            .queue
            .iter()
            .filter(|item| matches!(item.status, JobStatus::Pending))
            .count();
        column()
            .flex_1()
            .min_h_0()
            .gap_4()
            .p_6()
            .child(heading("Fila de downloads"))
            .child(
                row()
                    .gap_2()
                    .child(label(format!("{waiting} na espera"), t).flex_1())
                    .when(self.queue_running, |row| {
                        row.child(action(
                            "pause",
                            "Pausar fila",
                            t,
                            false,
                            cx,
                            |app, _, cx| {
                                app.queue_running = false;
                                cx.notify();
                            },
                        ))
                    })
                    .when(!self.queue_running && waiting > 0, |row| {
                        row.child(action(
                            "start-queue",
                            "Iniciar fila",
                            t,
                            true,
                            cx,
                            |app, _, cx| app.start_queue(cx),
                        ))
                    })
                    .when(
                        self.queue.iter().any(|item| {
                            !matches!(
                                item.status,
                                JobStatus::Pending | JobStatus::Downloading { .. }
                            )
                        }),
                        |row| {
                            row.child(action(
                                "clear-finished",
                                "Limpar finalizados",
                                t,
                                false,
                                cx,
                                |app, _, cx| {
                                    app.queue.retain(|item| {
                                        matches!(
                                            item.status,
                                            JobStatus::Pending | JobStatus::Downloading { .. }
                                        )
                                    });
                                    app.save(cx);
                                },
                            ))
                        },
                    ),
            )
            .when(len == 0, |col| {
                col.child(card(t).child(label("A fila está vazia.", t)))
            })
            .when(len > 0, |col| {
                col.child(
                    uniform_list(
                        "queue-items",
                        len,
                        cx.processor(move |app, range: std::ops::Range<usize>, _, cx| {
                            range
                                .map(|index| app.queue_row_at(index, t, cx))
                                .collect::<Vec<_>>()
                        }),
                    )
                    .w_full()
                    .flex_1()
                    .min_h_0(),
                )
            })
    }

    fn queue_row(&self, id: usize, t: Theme, cx: &Context<Self>) -> Div {
        let index = self
            .queue
            .iter()
            .position(|item| item.id == id)
            .expect("existing queue item");
        self.queue_row_at(index, t, cx)
    }

    fn queue_row_at(&self, index: usize, t: Theme, cx: &Context<Self>) -> Div {
        let item = &self.queue[index];
        let id = item.id;
        let (status, color, transfer) = match &item.status {
            JobStatus::Pending => ("Aguardando".into(), t.muted, None),
            JobStatus::Downloading {
                percent,
                details,
                speed,
            } => (details.clone(), t.accent, Some((*percent, speed.as_str()))),
            JobStatus::Done(_) => ("Concluído".into(), t.success, Some((100., ""))),
            JobStatus::Failed(message) => (message.clone(), t.error, None),
            JobStatus::Cancelled => ("Cancelado".into(), t.muted, None),
        };
        column().w_full().h(px(90.)).pb_2().child(
            card(t)
                .flex_1()
                .min_h_0()
                .py_2()
                .gap_1()
                .child(
                    row()
                        .gap_2()
                        .child(thumbnail(item.job.thumbnail.as_deref(), &item.job.url, t))
                        .child(
                            column()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .truncate()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(item.job.title.clone()),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .font_family(MONO)
                                        .text_size(px(11.))
                                        .text_color(rgb(color))
                                        .child(status),
                                ),
                        )
                        .when(matches!(item.status, JobStatus::Pending), |row| {
                            row.child(action(
                                ("remove", id),
                                "Remover",
                                t,
                                false,
                                cx,
                                move |app, _, cx| {
                                    app.queue.retain(|item| item.id != id);
                                    app.save(cx);
                                },
                            ))
                        })
                        .when_some(item.control.clone(), |row, control| {
                            row.child(action(
                                ("cancel", id),
                                "Cancelar",
                                t,
                                false,
                                cx,
                                move |_, _, _| control.cancel(),
                            ))
                        })
                        .when(
                            matches!(item.status, JobStatus::Failed(_) | JobStatus::Cancelled),
                            |row| {
                                row.child(action(
                                    ("retry", id),
                                    "Tentar de novo",
                                    t,
                                    false,
                                    cx,
                                    move |app, _, cx| {
                                        if let Some(item) =
                                            app.queue.iter_mut().find(|item| item.id == id)
                                        {
                                            item.status = JobStatus::Pending;
                                            item.requested = true;
                                        }
                                        app.save(cx);
                                        app.pump_queue(cx);
                                    },
                                ))
                            },
                        )
                        .when_some(
                            match &item.status {
                                JobStatus::Done(path) => Some(path.clone()),
                                _ => None,
                            },
                            |row, path| {
                                row.child(action(
                                    ("open", id),
                                    "Abrir",
                                    t,
                                    false,
                                    cx,
                                    move |app, _, cx| app.open(&path, cx),
                                ))
                            },
                        ),
                )
                .when_some(transfer, |card, (percent, speed)| {
                    card.child(
                        row()
                            .gap_2()
                            .font_family(MONO)
                            .text_size(px(11.))
                            .child(
                                div()
                                    .flex_1()
                                    .h(px(6.))
                                    .rounded_full()
                                    .bg(rgb(t.elevated))
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative(percent / 100.))
                                            .rounded_full()
                                            .bg(rgb(color)),
                                    ),
                            )
                            .child(
                                div()
                                    .min_w(px(40.))
                                    .text_right()
                                    .child(format!("{percent:.0}%")),
                            )
                            .when(!speed.is_empty(), |row| {
                                row.child(
                                    div().text_color(rgb(t.secondary)).child(speed.to_owned()),
                                )
                            }),
                    )
                }),
        )
    }

    fn history_page(&self, t: Theme, cx: &Context<Self>) -> Div {
        let query = self.search.read(cx).text().trim().to_lowercase();
        let matching = Rc::new(
            self.history
                .iter()
                .enumerate()
                .filter_map(|(i, item)| {
                    (query.is_empty()
                        || item.title.to_lowercase().contains(&query)
                        || item.url.to_lowercase().contains(&query))
                    .then_some(i)
                })
                .collect::<Vec<_>>(),
        );
        let len = matching.len();
        column()
            .flex_1()
            .min_h_0()
            .gap_4()
            .p_6()
            .child(heading("Histórico"))
            .child(
                row()
                    .gap_2()
                    .child(field(&self.search, t, false).flex_1().min_w_0())
                    .when(!self.history.is_empty(), |row| {
                        row.child(action(
                            "clear-history",
                            "Limpar histórico",
                            t,
                            false,
                            cx,
                            |_, window, cx| {
                                let answer = window.prompt(
                                    gpui::PromptLevel::Warning,
                                    "Limpar histórico?",
                                    Some("Os arquivos baixados continuarão na pasta de destino."),
                                    &["Limpar", "Cancelar"],
                                    cx,
                                );
                                cx.spawn(async move |weak, cx| {
                                    if matches!(answer.await, Ok(0)) {
                                        let _ = weak.update(cx, |app: &mut MoonVault, cx| {
                                            app.history.clear();
                                            app.save(cx);
                                        });
                                    }
                                })
                                .detach();
                            },
                        ))
                    }),
            )
            .when(len == 0, |col| {
                col.child(card(t).child(label("Nenhum download encontrado.", t)))
            })
            .when(len > 0, |col| {
                col.child(
                    uniform_list(
                        "history-items",
                        len,
                        cx.processor(move |app, range: std::ops::Range<usize>, _, cx| {
                            range
                                .map(|slot| {
                                    let i = matching[slot];
                                    let entry = &app.history[i];
                                    let date = history_date(entry.timestamp, &entry.date);
                                    let meta = [
                                        entry.format.to_uppercase(),
                                        if entry.failed {
                                            "Falhou".into()
                                        } else {
                                            String::new()
                                        },
                                        date,
                                        entry.url.clone(),
                                    ]
                                    .into_iter()
                                    .filter(|s| !s.is_empty())
                                    .collect::<Vec<_>>()
                                    .join("  ·  ");
                                    column().w_full().h(px(72.)).pb_2().child(
                                        card(t).flex_1().py_2().justify_center().child(
                                            row()
                                                .gap_2()
                                                .child(thumbnail(
                                                    entry.thumbnail.as_deref().or_else(|| {
                                                        entry.job.as_ref().and_then(|job| {
                                                            job.thumbnail.as_deref()
                                                        })
                                                    }),
                                                    &entry.url,
                                                    t,
                                                ))
                                                .child(
                                                    column()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .child(
                                                            div()
                                                                .truncate()
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .child(entry.title.clone()),
                                                        )
                                                        .child(label(meta, t).truncate()),
                                                )
                                                .when(!entry.file.as_os_str().is_empty(), |row| {
                                                    let path = entry.file.clone();
                                                    row.child(action(
                                                        ("history-open", i),
                                                        "Abrir",
                                                        t,
                                                        false,
                                                        cx,
                                                        move |app, _, cx| app.open(&path, cx),
                                                    ))
                                                })
                                                .child(action(
                                                    ("repeat", i),
                                                    "Baixar novamente",
                                                    t,
                                                    false,
                                                    cx,
                                                    move |app, _, cx| {
                                                        let job =
                                                            app.history[i].repeat(&app.settings);
                                                        app.enqueue(vec![job], true, cx);
                                                    },
                                                )),
                                        ),
                                    )
                                })
                                .collect::<Vec<_>>()
                        }),
                    )
                    .w_full()
                    .flex_1()
                    .min_h_0(),
                )
            })
    }

    fn settings_page(&self, t: Theme, cx: &Context<Self>) -> impl IntoElement {
        let system = theme("system", gpui::WindowAppearance::Dark);
        let settings = &self.settings;
        scroll_page("settings")
            .child(heading("Configurações"))
            .child(card(t).child(section("Notificações")).child(pill(
                "download-notifications",
                if settings.notifications {
                    "Avisos e som ativados"
                } else {
                    "Avisos e som desativados"
                },
                settings.notifications,
                t,
                cx,
                |app, _, cx| {
                    app.settings.notifications = !app.settings.notifications;
                    app.save(cx);
                },
            )))
            .child(
                card(t)
                    .child(section("Downloads"))
                    .child(path_row(
                        "Pasta para vídeos",
                        &settings.video_download_path,
                        Folder::Video,
                        "video-folder",
                        t,
                        cx,
                    ))
                    .child(path_row(
                        "Pasta para áudios",
                        &settings.audio_download_path,
                        Folder::Audio,
                        "audio-folder",
                        t,
                        cx,
                    ))
                    .child(label("Downloads simultâneos", t))
                    .child(wrap().children((1..=5).map(|count| {
                        pill(
                            ("concurrency", count),
                            count.to_string(),
                            settings.max_concurrent == count,
                            t,
                            cx,
                            move |app, _, cx| {
                                app.settings.max_concurrent = count;
                                app.save(cx);
                                app.pump_queue(cx);
                            },
                        )
                    }))),
            )
            .child(
                card(t)
                    .child(section("Formatos padrão"))
                    .child(label("Vídeo", t))
                    .child(
                        wrap().children(VIDEO_FORMATS.iter().enumerate().map(|(i, &value)| {
                            pill(
                                ("default-video", i),
                                value.to_ascii_uppercase(),
                                settings.preferred_video_format == value,
                                t,
                                cx,
                                move |app, _, cx| {
                                    app.settings.preferred_video_format = value.into();
                                    app.draft.video_format = value.into();
                                    app.save(cx);
                                },
                            )
                        })),
                    )
                    .child(label("Áudio", t))
                    .child(
                        wrap().children(AUDIO_FORMATS.iter().enumerate().map(|(i, &value)| {
                            pill(
                                ("default-audio", i),
                                value.to_ascii_uppercase(),
                                settings.preferred_audio_format == value,
                                t,
                                cx,
                                move |app, _, cx| {
                                    app.settings.preferred_audio_format = value.into();
                                    app.draft.audio_format = value.into();
                                    app.save(cx);
                                },
                            )
                        })),
                    )
                    .child(row().gap_2().child(label("Histórico", t)).child(pill(
                        "history-default",
                        if settings.save_history {
                            "Salvar por padrão"
                        } else {
                            "Não salvar por padrão"
                        },
                        settings.save_history,
                        t,
                        cx,
                        |app, _, cx| {
                            app.settings.save_history = !app.settings.save_history;
                            app.draft.save_history = app.settings.save_history;
                            app.save(cx);
                        },
                    ))),
            )
            .child(
                card(t).child(section("Aparência")).child(
                    wrap().children(
                        THEMES
                            .iter()
                            .chain(std::iter::once(&Theme {
                                id: "system",
                                name: "Sistema",
                                ..system
                            }))
                            .enumerate()
                            .map(|(i, &palette)| {
                                pill(
                                    ("theme", i),
                                    palette.name,
                                    settings.theme == palette.id,
                                    t,
                                    cx,
                                    move |app, _, cx| {
                                        app.settings.theme = palette.id.into();
                                        app.save(cx);
                                    },
                                )
                                .child(div().size(px(10.)).rounded_full().bg(rgb(palette.accent)))
                            }),
                    ),
                ),
            )
            .child(
                card(t)
                    .child(section("Autenticação"))
                    .child(path_row(
                        "Arquivo cookies.txt",
                        &settings.cookies_file,
                        Folder::Cookies,
                        "cookie-file",
                        t,
                        cx,
                    ))
                    .when(!settings.cookies_file.as_os_str().is_empty(), |card| {
                        card.child(action(
                            "clear-cookies",
                            "Remover arquivo de cookies",
                            t,
                            false,
                            cx,
                            |app, _, cx| {
                                app.settings.cookies_file.clear();
                                app.save(cx);
                            },
                        ))
                    })
                    .child(label("Cookies do navegador", t))
                    .child(
                        wrap().children(
                            [
                                "", "chrome", "firefox", "chromium", "brave", "edge", "safari",
                                "opera",
                            ]
                            .into_iter()
                            .enumerate()
                            .map(|(i, name)| {
                                pill(
                                    ("browser", i),
                                    if name.is_empty() { "Desativado" } else { name },
                                    settings.cookies_from_browser == name,
                                    t,
                                    cx,
                                    move |app, _, cx| {
                                        app.settings.cookies_from_browser = name.into();
                                        app.save(cx);
                                    },
                                )
                            }),
                        ),
                    ),
            )
            .child(
                card(t)
                    .child(section("Ferramentas"))
                    .when(!self.tool_label.is_empty(), |card| {
                        card.child(label(self.tool_label.clone(), t))
                    })
                    .when(self.pending_tool.is_none(), |card| {
                        card.child(
                            wrap()
                                .child(action(
                                    "check-tools",
                                    "Verificar yt-dlp e FFmpeg",
                                    t,
                                    false,
                                    cx,
                                    |app, _, cx| app.check_tools(false, cx),
                                ))
                                .child(action(
                                    "update-tool",
                                    "Atualizar yt-dlp",
                                    t,
                                    false,
                                    cx,
                                    |app, _, cx| app.check_tools(true, cx),
                                )),
                        )
                    })
                    .child(action(
                        "releases",
                        "Versões do MoonVault",
                        t,
                        false,
                        cx,
                        |app, _, cx| app.open(&PathBuf::from(RELEASES), cx),
                    )),
            )
    }

    fn about_page(&self, t: Theme, cx: &Context<Self>) -> impl IntoElement {
        scroll_page("about").child(heading("Sobre")).child(
            card(t)
                .child(
                    row()
                        .gap_4()
                        .child(img(self.logo.clone()).size(px(56.)))
                        .child(
                            column()
                                .gap_1()
                                .child(section("MoonVault"))
                                .child(label(format!("Versão {}", env!("CARGO_PKG_VERSION")), t)),
                        ),
                )
                .child(label("Downloader de vídeo e áudio com yt-dlp e FFmpeg.", t))
                .child(
                    wrap()
                        .child(action(
                            "repository",
                            "GitHub",
                            t,
                            false,
                            cx,
                            |app, _, cx| {
                                app.open(
                                    &PathBuf::from("https://github.com/CTRL-Tito/MoonVault"),
                                    cx,
                                )
                            },
                        ))
                        .child(action("help", "Wiki", t, false, cx, |app, _, cx| {
                            app.open(
                                &PathBuf::from("https://github.com/CTRL-Tito/MoonVault/wiki"),
                                cx,
                            )
                        }))
                        .child(action("author", "CTRL-Tito", t, false, cx, |app, _, cx| {
                            app.open(&PathBuf::from("https://github.com/CTRL-Tito"), cx)
                        })),
                ),
        )
    }

    fn console_panel(&self, t: Theme, cx: &Context<Self>) -> Div {
        column()
            .flex_shrink_0()
            .h(px(181.))
            .bg(rgb(t.surface))
            .border_t_1()
            .border_color(rgb(t.elevated))
            .child(
                row()
                    .flex_shrink_0()
                    .px_4()
                    .py_2()
                    .child(section("Diagnóstico · UTC").flex_1())
                    .child(action(
                        "clear-console",
                        "Limpar",
                        t,
                        false,
                        cx,
                        |app, _, cx| {
                            app.logs.clear();
                            cx.notify();
                        },
                    )),
            )
            .child(
                column()
                    .id("console-lines")
                    .track_scroll(&self.console_scroll)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_4()
                    .pb_2()
                    .font_family(MONO)
                    .text_size(px(11.))
                    .line_height(px(17.))
                    .text_color(rgb(t.secondary))
                    .children(self.logs.iter().map(|line| {
                        div()
                            .h(px(18.))
                            .flex_shrink_0()
                            .truncate()
                            .child(line.clone())
                    })),
            )
    }
}

fn column() -> Div {
    div().flex().flex_col()
}
fn row() -> Div {
    div().flex().items_center()
}
fn wrap() -> Div {
    row().flex_wrap().gap_2()
}

fn card(t: Theme) -> Div {
    column()
        .gap_3()
        .p_4()
        .rounded(px(13.))
        .bg(rgb(t.surface))
        .border_1()
        .border_color(rgb(t.elevated))
}

fn scroll_page(id: &'static str) -> Stateful<Div> {
    column()
        .id(id)
        .flex_1()
        .min_h_0()
        .min_w_0()
        .overflow_y_scroll()
        .gap_4()
        .p_6()
}

fn heading(title: &'static str) -> Div {
    div()
        .font_weight(FontWeight::BOLD)
        .text_size(px(28.))
        .child(title)
}

fn section(title: &'static str) -> Div {
    div()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(15.))
        .child(title)
}

fn label(text: impl Into<SharedString>, t: Theme) -> Div {
    div()
        .text_size(px(12.))
        .text_color(rgb(t.secondary))
        .child(text.into())
}

fn field(input: &Entity<TextInput>, t: Theme, mono: bool) -> Div {
    div()
        .min_w_0()
        .overflow_hidden()
        .rounded(px(8.))
        .bg(rgb(t.bg))
        .border_1()
        .border_color(rgb(t.elevated))
        .when(mono, |field| field.font_family(MONO).text_size(px(12.)))
        .child(input.clone())
}

fn action(
    id: impl Into<gpui::ElementId>,
    text: impl Into<SharedString>,
    t: Theme,
    primary: bool,
    cx: &Context<MoonVault>,
    event: impl Fn(&mut MoonVault, &mut Window, &mut Context<MoonVault>) + 'static,
) -> Stateful<Div> {
    let (fill, ink, hover) = if primary {
        (t.accent, t.accent_text, t.accent)
    } else {
        (t.surface, t.text, t.hover)
    };
    let event = Rc::new(event);
    let click = event.clone();
    row()
        .id(id)
        .h(px(33.))
        .flex_shrink_0()
        .gap_2()
        .justify_center()
        .px_3()
        .rounded(px(8.))
        .border_1()
        .border_color(rgb(if primary { fill } else { t.elevated }))
        .bg(rgb(fill))
        .text_color(rgb(ink))
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .tab_index(0)
        .hover(move |style| style.bg(rgb(hover)))
        .focus(move |style| style.border_color(rgb(t.accent)))
        .on_click(cx.listener(move |app, _: &ClickEvent, window, cx| click(app, window, cx)))
        .on_key_down(
            cx.listener(move |app, key: &gpui::KeyDownEvent, window, cx| {
                if matches!(key.keystroke.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                    event(app, window, cx);
                }
            }),
        )
        .child(text.into())
}

fn pill(
    id: impl Into<gpui::ElementId>,
    text: impl Into<SharedString>,
    active: bool,
    t: Theme,
    cx: &Context<MoonVault>,
    event: impl Fn(&mut MoonVault, &mut Window, &mut Context<MoonVault>) + 'static,
) -> Stateful<Div> {
    action(id, text, t, false, cx, event)
        .h(px(30.))
        .when(active, |button| {
            button
                .bg(rgb(t.elevated))
                .text_color(rgb(t.accent))
                .border_color(rgb(t.accent))
        })
}

fn toggle(
    id: &'static str,
    text: &'static str,
    active: bool,
    t: Theme,
    cx: &Context<MoonVault>,
    get: fn(&mut MoonVault) -> &mut bool,
) -> Stateful<Div> {
    pill(
        id,
        format!("{}  {text}", if active { "✓" } else { "○" }),
        active,
        t,
        cx,
        move |app, _, cx| {
            let value = get(app);
            *value = !*value;
            cx.notify();
        },
    )
}

fn path_row(
    title: &'static str,
    path: &std::path::Path,
    folder: Folder,
    id: &'static str,
    t: Theme,
    cx: &Context<MoonVault>,
) -> Div {
    row()
        .gap_2()
        .child(
            column()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(label(title, t))
                .child(div().truncate().font_family(MONO).text_size(px(11.)).child(
                    if path.as_os_str().is_empty() {
                        "Nenhum".into()
                    } else {
                        path.display().to_string()
                    },
                )),
        )
        .child(action(id, "Procurar", t, false, cx, move |app, _, cx| {
            app.choose_path(folder, cx)
        }))
}

fn duration(seconds: f64) -> String {
    let seconds = seconds as u64;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

fn history_date(timestamp: u64, fallback: &str) -> String {
    if timestamp == 0 {
        return fallback.get(..10).unwrap_or(fallback).to_owned();
    }
    let utc = time::OffsetDateTime::from_unix_timestamp(timestamp as i64);
    utc.map(|date| {
        format!(
            "{:02}/{:02}/{}",
            date.day(),
            u8::from(date.month()),
            date.year()
        )
    })
    .unwrap_or_default()
}
