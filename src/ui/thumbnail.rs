use std::{collections::VecDeque, io::Cursor, sync::Arc};

use gpui::{
    App, Asset, Div, Global, IntoElement, ObjectFit, ParentElement, RenderImage, SharedString,
    Styled, StyledImage, Window, div, img, px, rgb,
};
use image::{Frame, ImageReader, Limits};
use tokio::sync::Semaphore;

use crate::{network, theme::Theme, worker::web_url};

use super::icon;

const MAX_BYTES: usize = 4 * 1024 * 1024;
const CACHE_CAPACITY: usize = 128;

struct Thumbnail;

impl Asset for Thumbnail {
    type Source = SharedString;
    type Output = Option<Arc<RenderImage>>;

    fn load(url: SharedString, _: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
        async move {
            static REQUESTS: Semaphore = Semaphore::const_new(4);
            // Keep the same limit through decoding, including the full-size pixel buffers.
            let _permit = REQUESTS.acquire().await.ok()?;
            let data = network::runtime()?.spawn(fetch(url)).await.ok()??;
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

async fn fetch(url: SharedString) -> Option<Vec<u8>> {
    let client = network::client()?;
    let mut response = client
        .get(url.as_ref())
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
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

#[derive(Default)]
struct RecentThumbnails(VecDeque<SharedString>);

impl Global for RecentThumbnails {}

impl RecentThumbnails {
    fn remember(&mut self, source: &SharedString) -> Option<SharedString> {
        if let Some(index) = self.0.iter().position(|entry| entry == source) {
            self.0.remove(index);
        }
        let evicted = if self.0.len() == CACHE_CAPACITY {
            self.0.pop_front()
        } else {
            None
        };
        self.0.push_back(source.clone());
        evicted
    }
}

fn load_thumbnail(
    source: &SharedString,
    window: &mut Window,
    cx: &mut App,
) -> Option<Arc<RenderImage>> {
    if let Some(expired) = cx.default_global::<RecentThumbnails>().remember(source) {
        let image = window.get_asset::<Thumbnail>(&expired, cx).flatten();
        cx.remove_asset::<Thumbnail>(&expired);
        if let Some(image) = image {
            cx.drop_image(image, Some(window));
        }
    }
    window.use_asset::<Thumbnail>(source, cx).flatten()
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
    match source.map(SharedString::from) {
        Some(source) => tile.child(
            img(move |window: &mut Window, cx: &mut App| {
                load_thumbnail(&source, window, cx).map(Ok)
            })
            .size_full()
            .object_fit(ObjectFit::Cover)
            .with_loading(placeholder)
            .with_fallback(placeholder),
        ),
        None => tile.child(placeholder()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnail_cache_keeps_recent_items_within_its_capacity() {
        let mut cache = RecentThumbnails::default();
        for index in 0..CACHE_CAPACITY {
            assert!(cache.remember(&index.to_string().into()).is_none());
        }
        assert!(cache.remember(&"0".into()).is_none());
        assert_eq!(cache.remember(&"new".into()).unwrap().as_ref(), "1");
        assert_eq!(cache.0.len(), CACHE_CAPACITY);
    }
}
