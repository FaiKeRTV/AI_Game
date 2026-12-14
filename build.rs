//! Скрипт сборки: копирует ассеты (музыку, иконки) в папку с бинарником.
//! Музыка кладётся в assets/music/

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    // Пересобирать при изменении файлов в assets/
    println!("cargo:rerun-if-changed=assets/");

    let profile = env::var("PROFILE").unwrap_or_else(|_| "debug".to_string());
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let target_dir = manifest_dir.join("target").join(&profile);

    // Копируем assets (включая assets/music/, иконки, лицензии для инсталлятора)
    // в target/{profile}/assets — там же, где лежит бинарник
    copy_dir_if_exists(manifest_dir.join("assets"), target_dir.join("assets"));
}

fn copy_dir_if_exists(src: PathBuf, dst: PathBuf) {
    if !src.exists() {
        return;
    }

    if let Err(e) = copy_dir_all(&src, &dst) {
        eprintln!("Warning: failed to copy {:?} to {:?}: {}", src, dst, e);
    } else {
        println!("cargo:warning=Copied {:?} to {:?}", src, dst);
    }
}

fn copy_dir_all(src: &PathBuf, dst: &PathBuf) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if src_path.is_dir() {
            copy_dir_all(&src_path, &dst_path)?;
        } else {
            fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}