use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/iridane.ico");
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    let numbers = format!("{},0", version.replace('.', ","));
    std::fs::copy(root.join("assets/iridane.ico"), out.join("iridane.ico")).unwrap();
    let script = format!(
        r#"1 ICON "iridane.ico"
1 VERSIONINFO
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "Iridane"
      VALUE "FileDescription", "Iridane"
      VALUE "FileVersion", "{version}"
      VALUE "ProductName", "Iridane"
      VALUE "ProductVersion", "{version}"
      VALUE "OriginalFilename", "Iridane.exe"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    std::fs::write(out.join("iridane.rc"), script).unwrap();
    let built = Command::new("windres").current_dir(&out).args(["iridane.rc", "iridane.o"]).status();
    assert!(built.is_ok_and(|s| s.success()), "windres from MinGW-w64 is needed on PATH");
    println!("cargo:rustc-link-arg-bins={}", out.join("iridane.o").display());
}
