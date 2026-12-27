//! 给 Windows 程序嵌入图标和版本信息；其他平台什么也不做。

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/brand/app.rc");
    println!("cargo:rerun-if-changed=assets/brand/xhot-notes.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let part = |name: &str| std::env::var(format!("CARGO_PKG_VERSION_{name}")).unwrap();
    let (major, minor, patch) = (part("MAJOR"), part("MINOR"), part("PATCH"));
    embed_resource::compile(
        "assets/brand/app.rc",
        [
            format!("VERSION_NUMBERS={major},{minor},{patch},0"),
            format!("VERSION_TEXT=\"{major}.{minor}.{patch}\""),
        ],
    )
    .manifest_required()
    .unwrap();
}
