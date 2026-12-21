use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    // バージョン情報は Cargo.toml の package.version を唯一の情報源とし、
    // ビルド時に VERSIONINFO を生成する（resource.rc の静的値は使わない）。
    let version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_string());
    let parts: Vec<u64> = version
        .split('.')
        .map(|p| p.parse().unwrap_or(0))
        .collect();
    let (major, minor, patch) = (
        parts.first().copied().unwrap_or(0),
        parts.get(1).copied().unwrap_or(0),
        parts.get(2).copied().unwrap_or(0),
    );
    let file_version = format!("{major}, {minor}, {patch}, 0");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let icon_path = manifest_dir.join("my_icon.ico");
    let rc = format!(
        r#"#pragma code_page(65001)
1 VERSIONINFO
FILESUBTYPE 0x0
FILEVERSION {file_version}
FILETYPE 0x1
FILEFLAGSMASK 0x3f
PRODUCTVERSION {file_version}
FILEFLAGS 0x0
FILEOS 0x40004
{{
BLOCK "StringFileInfo"
{{
BLOCK "000004b0"
{{
VALUE "FileVersion", "{version}"
VALUE "ProductVersion", "{version}"
VALUE "FileDescription", "COLD COLOSSEUM"
VALUE "ProductName", "COLD COLOSSEUM"
}}
}}
BLOCK "VarFileInfo" {{
VALUE "Translation", 0x0, 0x04b0
}}
}}
1 ICON "{}"
// RT_MANIFEST (type 24, ID 1): asInvoker 実行レベル・DPI awareness・
// 対応OS宣言を exe に埋め込む。SmartScreen/互換性の見た目を整える。
1 24 "{}"
"#,
        icon_path.display(),
        manifest_dir.join("kaken.exe.manifest").display()
    );

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let rc_path = out_dir.join("kaken_version.rc");
    fs::write(&rc_path, rc).expect("failed to write generated version resource");

    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=kaken.exe.manifest");
    let _ = embed_resource::compile(&rc_path, embed_resource::NONE);
}
