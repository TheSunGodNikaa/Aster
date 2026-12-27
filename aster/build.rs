use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=assets/aster.ico");
    if env::var("TARGET").unwrap() != "x86_64-pc-windows-gnu"
        || env::var("PROFILE").unwrap() != "release"
    {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let version = env!("CARGO_PKG_VERSION");
    let nums = version.split('-').next().unwrap().replace(".", ",");
    let resource = format!(
        r#"1 ICON "assets/aster.ico"
1 VERSIONINFO
FILEVERSION {nums},0
PRODUCTVERSION {nums},0
FILEOS 0x40004
FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "CompanyName", "Aditya Ramachandran\0"
   VALUE "FileDescription", "ASTER Billing\0"
   VALUE "FileVersion", "{version}.0\0"
   VALUE "InternalName", "aster\0"
   VALUE "OriginalFilename", "aster.exe\0"
   VALUE "ProductName", "ASTER Billing\0"
   VALUE "ProductVersion", "{version}\0"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
"#
    );
    let rc = out.join("aster.rc");
    let obj = out.join("aster-res.o");
    fs::write(&rc, resource).unwrap();
    let status = Command::new("windres")
        .args(["-O", "coff", "-i"])
        .arg(rc)
        .arg("-o")
        .arg(&obj)
        .status()
        .expect("Install MinGW windres for the Windows release build");
    assert!(
        status.success(),
        "Failed to compile Windows icon and version"
    );
    println!("cargo:rustc-link-arg={}", obj.display());
}
