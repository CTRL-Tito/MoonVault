use std::{
    future::pending,
    io::Cursor,
    sync::{Arc, OnceLock},
};

use gpui::{
    App, Asset, Div, IntoElement, ObjectFit, ParentElement, RenderImage, Styled, StyledImage, div,
    img, px, rgb,
};
use image::{Frame, ImageReader, Limits};
use tokio::{
    runtime::{Builder, Handle},
    sync::Semaphore,
};

use crate::{theme::Theme, worker::web_url};

use super::icon;

const MAX_BYTES: usize = 4 * 1024 * 1024;

struct Thumbnail;

impl Asset for Thumbnail {
    type Source = String;
    type Output = Option<Arc<RenderImage>>;

    fn load(url: String, _: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
        async move {
            let data = network().as_ref()?.spawn(fetch(url)).await.ok()??;
            let mut reader = ImageReader::new(Cursor::new(data))
                .with_guessed_format()
                .ok()?;
            let mut limits = Limits::default();
            limits.max_image_width = Some(4096);
            limits.max_image_height = Some(4096);
            limits.max_alloc = Some(32 * 1024 * 1024);
            reader.limits(limits);
            let mut pixels = reader.decode().ok()?.thumbnail(144, 81).into_rgba8();
            for pixel in pixels.pixels_mut() {
                pixel.0.swap(0, 2);
            }
            Some(Arc::new(RenderImage::new([Frame::new(pixels)])))
        }
    }
}

fn network() -> &'static Option<Handle> {
    static NETWORK: OnceLock<Option<Handle>> = OnceLock::new();
    NETWORK.get_or_init(|| {
        let runtime = Builder::new_current_thread().enable_all().build().ok()?;
        let handle = runtime.handle().clone();
        std::thread::Builder::new()
            .name("miniaturas".into())
            .spawn(move || runtime.block_on(pending::<()>()))
            .ok()?;
        Some(handle)
    })
}

async fn fetch(url: String) -> Option<Vec<u8>> {
    static CLIENT: OnceLock<Option<reqwest::Client>> = OnceLock::new();
    static REQUESTS: Semaphore = Semaphore::const_new(4);
    let _permit = REQUESTS.acquire().await.ok()?;
    let client = CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(8))
                .user_agent("MoonVault")
                .build()
                .ok()
        })
        .as_ref()?;
    let mut response = client.get(url).send().await.ok()?.error_for_status().ok()?;
    if response
        .content_length()
        .is_some_and(|size| size > MAX_BYTES as u64)
    {
        return None;
    }
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if data.len() + chunk.len() > MAX_BYTES {
            return None;
        }
        data.extend_from_slice(&chunk);
    }
    Some(data)
}

pub(super) fn thumbnail(source: Option<&str>, media_url: &str, t: Theme) -> Div {
    let source = source
        .and_then(web_url)
        .filter(|url| url.username().is_empty() && url.password().is_none())
        .map(|url| url.to_string())
        .or_else(|| crate::worker::youtube_thumbnail(media_url));
    let placeholder = move || {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(icon("video", t.secondary))
            .into_any_element()
    };
    let tile = div()
        .w(px(72.))
        .h(px(40.))
        .flex_shrink_0()
        .rounded(px(6.))
        .overflow_hidden()
        .bg(rgb(t.elevated));
    match source {
        Some(source) => tile.child(
            img(move |window: &mut gpui::Window, cx: &mut App| {
                window.use_asset::<Thumbnail>(&source, cx).flatten().map(Ok)
            })
            .size_full()
            .object_fit(ObjectFit::Cover)
            .with_loading(placeholder)
            .with_fallback(placeholder),
        ),
        None => tile.child(placeholder()),
    }
}
