fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/moonvault.rc");
        println!("cargo:rerun-if-changed=assets/icon.ico");
        embed_resource::compile("assets/moonvault.rc", embed_resource::NONE)
            .manifest_optional()
            .expect("could not embed MoonVault icon");
    }
}
