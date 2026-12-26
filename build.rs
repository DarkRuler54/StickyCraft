fn main() {
    println!("cargo:rerun-if-changed=windows.rc");
    println!("cargo:rerun-if-changed=assets/stickycraft.ico");
    embed_resource::compile("windows.rc", embed_resource::NONE)
        .manifest_required()
        .expect("Windows-Ressourcen");
}
