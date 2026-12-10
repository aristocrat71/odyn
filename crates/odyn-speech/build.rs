//! The speech library asks at run time which macOS it is on, when it is built for an older
//! macOS than the build machine's. That question is in clang's runtime library: link it.

use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    // Without clang nothing is added. The bundle then fails to link, and says so.
    let asked = Command::new("clang").arg("--print-runtime-dir").output();
    let Ok(folder) = asked.map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
    else {
        return;
    };
    if std::path::Path::new(&folder)
        .join("libclang_rt.osx.a")
        .is_file()
    {
        println!("cargo:rustc-link-search=native={folder}");
        println!("cargo:rustc-link-lib=static=clang_rt.osx");
    }
}
