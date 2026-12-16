#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod icons;
mod input;
#[cfg(windows)]
mod notifications;
mod store;
mod theme;
mod ui;
mod worker;

use std::borrow::Cow;

use gpui::{App, AppContext, Application, Bounds, WindowBounds, WindowOptions, px, size};

fn main() {
    Application::new()
        .with_assets(icons::Icons)
        .run(|cx: &mut App| {
            let fonts = [
                include_bytes!("../assets/fonts/InstrumentSans.ttf").as_slice(),
                include_bytes!("../assets/fonts/FiraCode.ttf").as_slice(),
            ];
            if let Err(error) = cx
                .text_system()
                .add_fonts(fonts.into_iter().map(Cow::Borrowed).collect())
            {
                eprintln!("Falha ao carregar as fontes do MoonVault: {error}");
            }
            input::bind_keys(cx);
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            let bounds = Bounds::centered(None, size(px(1030.), px(710.)), cx);
            let result = cx.open_window(
                WindowOptions {
                    #[cfg(windows)]
                    titlebar: Some(gpui::TitlebarOptions {
                        title: Some("MoonVault".into()),
                        appears_transparent: true,
                        ..Default::default()
                    }),
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(740.), px(530.))),
                    ..Default::default()
                },
                |window, cx| {
                    window.set_window_title("MoonVault");
                    let app = cx.new(|cx| app::MoonVault::new(window, cx));
                    let weak = app.downgrade();
                    window.on_window_should_close(cx, move |_, cx| {
                        let _ = weak.update(cx, |app, _| app.cancel_processes());
                        true
                    });
                    app
                },
            );
            if let Err(error) = result {
                eprintln!("Não foi possível abrir o MoonVault: {error}");
                cx.quit();
            } else {
                cx.activate(true);
            }
        });
}
