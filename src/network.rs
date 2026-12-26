// idioma: Rust 2021, arquivo: network.rs, alvo: Rust GPUI Clean / Windows 11 x64
//! Versões e downloads dos componentes a partir dos repositórios oficiais.

use crate::model::ComponentKind;
use crate::store;
use reqwest::blocking::Client;
use serde_json::Value;
use std::fs::File;
use std::io::{Cursor, Read, Write};
use std::path::PathBuf;
use std::time::Duration;

fn repo(kind: ComponentKind) -> (&'static str, &'static str) {
    match kind {
        ComponentKind::OptiScaler => ("optiscaler", "OptiScaler"),
        ComponentKind::Fakenvapi => ("optiscaler", "fakenvapi"),
        ComponentKind::Nukem => ("Nukem9", "dlssg-to-fsr3"),
        ComponentKind::Fsr4 => ("Optiscaler-Client", "OptiScaler-Extras"),
        ComponentKind::OptiPatcher => ("optiscaler", "OptiPatcher"),
        ComponentKind::DlssEnabler => ("Optiscaler-Client", "OptiScaler-DlssEnabler"),
    }
}

fn client() -> Client {
    Client::builder()
        .timeout(Duration::from_secs(60))
        .user_agent("OptiScaler-GPUI")
        .build()
        .expect("cliente HTTP")
}

#[derive(Clone, Debug)]
pub struct Release {
    pub tag: String,
    pub asset_name: String,
    pub asset_url: String,
}

pub fn latest(kind: ComponentKind) -> Result<Release, String> {
    let (owner, name) = repo(kind);
    let url = format!("https://api.github.com/repos/{owner}/{name}/releases/latest");
    let value: Value = client()
        .get(url)
        .send()
        .map_err(|e| format!("rede: {e}"))?
        .error_for_status()
        .map_err(|e| format!("GitHub: {e}"))?
        .json()
        .map_err(|e| format!("JSON: {e}"))?;

    let tag = value["tag_name"].as_str().unwrap_or("").to_string();
    let mut chosen: Option<(String, String, u8)> = None;
    let mut fallback: Option<(String, String)> = None;
    if let Some(assets) = value["assets"].as_array() {
        for asset in assets {
            let asset_name = asset["name"].as_str().unwrap_or("").to_string();
            let Some(download) = asset["browser_download_url"].as_str() else {
                continue;
            };
            if fallback.is_none() {
                fallback = Some((asset_name.clone(), download.to_string()));
            }
            let lower = asset_name.to_ascii_lowercase();
            let rank = if lower.ends_with(".7z") {
                0
            } else if lower.ends_with(".zip") {
                1
            } else if lower.ends_with(".dll") {
                2
            } else if lower.ends_with(".asi") {
                3
            } else {
                continue;
            };
            if chosen.as_ref().map(|(_, _, best)| rank < *best).unwrap_or(true) {
                chosen = Some((asset_name, download.to_string(), rank));
            }
        }
    }
    // Um release sem asset utilizável ainda serve para consultar a versão.
    let (asset_name, asset_url) = match chosen {
        Some((name, url, _)) => (name, url),
        None => fallback.unwrap_or_default(),
    };
    Ok(Release {
        tag,
        asset_name,
        asset_url,
    })
}

fn safe_name(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' { c } else { '_' })
        .collect()
}

/// Baixa o asset e devolve o caminho do primeiro DLL utilizável no cache.
pub fn download(kind: ComponentKind, release: &Release) -> Result<PathBuf, String> {
    let dir = store::cache_dir().join(safe_name(kind.label())).join(safe_name(&release.tag));
    std::fs::create_dir_all(&dir).map_err(|e| format!("cache: {e}"))?;
    if let Some(cached) = find_asset(&dir, kind) {
        return Ok(cached);
    }
    if release.asset_url.is_empty() {
        return Err("release sem asset para download".into());
    }
    let mut bytes = Vec::new();
    client()
        .get(&release.asset_url)
        .send()
        .map_err(|e| format!("download: {e}"))?
        .error_for_status()
        .map_err(|e| format!("download: {e}"))?
        .read_to_end(&mut bytes)
        .map_err(|e| format!("leitura: {e}"))?;

    let archive_path = dir.join(safe_name(&release.asset_name));
    File::create(&archive_path)
        .and_then(|mut f| f.write_all(&bytes))
        .map_err(|e| format!("gravar asset: {e}"))?;

    let lower = release.asset_name.to_ascii_lowercase();
    if lower.ends_with(".dll") || lower.ends_with(".asi") {
        return Ok(archive_path);
    }

    if lower.ends_with(".7z") {
        sevenz_rust::decompress_file(&archive_path, &dir)
            .map_err(|e| format!("extrair 7z: {e}"))?;
    } else {
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("zip: {e}"))?;
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).map_err(|e| format!("zip entry: {e}"))?;
            let name = entry.name().to_string();
            if name.contains("__macosx") || name.contains("..") || name.starts_with('/') {
                continue;
            }
            let target = dir.join(&name);
            if let Some(parent) = target.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let mut out = File::create(&target).map_err(|e| format!("criar arquivo: {e}"))?;
            std::io::copy(&mut entry, &mut out).map_err(|e| format!("extrair: {e}"))?;
        }
    }

    find_asset(&dir, kind)
        .ok_or_else(|| format!("pacote sem arquivo utilizável para {}", kind.label()))
}

/// Escolhe o arquivo que realmente carrega o componente. No pacote do
/// OptiScaler existem várias DLLs (XeSS, FFX, fakenvapi) que já causaram
/// injeção errada quando escolhidas pela ordem.
fn find_asset(dir: &PathBuf, kind: ComponentKind) -> Option<PathBuf> {
    fn walk(dir: &PathBuf, out: &mut Vec<PathBuf>) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, out);
                } else {
                    out.push(path);
                }
            }
        }
    }
    let wanted: &[&str] = match kind {
        ComponentKind::OptiScaler => &["optiscaler.dll", "nvngx.dll"],
        ComponentKind::OptiPatcher => &["optipatcher.asi"],
        ComponentKind::Fakenvapi => &["fakenvapi.dll"],
        ComponentKind::Nukem => &["dlssg_to_fsr3_amd_is_better.dll"],
        ComponentKind::Fsr4 => &["amd_fidelityfx_upscaler_dx12.dll"],
        ComponentKind::DlssEnabler => &["version.dll"],
    };
    let mut files = Vec::new();
    walk(dir, &mut files);
    for name in wanted {
        if let Some(path) = files.iter().find(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.to_ascii_lowercase() == *name)
                .unwrap_or(false)
        }) {
            return Some(path.clone());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{download, find_asset, latest, safe_name};
    use crate::model::ComponentKind;
    use crate::store;
    use std::fs;

    #[test]
    #[ignore = "requer acesso ao GitHub"]
    fn downloads_optipatcher_release() {
        let release = latest(ComponentKind::OptiPatcher).unwrap();
        assert_eq!(release.tag, "rolling");
        assert_eq!(release.asset_name, "OptiPatcher.asi");
        let path = download(ComponentKind::OptiPatcher, &release).unwrap();
        assert!(path.is_file());
        println!("asset em {}", path.display());
    }

    #[test]
    #[ignore = "extrai o release oficial em cache"]
    fn cached_dll_matches_upstream_archive() {
        let release = latest(ComponentKind::OptiScaler).unwrap();
        let dir = store::cache_dir()
            .join(safe_name(ComponentKind::OptiScaler.label()))
            .join(safe_name(&release.tag));
        let archive = dir.join(safe_name(&release.asset_name));
        let extracted = std::env::temp_dir().join("opticheck-extract");
        let _ = fs::remove_dir_all(&extracted);
        fs::create_dir_all(&extracted).unwrap();
        sevenz_rust::decompress_file(&archive, &extracted).unwrap();
        let official = find_asset(&extracted, ComponentKind::OptiScaler).unwrap();
        let cached = find_asset(&dir, ComponentKind::OptiScaler).unwrap();
        assert_eq!(fs::read(official).unwrap(), fs::read(cached).unwrap());
        let _ = fs::remove_dir_all(extracted);
    }
}
