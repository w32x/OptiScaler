// idioma: Rust 2021, arquivo: model.rs, alvo: Rust GPUI Clean / Windows 11 x64
//! Modelo de domínio do OptiScaler: jogos, plataformas, componentes, perfis e configuração.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Platform {
    Steam,
    Epic,
    Gog,
    Ea,
    Ubisoft,
    BattleNet,
    Heroic,
    Xbox,
    Lutris,
    Custom,
    Manual,
}

impl Platform {
    pub fn label(self) -> &'static str {
        match self {
            Self::Steam => "Steam",
            Self::Epic => "Epic",
            Self::Gog => "GOG",
            Self::Ea => "EA",
            Self::Ubisoft => "Ubisoft",
            Self::BattleNet => "Battle.net",
            Self::Heroic => "Heroic",
            Self::Xbox => "Xbox",
            Self::Lutris => "Lutris",
            Self::Custom => "Pasta",
            Self::Manual => "Manual",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ComponentKind {
    OptiScaler,
    Fakenvapi,
    Nukem,
    Fsr4,
    OptiPatcher,
    DlssEnabler,
}

impl ComponentKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::OptiScaler => "OptiScaler",
            Self::Fakenvapi => "Fakenvapi",
            Self::Nukem => "DLSSG to FSR3",
            Self::Fsr4 => "FSR 4",
            Self::OptiPatcher => "OptiPatcher",
            Self::DlssEnabler => "DLSS Enabler",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum GraphicsApi {
    #[default]
    Auto,
    Dx11,
    Dx12,
    Opengl,
    Vulkan,
}

impl GraphicsApi {
    pub const ALL: [Self; 5] = [Self::Auto, Self::Dx11, Self::Dx12, Self::Opengl, Self::Vulkan];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Automático",
            Self::Dx11 => "DX11",
            Self::Dx12 => "DX12",
            Self::Opengl => "OpenGL",
            Self::Vulkan => "Vulkan",
        }
    }

    /// Argumento de inicialização que força a API no jogo. Automático não passa
    /// nada: nesse caso o próprio jogo escolhe.
    pub fn launch_args(self) -> &'static [&'static str] {
        match self {
            Self::Auto => &[],
            Self::Dx11 => &["-dx11"],
            Self::Dx12 => &["-dx12"],
            Self::Opengl => &["-opengl"],
            Self::Vulkan => &["-vulkan"],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InjectionMethod {
    Dxgi,
    Winmm,
    D3d12,
    Dbghelp,
    Version,
    Wininet,
    Winhttp,
}

impl InjectionMethod {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dxgi => "dxgi.dll",
            Self::Winmm => "winmm.dll",
            Self::D3d12 => "d3d12.dll",
            Self::Dbghelp => "dbghelp.dll",
            Self::Version => "version.dll",
            Self::Wininet => "wininet.dll",
            Self::Winhttp => "winhttp.dll",
        }
    }

    pub fn dll(self) -> &'static str {
        self.label()
    }

    pub fn parse(text: &str) -> Self {
        match text.trim().to_ascii_lowercase().as_str() {
            "winmm.dll" => Self::Winmm,
            "d3d12.dll" => Self::D3d12,
            "dbghelp.dll" => Self::Dbghelp,
            "version.dll" => Self::Version,
            "wininet.dll" => Self::Wininet,
            "winhttp.dll" => Self::Winhttp,
            _ => Self::Dxgi,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Upscaler {
    Default,
    Fsr2,
    Fsr3,
    Fsr4,
    Xess,
    Dlss,
}

impl Upscaler {
    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "Padrao",
            Self::Fsr2 => "FSR 2",
            Self::Fsr3 => "FSR 3",
            Self::Fsr4 => "FSR 4",
            Self::Xess => "XeSS",
            Self::Dlss => "DLSS",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quality {
    Game,
    Native,
    Ultra,
    Balanced,
    Performance,
    UltraPerformance,
}

impl Quality {
    pub fn label(self) -> &'static str {
        match self {
            Self::Game => "Controle do jogo",
            Self::Native => "Native AA",
            Self::Ultra => "Ultra Quality",
            Self::Balanced => "Balanced",
            Self::Performance => "Performance",
            Self::UltraPerformance => "Ultra Performance",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DetectedTech {
    pub name: String,
    pub version: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    pub id: String,
    pub name: String,
    pub executable: PathBuf,
    pub directory: PathBuf,
    pub platform: Platform,
    pub installed: bool,
    pub injection: InjectionMethod,
    #[serde(default)]
    pub api: GraphicsApi,
    pub hidden: bool,
    pub upscaler: Upscaler,
    pub quality: Quality,
    pub frame_generation: bool,
    pub spoofing: bool,
    pub detected: Vec<DetectedTech>,
    #[serde(default)]
    pub cover: Option<PathBuf>,
}

impl Game {
    pub fn new(name: String, executable: PathBuf, platform: Platform) -> Self {
        let directory = executable.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let id = format!(
            "{}-{}",
            platform.label().to_ascii_lowercase().replace(' ', "-"),
            sha1_short(format!("{}|{}", name, executable.display()).as_bytes())
        );
        Self {
            id,
            name,
            executable,
            directory,
            platform,
            installed: false,
            injection: InjectionMethod::Dxgi,
            api: GraphicsApi::Auto,
            hidden: false,
            upscaler: Upscaler::Default,
            quality: Quality::Game,
            frame_generation: false,
            spoofing: false,
            detected: Vec::new(),
            cover: None,
        }
    }
}

fn sha1_short(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(bytes);
    digest.iter().take(6).map(|b| format!("{b:02x}")).collect()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub path: PathBuf,
    pub built_in: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppConfig {
    pub default_injection: InjectionMethod,
    pub default_upscaler: Upscaler,
    pub default_quality: Quality,
    pub show_beta: bool,
    pub show_nightly: bool,
    pub auto_unload: bool,
    pub scan_steam: bool,
    pub scan_epic: bool,
    pub scan_gog: bool,
    pub scan_xbox: bool,
    pub custom_folders: Vec<PathBuf>,
    pub exclusions: Vec<String>,
    pub steamgrid_key: String,
}

#[cfg(test)]
mod tests {
    use super::{GraphicsApi, InjectionMethod};

    #[test]
    fn parses_injection_methods() {
        assert_eq!(InjectionMethod::parse("winmm.dll"), InjectionMethod::Winmm);
        assert_eq!(InjectionMethod::parse("D3D12.DLL"), InjectionMethod::D3d12);
        assert_eq!(InjectionMethod::parse("desconhecido"), InjectionMethod::Dxgi);
    }

    #[test]
    fn api_launch_args() {
        assert!(GraphicsApi::Auto.launch_args().is_empty());
        assert_eq!(GraphicsApi::Dx11.launch_args(), &["-dx11"]);
        assert_eq!(GraphicsApi::Dx12.launch_args(), &["-dx12"]);
        assert_eq!(GraphicsApi::Opengl.launch_args(), &["-opengl"]);
        assert_eq!(GraphicsApi::Vulkan.launch_args(), &["-vulkan"]);
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            default_injection: InjectionMethod::Dxgi,
            default_upscaler: Upscaler::Default,
            default_quality: Quality::Game,
            show_beta: false,
            show_nightly: false,
            auto_unload: false,
            scan_steam: true,
            scan_epic: true,
            scan_gog: true,
            scan_xbox: true,
            custom_folders: Vec::new(),
            exclusions: vec![
                "Wallpaper Engine".into(),
                "Steamworks Redistributables".into(),
            ],
            steamgrid_key: String::new(),
        }
    }
}
