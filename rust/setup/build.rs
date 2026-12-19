use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn rc_escape(path: &Path) -> String {
    path.display().to_string().replace('\\', "\\\\")
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    // Charge utile : VencordEX.exe embarqué dans l'installeur.
    let payload_path = env::var("VENCORDEX_PAYLOAD")
        .map(PathBuf::from)
        .unwrap_or_else(|_| manifest_dir.join("../../prod/VencordEX.exe"));
    println!("cargo:rerun-if-env-changed=VENCORDEX_PAYLOAD");
    println!("cargo:rerun-if-changed={}", payload_path.display());
    if payload_path.is_file() {
        fs::copy(&payload_path, out_dir.join("payload.exe")).unwrap();
    } else {
        fs::write(out_dir.join("payload.exe"), b"").unwrap();
        println!(
            "cargo:warning=VencordEX.exe introuvable ({}), charge utile vide",
            payload_path.display()
        );
    }

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=app.ico");
        println!("cargo:rerun-if-changed=app.manifest");
        println!("cargo:rerun-if-env-changed=VENCORDEX_SETUP_AS_INVOKER");

        // Manifeste : requireAdministrator en release ; asInvoker pour les builds de
        // développement/tests (profil debug) ou si VENCORDEX_SETUP_AS_INVOKER=1.
        let manifest = fs::read_to_string(manifest_dir.join("app.manifest")).unwrap();
        let dev_invoker = env::var("VENCORDEX_SETUP_AS_INVOKER").as_deref() == Ok("1")
            || env::var("PROFILE").as_deref() == Ok("debug");
        let manifest = if dev_invoker {
            manifest.replace("requireAdministrator", "asInvoker")
        } else {
            manifest
        };
        let manifest_path = out_dir.join("app.manifest");
        fs::write(&manifest_path, manifest).unwrap();

        let version = env!("CARGO_PKG_VERSION");
        let numbers: Vec<u16> = version
            .split(['.', '-'])
            .take(3)
            .map(|n| n.parse().unwrap_or(0))
            .collect();
        let (major, minor, patch) = (
            numbers.first().copied().unwrap_or(0),
            numbers.get(1).copied().unwrap_or(0),
            numbers.get(2).copied().unwrap_or(0),
        );
        let rc_path = out_dir.join("app.rc");
        let rc = format!(
            "#pragma code_page(65001)\n1 ICON \"{icon}\"\n1 24 \"{manifest}\"\n\
             1 VERSIONINFO\nFILEVERSION {major},{minor},{patch},0\nPRODUCTVERSION {major},{minor},{patch},0\n\
             FILEOS 0x40004\nFILETYPE 0x1\nBEGIN\n  BLOCK \"StringFileInfo\"\n  BEGIN\n    BLOCK \"040C04B0\"\n    BEGIN\n\
             VALUE \"CompanyName\", \"VencordEX\"\n      VALUE \"FileDescription\", \"Installation de VencordEX\"\n\
             VALUE \"FileVersion\", \"{version}\"\n      VALUE \"ProductName\", \"VencordEX Setup\"\n\
             VALUE \"ProductVersion\", \"{version}\"\n      VALUE \"OriginalFilename\", \"VencordEX-Setup.exe\"\n    END\n  END\n\
             BLOCK \"VarFileInfo\"\n  BEGIN\n    VALUE \"Translation\", 0x40C, 1200\n  END\nEND\n",
            icon = rc_escape(&manifest_dir.join("app.ico")),
            manifest = rc_escape(&manifest_path),
        );
        fs::write(&rc_path, rc).unwrap();
        embed_resource::compile(&rc_path, embed_resource::NONE)
            .manifest_required()
            .unwrap();
    }
}
