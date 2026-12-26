// idioma: Rust 2021, arquivo: install.rs, alvo: Rust GPUI Clean / Windows 11 x64
//! Instalação e remoção do OptiScaler com backup dos arquivos originais.

use crate::model::{Game, GraphicsApi};
use crate::store;
use std::fs;
use std::path::{Path, PathBuf};

fn stamp() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
        .to_string()
}

fn ini_path(dir: &Path) -> PathBuf {
    dir.join("OptiScaler.ini")
}

/// DLL do OptiScaler tem essa assinatura em texto. Serve para não confundir
/// um DLL já injetado com o arquivo original do jogo no backup.
fn looks_like_optiscaler(path: &Path) -> bool {
    fs::read(path)
        .map(|bytes| bytes.windows(10).any(|w| w == b"OptiScaler"))
        .unwrap_or(false)
}

fn support_list(backup: &Path) -> Vec<String> {
    fs::read_to_string(backup.join("support_files.txt"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .filter(|name| !name.is_empty())
        .collect()
}

/// Copia as DLLs de suporte (FSR, XeSS, fakenvapi) para a pasta do jogo.
/// Arquivos que já existem são guardados no backup antes de serem substituídos.
fn copy_support(source: &Path, target: &Path, backup: &Path) -> Vec<String> {
    let mut copied = Vec::new();
    let Ok(entries) = fs::read_dir(source) else {
        return copied;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            continue;
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        let lower = name.to_ascii_lowercase();
        if !(lower.ends_with(".dll") || lower.ends_with(".ini")) {
            continue;
        }
        let destination = target.join(&name);
        if destination.exists() {
            let _ = fs::copy(&destination, backup.join(&name));
        }
        if fs::copy(&path, &destination).is_ok() {
            copied.push(name);
        }
    }
    copied
}

pub fn install(game: &Game, source_dll: &Path, profile: &str) -> Result<(), String> {
    if !source_dll.is_file() {
        return Err("DLL do OptiScaler nao encontrada no cache".into());
    }
    let dll_name = game.injection.dll();
    let target_dll = game.directory.join(dll_name);
    let backup = store::backup_dir_for(&game.id).join(stamp());
    fs::create_dir_all(&backup).map_err(|e| format!("backup: {e}"))?;

    if target_dll.exists() {
        fs::copy(&target_dll, backup.join(dll_name)).map_err(|e| format!("backup DLL: {e}"))?;
        // Um DLL já injetado não é arquivo original: não deve ser restaurado.
        if !looks_like_optiscaler(&target_dll) {
            fs::write(backup.join("had_original_dll"), b"1")
                .map_err(|e| format!("marcar DLL original: {e}"))?;
        }
    }
    let ini = ini_path(&game.directory);
    if ini.exists() {
        fs::copy(&ini, backup.join("OptiScaler.ini")).map_err(|e| format!("backup INI: {e}"))?;
    }

    fs::copy(source_dll, &target_dll).map_err(|e| format!("copiar DLL: {e}"))?;
    if let Some(cache) = source_dll.parent() {
        let support = copy_support(cache, &game.directory, &backup);
        let names = support.join("\n");
        let _ = fs::write(backup.join("support_files.txt"), names);
    }
    if !profile.trim().is_empty() {
        fs::write(&ini, profile).map_err(|e| format!("escrever INI: {e}"))?;
    }
    Ok(())
}

pub fn uninstall(game: &Game) -> Result<(), String> {
    let dll = game.directory.join(game.injection.dll());
    let ini = ini_path(&game.directory);
    let backups = store::backup_dir_for(&game.id);

    let mut dirs: Vec<PathBuf> = fs::read_dir(&backups)
        .map(|entries| entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect())
        .unwrap_or_default();
    dirs.sort_by(|a, b| b.file_name().cmp(&a.file_name()));

    let restore_from = dirs.first().cloned();
    if let Some(dir) = restore_from {
        let saved_dll = dir.join(game.injection.dll());
        let had_original = dir.join("had_original_dll").exists();
        if had_original && saved_dll.exists() {
            fs::copy(&saved_dll, &dll).map_err(|e| format!("restaurar DLL: {e}"))?;
        } else {
            // Nunca restaura um DLL que já era o OptiScaler: isso fazia o
            // botão Remover parecer inútil.
            let _ = fs::remove_file(&dll);
        }
        let saved_ini = dir.join("OptiScaler.ini");
        if saved_ini.exists() {
            fs::copy(&saved_ini, &ini).map_err(|e| format!("restaurar INI: {e}"))?;
        } else {
            let _ = fs::remove_file(&ini);
        }
        for name in support_list(&dir) {
            let saved = dir.join(&name);
            let target = game.directory.join(&name);
            if saved.exists() {
                let _ = fs::copy(&saved, &target);
            } else {
                let _ = fs::remove_file(&target);
            }
        }
    } else {
        let _ = fs::remove_file(&dll);
        let _ = fs::remove_file(&ini);
    }
    Ok(())
}

pub fn is_installed(game: &Game) -> bool {
    game.directory.join(game.injection.dll()).exists()
}

/// Desfaz os valores forçados por versões antigas do nosso cliente e deixa o
/// OptiScaler 0.9.5 decidir sozinho. Forçar AutoExposure e resource barriers
/// fazia o engine criar cópias de textura e estourar a memória em vários jogos.
pub fn restore_upstream_defaults(game: &Game) -> Result<(), String> {
    let ini = ini_path(&game.directory);
    if !ini.is_file() {
        return Ok(());
    }
    let text = fs::read_to_string(&ini).unwrap_or_default();
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    lines.retain(|line| {
        let name = line.split_once('=').map(|(key, _)| key.trim()).unwrap_or("");
        !matches!(
            name.to_ascii_lowercase().as_str(),
            "upscalers"
                | "d3d12_upscaler"
                | "outputupscaler"
                | "quality"
                | "sharpness"
                | "fpsoverlayrows"
                | "fpsoverlayfpsrow"
                | "fpsoverlayshowratio"
                | "fpsoverlaycompactlabels"
        )
    });
    fs::write(&ini, format!("{}\n", lines.join("\n"))).map_err(|e| format!("escrever INI: {e}"))?;

    set_ini_flag(&ini, "ColorResourceBarrier", "auto")?;
    set_ini_flag(&ini, "MotionVectorResourceBarrier", "auto")?;
    set_ini_flag(&ini, "AutoExposure", "auto")?;
    set_ini_flag(&ini, "Fsr4EnableWatermark", "auto")
}

/// Plugin oficial do OptiPatcher: `plugins\OptiPatcher.asi` + LoadAsiPlugins.
fn patch_asi(game: &Game) -> PathBuf {
    game.directory.join("plugins").join("OptiPatcher.asi")
}

pub fn is_patch_installed(game: &Game) -> bool {
    patch_asi(game).is_file()
}

/// Altera uma chave do OptiScaler.ini preservando o restante do arquivo.
/// Quando a chave não existe, entra na seção informada.
fn set_ini_flag(ini: &Path, key: &str, value: &str) -> Result<(), String> {
    set_ini_value(ini, "[OptiScaler]", key, value)
}

fn set_ini_value(ini: &Path, section: &str, key: &str, value: &str) -> Result<(), String> {
    let text = fs::read_to_string(ini).unwrap_or_default();
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let mut found = false;
    for line in &mut lines {
        if let Some((name, _)) = line.split_once('=') {
            if name.trim().eq_ignore_ascii_case(key) {
                *line = format!("{}={}", name.trim(), value);
                found = true;
            }
        }
    }
    if !found {
        let section_index = lines
            .iter()
            .position(|line| line.trim().eq_ignore_ascii_case(section));
        if let Some(index) = section_index {
            lines.insert(index + 1, format!("{key}={value}"));
        } else {
            lines.push(section.to_string());
            lines.push(format!("{key}={value}"));
        }
    }
    fs::write(ini, format!("{}\n", lines.join("\n"))).map_err(|e| format!("escrever INI: {e}"))
}

/// Overlay de FPS e menu ativos por padrão, no canto superior direito.
/// Segue o `OptiScaler.ini` do release 0.9.5: `FpsOverlayType` vai de 0 a 6,
/// então o antigo valor 7 e as chaves `FpsOverlayRows`/`FpsOverlay*Row` saíram.
pub fn ensure_overlay_defaults(game: &Game) -> Result<(), String> {
    let ini = ini_path(&game.directory);
    if !ini.is_file() {
        return Ok(());
    }
    set_ini_value(&ini, "[Menu]", "OverlayMenu", "true")?;
    set_ini_value(&ini, "[Menu]", "ShowFps", "false")?;
    set_ini_value(&ini, "[Menu]", "FpsOverlayPos", "1")?;
    set_ini_value(&ini, "[Menu]", "FpsOverlayType", "1")?;
    set_ini_value(&ini, "[Menu]", "FpsScale", "auto")?;
    set_ini_value(&ini, "[Menu]", "FpsOverlayAlpha", "auto")?;
    set_ini_value(&ini, "[Menu]", "FpsOverlayHorizontal", "false")
}

/// Jogos UE4 só iniciam num RHI para o qual têm shaders cozidos. Sem isso,
/// `-vulkan` gera "COOKED_*_VULKAN_SM5.bin is missing" e o jogo nem abre.
pub fn api_supported(game: &Game, api: GraphicsApi) -> bool {
    fn has_file(dir: &Path, needles: &[&str], depth: u32) -> bool {
        if depth == 0 {
            return false;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            return false;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if has_file(&path, needles, depth - 1) {
                    return true;
                }
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("bin"))
                .unwrap_or(false)
            {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let lower = name.to_ascii_lowercase();
                if needles.iter().any(|needle| lower.contains(needle)) {
                    return true;
                }
            }
        }
        false
    }

    match api {
        GraphicsApi::Vulkan => has_file(&game.directory, &["vulkan"], 6),
        GraphicsApi::Opengl => has_file(&game.directory, &["opengl", "glsl"], 6),
        _ => true,
    }
}

/// O OptiScaler pode reescrever o INI e desligar o sinalizador. Reaplica
/// `LoadAsiPlugins=true` antes de iniciar quando o .asi está presente.
pub fn ensure_patch_enabled(game: &Game) -> Result<(), String> {
    if !is_patch_installed(game) {
        return Ok(());
    }
    set_ini_flag(&ini_path(&game.directory), "LoadAsiPlugins", "true")
}

/// Copia o .asi para plugins\ e ativa o carregamento de ASI plugins.
pub fn install_patch(game: &Game, source: &Path) -> Result<(), String> {
    if !source.is_file() {
        return Err("OptiPatcher.asi nao encontrado no cache".into());
    }
    let target = patch_asi(game);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("criar plugins: {e}"))?;
    }
    fs::copy(source, &target).map_err(|e| format!("copiar OptiPatcher.asi: {e}"))?;
    set_ini_flag(&ini_path(&game.directory), "LoadAsiPlugins", "true")
}

/// Remove o .asi e desativa o carregamento de ASI plugins.
pub fn uninstall_patch(game: &Game) -> Result<(), String> {
    let target = patch_asi(game);
    if target.is_file() {
        fs::remove_file(&target).map_err(|e| format!("remover OptiPatcher.asi: {e}"))?;
    }
    set_ini_flag(&ini_path(&game.directory), "LoadAsiPlugins", "false")
}

pub fn backup_count(game: &Game) -> usize {
    fs::read_dir(store::backup_dir_for(&game.id))
        .map(|entries| entries.filter(|e| e.as_ref().map(|x| x.path().is_dir()).unwrap_or(false)).count())
        .unwrap_or(0)
}

/// Perfil oficial do release 0.9.5, baixado do repositório upstream.
/// Tudo em `auto`: forçar valores de GPU/jogo é o que causa os erros de memória.
pub fn standard_profile() -> &'static str {
    include_str!("../assets/OptiScaler.ini")
}

#[cfg(test)]
mod tests {
    use super::{
        api_supported, ensure_overlay_defaults, ini_path, install, install_patch, is_patch_installed,
        restore_upstream_defaults, standard_profile, uninstall, uninstall_patch,
    };
    use crate::model::{Game, GraphicsApi, Platform};
    use crate::store;
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn optipatcher_install_and_remove() {
        let dir = std::env::temp_dir().join("optiscaler-patch-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let game = Game::new(
            "patchtest".into(),
            dir.join("patchtest.exe"),
            Platform::Manual,
        );
        let source = dir.join("OptiPatcher.asi");
        fs::write(&source, b"asi").unwrap();
        fs::write(ini_path(&dir), standard_profile()).unwrap();

        install_patch(&game, &source).unwrap();
        assert!(is_patch_installed(&game));
        let ini = fs::read_to_string(ini_path(&dir)).unwrap();
        assert!(ini.contains("LoadAsiPlugins=true"));

        uninstall_patch(&game).unwrap();
        assert!(!is_patch_installed(&game));
        let ini = fs::read_to_string(ini_path(&dir)).unwrap();
        assert!(ini.contains("LoadAsiPlugins=false"));

        let _ = fs::remove_dir_all(PathBuf::from(dir));
    }

    #[test]
    fn overlay_defaults_are_applied() {
        let dir = std::env::temp_dir().join("optiscaler-overlay-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let game = Game::new("overlay".into(), dir.join("jogo.exe"), Platform::Manual);
        fs::write(ini_path(&dir), "[OptiScaler]\nLoadAsiPlugins=true\n").unwrap();

        ensure_overlay_defaults(&game).unwrap();
        let ini = fs::read_to_string(ini_path(&dir)).unwrap();
        assert!(ini.contains("[Menu]"));
        assert!(ini.contains("OverlayMenu=true"));
        assert!(ini.contains("ShowFps=false"));
        assert!(ini.contains("FpsOverlayPos=1"));
        assert!(ini.contains("FpsOverlayType=1"));
        assert!(ini.contains("FpsScale=auto"));
        assert!(ini.contains("FpsOverlayAlpha=auto"));
        assert!(ini.contains("FpsOverlayHorizontal=false"));
        assert!(!ini.contains("FpsOverlayRows"));
        let _ = fs::remove_dir_all(PathBuf::from(dir));
    }

    #[test]
    fn standard_profile_uses_the_upstream_095_sections() {
        let profile = standard_profile();
        for section in [
            "[Upscalers]",
            "[FrameGen]",
            "[FSR]",
            "[Menu]",
            "[Plugins]",
            "[InitFlags]",
            "[Hotfix]",
        ] {
            assert!(profile.contains(section), "seção ausente: {section}");
        }
        assert!(profile.contains("Dx12Upscaler=auto"));
        assert!(profile.contains("Fsr4ForceEnableInt8=auto"));
        assert!(!profile.contains("[OptiScaler]"));
        assert!(!profile.contains("D3D12_Upscaler"));
        assert!(!profile.contains("FpsOverlayType=7"));
        assert!(!profile.contains("ColorResourceBarrier=4"));
        assert!(!profile.contains("AutoExposure=true"));
        assert!(profile.contains("ColorResourceBarrier=auto"));
        assert!(profile.contains("AutoExposure=auto"));
    }

    #[test]
    fn forced_hotfixes_are_reset_to_auto() {
        let dir = std::env::temp_dir().join("optiscaler-defaults-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let game = Game::new("defaults".into(), dir.join("jogo.exe"), Platform::Manual);
        fs::write(
            ini_path(&dir),
            "[Hotfix]\nColorResourceBarrier=4\nMotionVectorResourceBarrier=8\n\
             [InitFlags]\nAutoExposure=true\n[OptiScaler]\nUpscalers=fsr2x,d3d12\n",
        )
        .unwrap();

        restore_upstream_defaults(&game).unwrap();
        let ini = fs::read_to_string(ini_path(&dir)).unwrap();
        assert!(ini.contains("ColorResourceBarrier=auto"));
        assert!(ini.contains("MotionVectorResourceBarrier=auto"));
        assert!(ini.contains("AutoExposure=auto"));
        assert!(!ini.contains("Upscalers="));
        let _ = fs::remove_dir_all(PathBuf::from(dir));
    }

    #[test]
    fn vulkan_requires_cooked_shaders() {
        let dir = std::env::temp_dir().join("optiscaler-vulkan-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("Engine/EngineContent/Shaders")).unwrap();
        let game = Game::new("vulkan".into(), dir.join("jogo.exe"), Platform::Manual);
        assert!(!api_supported(&game, GraphicsApi::Vulkan));

        fs::write(
            dir.join("Engine/EngineContent/Shaders/COOKED_VULKAN_SM5.bin"),
            b"shader",
        )
        .unwrap();
        assert!(api_supported(&game, GraphicsApi::Vulkan));
        assert!(api_supported(&game, GraphicsApi::Auto));
        let _ = fs::remove_dir_all(PathBuf::from(dir));
    }

    #[test]
    fn remove_deletes_already_injected_dll() {
        let dir = std::env::temp_dir().join("optiscaler-remove-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let game = Game::new(
            "remover-teste".into(),
            dir.join("jogo.exe"),
            Platform::Manual,
        );
        let source = dir.join("optiscaler-fonte.dll");
        fs::write(&source, b"dll nova").unwrap();
        let target = dir.join("dxgi.dll");
        fs::write(&target, b"OptiScaler ja injetado").unwrap();

        install(&game, &source, "").unwrap();
        assert!(target.exists());
        uninstall(&game).unwrap();
        // O backup continha um DLL injetado, não o original: deve sumir.
        assert!(!target.exists());

        let _ = fs::remove_dir_all(PathBuf::from(dir));
        let _ = fs::remove_dir_all(store::backup_dir_for(&game.id));
    }
}
