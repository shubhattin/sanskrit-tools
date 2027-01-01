//! Windows: the exe's icon and version details.

fn main() {
  println!("cargo:rerun-if-changed=assets/icon.ico");
  println!("cargo:rerun-if-changed=build.rs");
  if std::env::var("CARGO_CFG_WINDOWS").is_err() {
    return;
  }
  let ver = std::env::var("CARGO_PKG_VERSION").unwrap();
  let n = |k: &str| std::env::var(format!("CARGO_PKG_VERSION_{k}")).unwrap();
  let num = format!("{},{},{},0", n("MAJOR"), n("MINOR"), n("PATCH"));
  // The icon has the id 1: GPUI takes the windows' icon by it.
  let rc = format!(
    r#"
#include <windows.h>
1 ICON "assets/icon.ico"
1 VERSIONINFO
 FILEVERSION {num}
 PRODUCTVERSION {num}
 FILEOS 0x40004L
 FILETYPE 0x1L
{{
 BLOCK "StringFileInfo"
 {{
  BLOCK "040904B0"
  {{
   VALUE "FileDescription", "Sanskrit Tools\0"
   VALUE "FileVersion", "{ver}\0"
   VALUE "OriginalFilename", "sanskrit-tools.exe\0"
   VALUE "ProductName", "Sanskrit Tools\0"
   VALUE "ProductVersion", "{ver}\0"
  }}
 }}
 BLOCK "VarFileInfo"
 {{
  VALUE "Translation", 0x0409, 1200
 }}
}}
"#
  );
  let path = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("sanskrit-tools.rc");
  std::fs::write(&path, rc).expect("write the rc file");
  embed_resource::compile(path, embed_resource::NONE);
}
