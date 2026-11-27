use std::path::PathBuf;
#[cfg(windows)] use std::path::Path;

#[cfg(any(windows, test))]
fn choose(bundled: PathBuf, fallback: PathBuf) -> PathBuf {
    if bundled.is_file() { bundled } else { fallback }
}
pub fn tool(name: &str) -> PathBuf {
    #[cfg(not(windows))]
    {
        let linux_name = match name {
            "libmpv-2.dll" => "libmpv.so.2",
            name => name.strip_suffix(".exe").unwrap_or(name),
        };
        if linux_name.starts_with("libmpv.so") { return PathBuf::from(linux_name); }
        let bundled = std::env::current_exe().ok().and_then(|p| p.parent().map(|dir| dir.join(linux_name)));
        return bundled.filter(|p| p.is_file()).unwrap_or_else(|| PathBuf::from(linux_name));
    }
    #[cfg(windows)]
    {
    let base = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default();
    let fallback = if name == "libmpv-2.dll" {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/ferramentas/libmpv/libmpv-2.dll")
    } else if name == "mpv.exe" {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/ferramentas/mpv/mpv.exe")
    } else {
        PathBuf::from(r"C:\Program Files\MKVToolNix").join(name)
    };
    choose(base.join("ferramentas").join(name), fallback)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bundled_tool_is_preferred_and_fallback_is_used_when_missing() {
        let temp = tempfile::tempdir().unwrap();
        let bundled = temp.path().join("mkvmerge.exe");
        let fallback = temp.path().join("fallback.exe");
        assert_eq!(choose(bundled.clone(), fallback.clone()), fallback);
        std::fs::write(&bundled, b"test").unwrap();
        assert_eq!(choose(bundled.clone(), fallback), bundled);
    }
}
