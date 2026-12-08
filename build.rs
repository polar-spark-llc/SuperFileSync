use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/SuperFileSync.ico");
    if env::var("TARGET").unwrap() != "x86_64-pc-windows-msvc" {
        return;
    }
    let root = env::var_os("WindowsSdkDir")
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("ProgramFiles(x86)").map(|p| PathBuf::from(p).join("Windows Kits/10"))
        })
        .expect("Windows SDK is required");
    let mut tools: Vec<_> = fs::read_dir(root.join("bin"))
        .expect("Windows SDK bin directory")
        .flatten()
        .map(|p| p.path().join("x64/rc.exe"))
        .filter(|p| p.is_file())
        .collect();
    tools.sort();
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("app.res");
    let rc = tools.pop().unwrap_or_else(|| "rc.exe".into());
    let status = Command::new(rc)
        .args(["/nologo", "/fo"])
        .arg(&out)
        .arg("assets/app.rc")
        .status()
        .expect("run the Windows resource compiler");
    assert!(status.success(), "Windows icon compilation failed");
    println!("cargo:rustc-link-arg-bin=SuperFileSync={}", out.display());
}
