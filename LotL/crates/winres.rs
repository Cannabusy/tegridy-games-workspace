//! Build script shared by the game and the editor (`build = "../winres.rs"`): links
//! assets/icon/lotl.res (made by tools/make_icon.py) into the Windows .exe, which gives it its
//! icon in Explorer, on the taskbar and in the title bar. Does nothing for other systems.
use std::{env, path::PathBuf, process::Command};

fn main() {
    let dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let res = dir.join("../../assets/icon/lotl.res");
    println!("cargo:rerun-if-changed={}", res.display());
    println!("cargo:rerun-if-env-changed=WINDRES");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") || !res.exists() {
        return;
    }
    let res = res.canonicalize().unwrap_or(res);
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        // link.exe takes a compiled .res file as an input as it is.
        println!("cargo:rustc-link-arg-bins={}", res.display());
        return;
    }
    // MinGW's linker needs it as an object file: windres converts it.
    let obj = PathBuf::from(env::var("OUT_DIR").unwrap()).join("lotl_res.o");
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let tools = [env::var("WINDRES").ok(), Some(format!("{arch}-w64-mingw32-windres")), Some("windres".to_string())];
    for tool in tools.into_iter().flatten() {
        let ok = Command::new(&tool).arg("-i").arg(&res).args(["-O", "coff", "-o"]).arg(&obj).status().map(|s| s.success()).unwrap_or(false);
        if ok {
            println!("cargo:rustc-link-arg-bins={}", obj.display());
            return;
        }
    }
    println!("cargo:warning=windres not found: the .exe is built without its icon (set WINDRES to fix)");
}
