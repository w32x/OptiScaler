// idioma: Rust 2021, arquivo: scanner.rs, alvo: Rust GPUI Clean / Windows 11 x64
//! Descoberta de jogos: Steam, Epic, GOG, Xbox, pastas customizadas e adições manuais.

use crate::model::{AppConfig, DetectedTech, Game, Platform};
use crate::install;
use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};

fn env_dir(key: &str, fallback: &str) -> PathBuf {
    std::env::var_os(key)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(fallback))
}

fn excluded(name: &str, config: &AppConfig) -> bool {
    let lower = name.to_ascii_lowercase();
    config
        .exclusions
        .iter()
        .any(|item| lower.contains(&item.to_ascii_lowercase()))
}

fn pick_executable(dir: &Path, preferred: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    let mut fallback = None;
    let needle = preferred.to_ascii_lowercase();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() || path.extension().and_then(|e| e.to_str()) != Some("exe") {
            continue;
        }
        let name = path.file_name()?.to_string_lossy().to_ascii_lowercase();
        if name.contains(&needle) && !name.contains("unins") && !name.contains("setup") {
            return Some(path);
        }
        if fallback.is_none() && !name.contains("unins") && !name.contains("setup") {
            fallback = Some(path);
        }
    }
    fallback
}

fn scan_steam(config: &AppConfig, out: &mut Vec<Game>) {
    if !config.scan_steam {
        return;
    }
    let root = env_dir("PROGRAMFILES(X86)", r"C:\Program Files (x86)").join("Steam");
    let apps = root.join("steamapps");
    let mut libraries = vec![apps.clone()];
    if let Ok(vdf) = fs::read_to_string(apps.join("libraryfolders.vdf")) {
        let re = Regex::new(r#""path"\s+"([^"]+)""#).unwrap();
        for caps in re.captures_iter(&vdf) {
            let base = PathBuf::from(caps[1].replace("\\\\", "\\"));
            libraries.push(base.join("steamapps"));
        }
    }
    let name_re = Regex::new(r#""name"\s+"([^"]+)""#).unwrap();
    let dir_re = Regex::new(r#""installdir"\s+"([^"]+)""#).unwrap();
    for library in libraries {
        let Ok(entries) = fs::read_dir(&library) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("acf") {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else { continue };
            let Some(name) = name_re.captures(&text).map(|c| c[1].to_string()) else { continue };
            let Some(dir_name) = dir_re.captures(&text).map(|c| c[1].to_string()) else { continue };
            if excluded(&name, config) {
                continue;
            }
            let game_dir = library.join("common").join(&dir_name);
            let Some(exe) = pick_executable(&game_dir, &name) else { continue };
            out.push(Game::new(name, exe, Platform::Steam));
        }
    }
}

fn scan_epic(config: &AppConfig, out: &mut Vec<Game>) {
    if !config.scan_epic {
        return;
    }
    let manifests = env_dir("PROGRAMDATA", r"C:\ProgramData")
        .join("Epic")
        .join("EpicGamesLauncher")
        .join("Data")
        .join("Manifests");
    let Ok(entries) = fs::read_dir(manifests) else { return };
    for entry in entries.flatten() {
        if entry.path().extension().and_then(|e| e.to_str()) != Some("item") {
            continue;
        }
        let Ok(text) = fs::read_to_string(entry.path()) else { continue };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
        let Some(name) = value["DisplayName"].as_str().map(str::to_string) else { continue };
        let Some(location) = value["InstallLocation"].as_str() else { continue };
        if excluded(&name, config) {
            continue;
        }
        let dir = PathBuf::from(location);
        let launch = value["LaunchExecutable"].as_str().unwrap_or("");
        let exe = if launch.is_empty() {
            pick_executable(&dir, &name)
        } else {
            Some(dir.join(launch))
        };
        if let Some(exe) = exe {
            if exe.exists() {
                out.push(Game::new(name, exe, Platform::Epic));
            }
        }
    }
}

fn scan_folder(config: &AppConfig, root: &Path, platform: Platform, out: &mut Vec<Game>) {
    let Ok(entries) = fs::read_dir(root) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        if excluded(&name, config) {
            continue;
        }
        let Some(exe) = pick_executable(&path, &name) else { continue };
        out.push(Game::new(name, exe, platform));
    }
}

fn scan_gog(config: &AppConfig, out: &mut Vec<Game>) {
    if !config.scan_gog {
        return;
    }
    let root = env_dir("PROGRAMFILES(X86)", r"C:\Program Files (x86)")
        .join("GOG Galaxy")
        .join("Games");
    scan_folder(config, &root, Platform::Gog, out);
}

fn scan_xbox(config: &AppConfig, out: &mut Vec<Game>) {
    if !config.scan_xbox {
        return;
    }
    let root = env_dir("PROGRAMFILES", r"C:\Program Files").join("WindowsApps");
    scan_folder(config, &root, Platform::Xbox, out);
}

fn scan_custom(config: &AppConfig, out: &mut Vec<Game>) {
    for folder in &config.custom_folders {
        scan_folder(config, folder, Platform::Custom, out);
    }
}

/// Preenche tecnologia detectada e capa local a partir da pasta do jogo.
pub fn enrich(game: &mut Game) {
    let checks = [
        ("DLSS", "nvngx_dlss.dll"),
        ("DLSS-G", "nvngx_dlssg.dll"),
        ("XeSS", "libxess.dll"),
        ("FSR 3", "amd_fidelityfx_dx12.dll"),
        ("FSR 4", "amd_fidelityfx_vk.dll"),
    ];
    for (name, file) in checks {
        let path = game.directory.join(file);
        if path.exists() || game.directory.join(file.to_ascii_uppercase()).exists() {
            game.detected.push(DetectedTech {
                name: name.into(),
                version: String::new(),
            });
        }
    }
    for name in [
        "cover.jpg",
        "cover.png",
        "library_600x900.jpg",
        "poster.png",
        "boxart.jpg",
    ] {
        let path = game.directory.join(name);
        if path.is_file() {
            game.cover = Some(path);
            break;
        }
    }
}

pub fn scan(config: &AppConfig) -> Vec<Game> {
    let mut games = Vec::new();
    scan_steam(config, &mut games);
    scan_epic(config, &mut games);
    scan_gog(config, &mut games);
    scan_xbox(config, &mut games);
    scan_custom(config, &mut games);
    games.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
    games.dedup_by(|a, b| a.executable == b.executable);
    for game in &mut games {
        game.installed = install::is_installed(game);
        enrich(game);
    }
    games
}

pub fn add_manual(path: PathBuf) -> Option<Game> {
    if !path.is_file() || path.extension().and_then(|e| e.to_str()) != Some("exe") {
        return None;
    }
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Jogo")
        .to_string();
    Some(Game::new(name, path, Platform::Manual))
}
