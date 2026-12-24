use std::io::Write;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=IRIDANE_PAYLOAD");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../app/assets/iridane.ico");
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let mut raw = vec![];
    if let Some(folder) = std::env::var_os("IRIDANE_PAYLOAD") {
        println!("cargo:rerun-if-changed={}", PathBuf::from(&folder).display());
        let mut files: Vec<PathBuf> = std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()).collect();
        files.sort();
        for file in files {
            println!("cargo:rerun-if-changed={}", file.display());
            let (name, data) = (file.file_name().unwrap().to_str().unwrap().to_string(), std::fs::read(&file).unwrap());
            raw.extend((name.len() as u32).to_le_bytes());
            raw.extend((data.len() as u32).to_le_bytes());
            raw.extend(name.as_bytes());
            raw.extend(data);
        }
    }
    let packed = miniz_oxide::deflate::compress_to_vec(&raw, 9);
    std::fs::File::create(out.join("payload")).unwrap().write_all(&packed).unwrap();

    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    let numbers = format!("{},0", version.replace('.', ","));
    std::fs::copy(root.join("../app/assets/iridane.ico"), out.join("iridane.ico")).unwrap();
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
      VALUE "FileDescription", "Iridane Setup"
      VALUE "FileVersion", "{version}"
      VALUE "ProductName", "Iridane"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    std::fs::write(out.join("setup.rc"), script).unwrap();
    let built = Command::new("windres").current_dir(&out).args(["setup.rc", "setup.o"]).status();
    assert!(built.is_ok_and(|s| s.success()), "windres from MinGW-w64 is needed on PATH");
    println!("cargo:rustc-link-arg-bins={}", out.join("setup.o").display());
}
