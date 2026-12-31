use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=assets/BursaDeck.ico");
    println!("cargo:rerun-if-changed=assets/app.rc");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let file = out.join(if msvc { "icon.res" } else { "icon.o" });
    let version = env!("CARGO_PKG_VERSION");
    let (base, build) = version.split_once("-beta.").unwrap_or((version, "0"));
    let numeric = format!("{},{}", base.replace('.', ","), build);
    let resource = out.join("bursadeck.rc");
    let template = include_str!("assets/app.rc")
        .replace("@VERSION@", version)
        .replace("@NUMERIC@", &numeric)
        .replace("@FLAGS@", if build == "0" { "0" } else { "2" });
    std::fs::write(&resource, template).expect("Write Windows version resource");
    let result = if msvc {
        Command::new("rc.exe")
            .current_dir("assets")
            .args(["/nologo", "/fo"])
            .arg(&file)
            .arg(&resource)
            .status()
    } else {
        let tool = env::var("WINDRES").unwrap_or_else(|_| {
            if cfg!(windows) {
                "windres".into()
            } else {
                "x86_64-w64-mingw32-windres".into()
            }
        });
        let mut cmd = Command::new(tool);
        if let Ok(cc) = env::var("RC_CC") {
            cmd.arg(format!("--preprocessor={cc}"));
        }
        cmd.current_dir("assets")
            .arg("-i").arg(&resource).args(["-O", "coff", "-o"])
            .arg(&file)
            .status()
    };
    assert!(
        result
            .expect("Install Windows SDK rc.exe or MinGW windres")
            .success(),
        "Icon resource build failed"
    );
    println!("cargo:rustc-link-arg={}", file.display());
}
