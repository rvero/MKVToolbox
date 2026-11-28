fn main() {
    println!("cargo:rerun-if-changed=assets/icons/app-icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    let sdk = std::env::var_os("WindowsSdkDir").map(std::path::PathBuf::from).unwrap_or_else(|| {
        std::path::PathBuf::from(std::env::var_os("ProgramFiles(x86)").expect("Windows SDK não encontrado")).join("Windows Kits/10")
    });
    let mut versions: Vec<_> = std::fs::read_dir(sdk.join("bin")).expect("Windows SDK não encontrado").filter_map(Result::ok).map(|e| e.path().join("x64/rc.exe")).filter(|p| p.is_file()).collect();
    versions.sort();
    let rc = versions.last().expect("Compilador de recursos do Windows SDK não encontrado");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let script = out.join("app-icon.rc");
    let icon = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("assets/icons/app-icon.ico");
    std::fs::write(&script, format!("1 ICON \"{}\"\n", icon.display().to_string().replace('\\', "\\\\"))).unwrap();
    let resource = out.join("app-icon.res");
    let status = std::process::Command::new(rc).arg("/nologo").arg(format!("/fo{}", resource.display())).arg(&script).status().expect("Falha ao executar rc.exe");
    assert!(status.success(), "Falha ao compilar o ícone do Windows");
    println!("cargo:rustc-link-arg={}", resource.display());
}
