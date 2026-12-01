fn main() {
    embed_resource::compile("desktop/resources.rc", embed_resource::NONE)
        .manifest_required()
        .expect("Windows icon and manifest");
    println!("cargo:rerun-if-changed=assets/ui/avatar.ico");
    println!("cargo:rerun-if-changed=desktop/app.manifest");
    println!("cargo:rerun-if-changed=THIRD_PARTY_NOTICES.txt");
    println!("cargo:rerun-if-changed=LICENSE");
}
