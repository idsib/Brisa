fn main() {
    println!("cargo:rerun-if-changed=packaging/brisa.rc");
    println!("cargo:rerun-if-changed=icons/Brisa.ico");
    #[cfg(windows)]
    embed_resource::compile("packaging/brisa.rc", embed_resource::NONE)
        .manifest_required()
        .expect("failed to embed the Brisa application icon");
}
