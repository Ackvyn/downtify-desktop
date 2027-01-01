// Embeds the app icon and version details into the Windows executable.

fn main() {
    println!("cargo:rerun-if-changed=assets/icons/downtify.ico");
    embed_icon();
}

#[cfg(windows)]
fn embed_icon() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }
    let mut res = winres::WindowsResource::new();
    res.set_icon("assets/icons/downtify.ico");
    res.set("ProductName", "Downtify");
    res.set("FileDescription", "Downtify Desktop");
    res.set("LegalCopyright", "GPL-3.0");
    res.set_version_info(winres::VersionInfo::FILEVERSION, version_words());
    res.set_version_info(winres::VersionInfo::PRODUCTVERSION, version_words());
    res.compile().expect("failed to compile Windows resources");
}

#[cfg(not(windows))]
fn embed_icon() {}

#[cfg(windows)]
fn version_words() -> u64 {
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let mut parts = version.split(['.', '-', '+']).map(|p| p.parse::<u16>().unwrap_or(0));
    let major = parts.next().unwrap_or(0) as u64;
    let minor = parts.next().unwrap_or(0) as u64;
    let patch = parts.next().unwrap_or(0) as u64;
    let build = parts.next().unwrap_or(0) as u64;
    (major << 48) | (minor << 32) | (patch << 16) | build
}
