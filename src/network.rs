use std::{future::pending, sync::OnceLock, time::Duration};

use tokio::runtime::{Builder, Handle};

pub fn runtime() -> Option<&'static Handle> {
    static NETWORK: OnceLock<Option<Handle>> = OnceLock::new();
    NETWORK
        .get_or_init(|| {
            let runtime = Builder::new_current_thread().enable_all().build().ok()?;
            let handle = runtime.handle().clone();
            std::thread::Builder::new()
                .name("moonvault-network".into())
                .spawn(move || runtime.block_on(pending::<()>()))
                .ok()?;
            Some(handle)
        })
        .as_ref()
}

pub fn client() -> Option<&'static reqwest::Client> {
    static CLIENT: OnceLock<Option<reqwest::Client>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .timeout(Duration::from_secs(8))
                .user_agent("MoonVault")
                .build()
                .ok()
        })
        .as_ref()
}
