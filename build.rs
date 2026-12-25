fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/app_icon.ico");
    #[cfg(target_os = "windows")]
    {
        let _ = embed_resource::compile("assets/app.rc", embed_resource::NONE);
    }
}

