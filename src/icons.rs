use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

pub struct Icons;

macro_rules! icon_svg {
    ($path:literal) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="none" stroke="white" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" d=""#,
            $path,
            r#""/></svg>"#
        )
        .as_bytes()
    };
}

impl AssetSource for Icons {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        let bytes = match path {
            "download" => icon_svg!("M12 3v12m-4-4 4 4 4-4M4 15v5h16v-5"),
            "queue" => icon_svg!("M4 6h16M4 12h16M4 18h10m4-2 3 2-3 2"),
            "history" => icon_svg!("M3 12a9 9 0 1 1 2.6 6.4M3 5v7h7m2-5v5l3 2"),
            "settings" => icon_svg!("M4 7h6m4 0h6M4 17h10m4 0h2M10 4v6m4 4v6"),
            "info" => icon_svg!("M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Zm0 8v5m0-8h.01"),
            "video" => icon_svg!("M4 5h16v14H4Zm6 4 5 3-5 3Z"),
            "audio" => icon_svg!(
                "M9 17V6l10-2v11M9 17a3 2 0 1 1-6 0 3 2 0 0 1 6 0Zm10-2a3 2 0 1 1-6 0 3 2 0 0 1 6 0Z"
            ),
            "link" => icon_svg!(
                "M10 14l4-4m-7 7-2 2a3 3 0 0 1-4-4l5-5a3 3 0 0 1 4 0m4 4a3 3 0 0 0 4 0l5-5a3 3 0 0 0-4-4l-2 2"
            ),
            "chevron" => icon_svg!("m7 10 5 5 5-5"),
            "logs" => icon_svg!("M4 5h16v14H4Zm3 4 3 3-3 3m6 0h4"),
            "sidebar" => icon_svg!("M3 5h18v14H3Zm6 0v14"),
            "minimize" => icon_svg!("M5 12h14"),
            "maximize" => icon_svg!("M6 6h12v12H6Z"),
            "restore" => icon_svg!("M5 9h10v10H5Zm4-1V5h10v10h-3"),
            "close" => icon_svg!("m6 6 12 12M18 6 6 18"),
            _ => return Ok(None),
        };
        Ok(Some(Cow::Borrowed(bytes)))
    }

    fn list(&self, _: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
