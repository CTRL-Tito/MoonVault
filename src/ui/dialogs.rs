use gpui::{Context, Div, InteractiveElement, ParentElement, Styled, div, px, rgba};

use crate::{app::MoonVault, store::ActiveDownloadClose, theme::Theme};

use super::{action, card, icon, label, row, section, wrap};

impl MoonVault {
    pub(super) fn dialog(&self, t: Theme, cx: &Context<Self>) -> Option<Div> {
        let lang = self.language;
        let (glyph, title, message, options, buttons, count) = if let Some(remember) =
            self.close_confirmation
        {
            let options = action(
                "remember-close-choice",
                format!(
                    "{}  {}",
                    if remember { "☑" } else { "☐" },
                    lang.text("Não perguntar novamente", "Don't ask again"),
                ),
                t,
                false,
                cx,
                |app, _, cx| {
                    if let Some(remember) = &mut app.close_confirmation {
                        *remember = !*remember;
                        cx.notify();
                    }
                },
            )
            .track_focus(&self.dialog_buttons[2]);
            (
                    "queue",
                    lang.text("Download em andamento", "Download in progress"),
                    lang.text(
                        "Fechar o MoonVault interrompe os downloads ativos. Você pode minimizar a janela e deixar a fila continuar.",
                        "Quitting MoonVault interrupts active downloads. You can minimize the window and let the queue continue.",
                    )
                    .to_owned(),
                    Some(options),
                    wrap()
                        .justify_end()
                        .child(
                            action(
                                "quit-during-download",
                                lang.text("Prosseguir e fechar", "Quit anyway"),
                                t,
                                false,
                                cx,
                                |app, window, cx| app.confirm_close(ActiveDownloadClose::Exit, window, cx),
                            )
                            .track_focus(&self.dialog_buttons[1]),
                        )
                        .child(
                            action(
                                "keep-downloading",
                                lang.text("Manter em segundo plano", "Keep in background"),
                                t,
                                true,
                                cx,
                                |app, window, cx| app.confirm_close(ActiveDownloadClose::Background, window, cx),
                            )
                            .track_focus(&self.dialog_buttons[0]),
                        ),
                    3,
                )
        } else if let Some(missing) = self.missing_tools {
            (
                "download",
                lang.text("Ferramentas necessárias", "Tools required"),
                format!(
                    "{}\n{}",
                    missing.names(),
                    lang.text(
                        "O MoonVault pode baixar essas ferramentas e instalá-las na pasta bin ao lado do aplicativo.",
                        "MoonVault can download these tools and install them in the bin folder next to the app.",
                    ),
                ),
                None,
                wrap()
                    .justify_end()
                    .child(
                        action(
                            "dismiss-tool-setup",
                            lang.text("Fechar", "Close"),
                            t,
                            false,
                            cx,
                            MoonVault::dismiss_dialog,
                        )
                        .track_focus(&self.dialog_buttons[0]),
                    )
                    .child(
                        action(
                            "install-tools",
                            lang.text("Baixar e instalar", "Download and install"),
                            t,
                            true,
                            cx,
                            |_app, _window, _cx| {
                                #[cfg(all(windows, target_arch = "x86_64"))]
                                _app.install_tools(_window, _cx);
                            },
                        )
                        .track_focus(&self.dialog_buttons[1]),
                    ),
                2,
            )
        } else {
            let update = self.available_update.as_ref()?;
            (
                    "download",
                    lang.text("Nova versão disponível", "New version available"),
                    format!(
                        "MoonVault {} · {} {}\n{}",
                        update.version,
                        lang.text("Instalado", "Installed"),
                        crate::releases::installed_version(),
                        lang.text(
                            "Abra a página da versão no GitHub para escolher e baixar o pacote do Windows.",
                            "Open the GitHub release page to choose and download your Windows package.",
                        ),
                    ),
                    None,
                    wrap()
                        .justify_end()
                        .child(
                            action(
                                "dismiss-update",
                                lang.text("Fechar", "Close"),
                                t,
                                false,
                                cx,
                                MoonVault::dismiss_dialog,
                            )
                            .track_focus(&self.dialog_buttons[0]),
                        )
                        .child(
                            action(
                                "download-update",
                                lang.text("Baixar", "Download"),
                                t,
                                true,
                                cx,
                                MoonVault::open_update,
                            )
                            .track_focus(&self.dialog_buttons[1]),
                        ),
                    2,
                )
        };

        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .justify_center()
                .items_center()
                .px_6()
                .bg(rgba(0x00000085))
                .capture_key_down(
                    cx.listener(move |app, key: &gpui::KeyDownEvent, window, cx| {
                        match key.keystroke.key.as_str() {
                            "escape" => {
                                cx.stop_propagation();
                                app.dismiss_dialog(window, cx);
                            }
                            "tab" => {
                                cx.stop_propagation();
                                let current = app.dialog_buttons[..count]
                                    .iter()
                                    .position(|button| button.is_focused(window))
                                    .unwrap_or(0);
                                let step = if key.keystroke.modifiers.shift {
                                    count - 1
                                } else {
                                    1
                                };
                                window.focus(&app.dialog_buttons[(current + step) % count]);
                            }
                            _ => {}
                        }
                    }),
                )
                .child(
                    card(t)
                        .w_full()
                        .max_w(px(460.))
                        .p_5()
                        .gap_4()
                        .shadow_lg()
                        .child(
                            row()
                                .gap_2()
                                .child(icon(glyph, t.accent))
                                .child(section(title)),
                        )
                        .child(label(message, t))
                        .children(options.map(|option| div().child(option)))
                        .child(buttons),
                ),
        )
    }
}
