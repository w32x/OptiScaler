// idioma: Rust 2021, arquivo: store.rs, alvo: Rust GPUI Clean / Windows 11 x64
//! Persistência local: jogos, configuração, perfis e cache de downloads.

use crate::model::{AppConfig, Game, Profile};
use std::fs;
use std::path::PathBuf;

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("OptiScaler");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn games_path() -> PathBuf {
    data_dir().join("games.json")
}

fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn profiles_dir() -> PathBuf {
    let dir = data_dir().join("profiles");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn covers_dir() -> PathBuf {
    let dir = data_dir().join("covers");
    let _ = fs::create_dir_all(&dir);
    dir
}

/// Capa salva no diretório do OptiScaler com o nome exato do executável.
/// Assim, adicionar o mesmo .exe de novo reaproveita a capa automaticamente.
pub fn cover_path_for(executable: &std::path::Path) -> Option<PathBuf> {
    let stem = executable.file_stem()?.to_str()?;
    for extension in ["png", "jpg", "jpeg", "webp"] {
        let path = covers_dir().join(format!("{stem}.{extension}"));
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

/// Copia uma capa qualquer para `covers/<nome do executável>.<ext>`.
pub fn save_cover(executable: &std::path::Path, source: &std::path::Path) -> Option<PathBuf> {
    let stem = executable.file_stem()?.to_str()?;
    let extension = source
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();
    let target = covers_dir().join(format!("{stem}.{extension}"));
    if target == source {
        return Some(target);
    }
    fs::copy(source, &target).ok()?;
    Some(target)
}

/// Migra as capas já salvas para o nome do executável e liga capas existentes.
pub fn migrate_covers(games: &mut [Game]) {
    for game in games.iter_mut() {
        if let Some(source) = game.cover.clone() {
            if let Some(saved) = save_cover(&game.executable, &source) {
                game.cover = Some(saved);
                continue;
            }
        }
        game.cover = cover_path_for(&game.executable).or(game.cover.take());
    }
}

/// Recorta a capa no formato exato do card e arredonda os cantos no alfa.
///
/// O GPUI calcula o raio sobre a área real da imagem: com `ObjectFit::Cover` a
/// imagem fica maior que o card e os cantos arredondados caem fora da área
/// visível, por isso o card parecia quadrado. Aqui a capa já sai com a
/// proporção do card e do tamanho final, então basta desenhar com `Fill`.
pub fn rounded_cover(
    source: &PathBuf,
    id: &str,
    width: u32,
    height: u32,
    radius: f32,
) -> Option<PathBuf> {
    let target = covers_dir().join(format!("{id}_card_v6_{width}x{height}.png"));
    if target.is_file() {
        return Some(target);
    }
    let original = image::open(source).ok()?.to_rgba8();
    let (source_width, source_height) = original.dimensions();
    if source_width == 0 || source_height == 0 || width == 0 || height == 0 {
        return None;
    }

    // Recorte central na proporção do card, antes de reduzir.
    let (crop_x, crop_y, crop_width, crop_height) = cover_crop_rect(
        source_width,
        source_height,
        width,
        height,
    );
    let cropped =
        image::imageops::crop_imm(&original, crop_x, crop_y, crop_width, crop_height).to_image();
    let mut output = image::imageops::resize(
        &cropped,
        width,
        height,
        image::imageops::FilterType::Lanczos3,
    );

    // Máscara de canto com borda suave de 1px.
    let width_f = width as f32;
    let height_f = height as f32;
    for (x, y, pixel) in output.enumerate_pixels_mut() {
        let px = x as f32 + 0.5;
        let py = y as f32 + 0.5;
        let dx = if px < radius {
            radius - px
        } else if px > width_f - radius {
            px - (width_f - radius)
        } else {
            0.0
        };
        let dy = if py < radius {
            radius - py
        } else if py > height_f - radius {
            py - (height_f - radius)
        } else {
            0.0
        };
        if dx > 0.0 && dy > 0.0 {
            let distance = (dx * dx + dy * dy).sqrt();
            let coverage = (radius - distance + 0.5).clamp(0.0, 1.0);
            pixel.0[3] = (pixel.0[3] as f32 * coverage) as u8;
        }
    }

    output
        .save_with_format(&target, image::ImageFormat::Png)
        .ok()?;
    Some(target)
}

/// Retângulo central da imagem original que vira a capa do card.
fn cover_crop_rect(
    source_width: u32,
    source_height: u32,
    width: u32,
    height: u32,
) -> (u32, u32, u32, u32) {
    let target_ratio = width as f64 / height as f64;
    let source_ratio = source_width as f64 / source_height as f64;
    let (crop_width, crop_height) = if source_ratio > target_ratio {
        (
            ((source_height as f64 * target_ratio).round() as u32).max(1),
            source_height,
        )
    } else {
        (
            source_width,
            ((source_width as f64 / target_ratio).round() as u32).max(1),
        )
    };
    (
        (source_width - crop_width) / 2,
        (source_height - crop_height) / 2,
        crop_width,
        crop_height,
    )
}

/// Gera o fundo de vidro do botão de play: a própria capa desfocada, recortada
/// no formato exato do botão (30x30 px, raio 9). O arquivo tem alfa nos cantos,
/// então o GPUI desenha só o quadrado arredondado — sem mancha ao redor.
pub fn play_glass(source: &PathBuf, id: &str) -> Option<PathBuf> {
    let target = covers_dir().join(format!("{id}_play_glass.png"));
    if target.is_file() {
        return Some(target);
    }
    let original = image::open(source).ok()?.to_rgba8();
    let (source_width, source_height) = original.dimensions();
    if source_width == 0 || source_height == 0 {
        return None;
    }
    let (crop_x, crop_y, crop_width, crop_height) =
        cover_crop_rect(source_width, source_height, 356, 500);

    // O botão fica a 8px da borda direita e da base do card de 178x250.
    // Na capa gerada em 2x isso é x=280..340, y=424..484.
    let button_size = 60.0_f32;
    let button_x = 280.0_f32;
    let button_y = 424.0_f32;
    let scale_x = crop_width as f32 / 356.0;
    let scale_y = crop_height as f32 / 500.0;
    let source_x = crop_x as f32 + button_x * scale_x;
    let source_y = crop_y as f32 + button_y * scale_y;
    let source_size = button_size * scale_x;

    // Margem de 75% para o kernel de blur não buscar fora do recorte.
    let margin = source_size * 0.75;
    let left = (source_x - margin).max(0.0) as u32;
    let top = (source_y - margin).max(0.0) as u32;
    let right = (source_x + source_size + margin).min(source_width as f32) as u32;
    let bottom = (source_y + source_size + margin).min(source_height as f32) as u32;
    if right <= left || bottom <= top {
        return None;
    }
    let region = image::imageops::crop_imm(&original, left, top, right - left, bottom - top)
        .to_image();
    let enlarged = image::imageops::resize(&region, 150, 150, image::imageops::FilterType::Lanczos3);
    let blurred = image::imageops::blur(&enlarged, 9.0);
    let mut patch =
        image::imageops::crop_imm(&blurred, 45, 45, 60, 60).to_image();

    // Máscara do próprio botão, com 1px de antialias.
    let radius = 18.0_f32;
    for (x, y, pixel) in patch.enumerate_pixels_mut() {
        let px = x as f32 + 0.5;
        let py = y as f32 + 0.5;
        let qx = (px - 30.0).abs() - (30.0 - radius);
        let qy = (py - 30.0).abs() - (30.0 - radius);
        let signed = qx.max(0.0).hypot(qy.max(0.0)) + qx.min(qy).min(0.0) - radius;
        let weight = (0.5 - signed).clamp(0.0, 1.0);
        pixel.0[3] = (pixel.0[3] as f32 * weight) as u8;
    }

    patch
        .save_with_format(&target, image::ImageFormat::Png)
        .ok()?;
    Some(target)
}

/// Registra a API aplicada em cada inicialização para conferência posterior.
pub fn log_launch(name: &str, api: &str, args: &[&str]) {
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let line = format!("{timestamp}\t{name}\t{api}\t{}\n", args.join(" "));
    if let Ok(mut file) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(data_dir().join("launch.log"))
    {
        let _ = file.write_all(line.as_bytes());
    }
}

pub fn cache_dir() -> PathBuf {
    let dir = data_dir().join("cache");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn backups_dir() -> PathBuf {
    let dir = data_dir().join("backups");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn load_games() -> Vec<Game> {
    fs::read_to_string(games_path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save_games(games: &[Game]) -> bool {
    serde_json::to_string_pretty(games)
        .map(|text| fs::write(games_path(), text).is_ok())
        .unwrap_or(false)
}

/// Tira da biblioteca todo jogo cuja pasta não existe mais. A lista é salva
/// por quem chama, para que a poda e a remoção explícita sigam o mesmo caminho.
pub fn prune_missing(games: &mut Vec<Game>) -> usize {
    let before = games.len();
    games.retain(|game| game.directory.is_dir());
    before - games.len()
}

/// Apaga o que é só nosso do jogo: backups e capas recortadas. A capa original
/// em `covers/<exe>.<ext>` fica, porque outro jogo com o mesmo executável a reusa.
pub fn remove_game_data(game_id: &str) {
    let _ = fs::remove_dir_all(backups_dir().join(game_id));
    let prefix = format!("{game_id}_card_");
    if let Ok(entries) = fs::read_dir(covers_dir()) {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with(&prefix) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

pub fn load_config() -> AppConfig {
    fs::read_to_string(config_path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save_config(config: &AppConfig) -> bool {
    serde_json::to_string_pretty(config)
        .map(|text| fs::write(config_path(), text).is_ok())
        .unwrap_or(false)
}

pub fn load_profiles() -> Vec<Profile> {
    let mut profiles = vec![Profile {
        name: "OptiScaler Standard".into(),
        path: PathBuf::new(),
        built_in: true,
    }];
    let Ok(entries) = fs::read_dir(profiles_dir()) else {
        return profiles;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("ini") {
            continue;
        }
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Perfil")
            .to_string();
        profiles.push(Profile {
            name,
            path,
            built_in: false,
        });
    }
    profiles
}

pub fn write_profile(name: &str, content: &str) -> bool {
    let safe: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    fs::write(profiles_dir().join(format!("{safe}.ini")), content).is_ok()
}

pub fn backup_dir_for(game_id: &str) -> PathBuf {
    let dir = backups_dir().join(game_id);
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn cache_size() -> u64 {
    fn sum(path: &PathBuf) -> u64 {
        let mut total = 0;
        if let Ok(entries) = fs::read_dir(path) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    total += sum(&path);
                } else if let Ok(meta) = entry.metadata() {
                    total += meta.len();
                }
            }
        }
        total
    }
    sum(&cache_dir())
}

pub fn clear_cache() -> bool {
    let path = cache_dir();
    fs::remove_dir_all(&path).is_ok() && fs::create_dir_all(&path).is_ok()
}

#[cfg(test)]
mod tests {
    use super::prune_missing;
    use crate::model::{Game, Platform};
    use std::fs;

    #[test]
    fn prune_missing_removes_only_games_without_a_directory() {
        let root = std::env::temp_dir().join(format!("optiscaler-prune-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let exists = root.join("presente.exe");
        let gone = root.join("ausente").join("jogo.exe");
        let mut games = vec![
            Game::new("Presente".into(), exists, Platform::Manual),
            Game::new("Ausente".into(), gone, Platform::Manual),
        ];

        assert_eq!(prune_missing(&mut games), 1);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].name, "Presente");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn prune_missing_handles_an_empty_library() {
        let mut games: Vec<Game> = Vec::new();
        assert_eq!(prune_missing(&mut games), 0);
        assert!(games.is_empty());
    }
}
