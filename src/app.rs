// idioma: Rust 2021, arquivo: app.rs, alvo: Rust egui/eframe 0.36.2 / Windows 11 x64
//! Casca do OptiScaler em egui: trilho, lista de jogos e painel de detalhe.
//! Três colunas sobre a mesma superfície de vidro, como VOIDCLEANNER e CEMO.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use egui::{
    Align, Align2, Color32, CursorIcon, Direction, Id, Key, Label, Layout, Margin, Rect, Response,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, TextureId, Ui, UiBuilder, Vec2,
};

use crate::backdrop;
use crate::componentes::{self, botao, botao_pequeno, selo, tint, TipoBotao};
use crate::icones;
use crate::model::{AppConfig, ComponentKind, Game, GraphicsApi, Platform};
use crate::tema::*;
use crate::{install, network, scanner, store, tema};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Jogos,
    Configuracoes,
}

impl Section {
    fn label(self) -> &'static str {
        match self {
            Self::Jogos => "Jogos",
            Self::Configuracoes => "Configurações",
        }
    }

    fn icone(self) -> &'static str {
        match self {
            Self::Jogos => "games",
            Self::Configuracoes => "settings",
        }
    }
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
enum Event {
    ScanFinished(Vec<Game>),
    GameAdded(Game),
    CoverSet(Game),
    Status(String),
    InstallFinished(Result<String, String>),
    PatchFinished(Result<String, String>),
    VersionFound(ComponentKind, String, PathBuf),
    Failed(String),
}

/// API escolhida só é usada se o jogo tiver shaders cozidos para ela.
fn launch_api(game: &Game) -> (GraphicsApi, bool) {
    if install::api_supported(game, game.api) {
        (game.api, false)
    } else {
        (GraphicsApi::Auto, true)
    }
}

/// Um scan acrescenta jogos, nunca apaga os que o usuário adicionou.
fn merge_games(existing: Vec<Game>, found: Vec<Game>) -> Vec<Game> {
    let mut merged = found;
    for game in existing {
        if !merged.iter().any(|g| g.executable == game.executable) {
            merged.push(game);
        }
    }
    merged.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
    merged
}

fn uv() -> Rect {
    Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0))
}

pub struct OptiApp {
    section: Section,
    games: Vec<Game>,
    config: AppConfig,
    selected: Option<usize>,
    platform_filter: Option<Platform>,
    status: String,
    busy: bool,
    #[allow(dead_code)]
    progress: f32,
    versions: Vec<(ComponentKind, String)>,
    packages: Vec<(ComponentKind, PathBuf)>,
    drain_started: bool,
    tx: Sender<Event>,
    rx: Arc<Mutex<Receiver<Event>>>,
    renaming: Option<usize>,
    rename_buffer: String,
    focar_rename: bool,
    texturas: HashMap<String, TextureHandle>,
}

impl OptiApp {
    pub fn new() -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut games = store::load_games();
        store::migrate_covers(&mut games);
        let perdidos = store::prune_missing(&mut games);
        store::save_games(&games);
        let status = if perdidos == 0 {
            "Pronto. Use Escanear para descobrir jogos.".to_string()
        } else {
            format!(
                "Pronto. {perdidos} {} sem pasta removid{} da biblioteca.",
                if perdidos == 1 { "jogo" } else { "jogos" },
                if perdidos == 1 { "o" } else { "os" }
            )
        };
        Self {
            section: Section::Jogos,
            games,
            config: store::load_config(),
            selected: None,
            platform_filter: None,
            status,
            busy: false,
            progress: 0.0,
            versions: Vec::new(),
            packages: Vec::new(),
            drain_started: false,
            tx,
            rx: Arc::new(Mutex::new(rx)),
            renaming: None,
            rename_buffer: String::new(),
            focar_rename: false,
            texturas: HashMap::new(),
        }
    }

    /// Drena o canal de eventos das threads de trabalho.
    fn drenar(&mut self) {
        let mut eventos = Vec::new();
        if let Ok(guard) = self.rx.lock() {
            while let Ok(evento) = guard.try_recv() {
                eventos.push(evento);
            }
        }
        for evento in eventos {
            self.apply(evento);
        }
    }

    fn apply(&mut self, event: Event) {
        match event {
            Event::ScanFinished(found) => {
                // Um scan nunca apaga jogo adicionado pelo usuário. Só o comando
                // explícito de remover tira um jogo da biblioteca.
                self.games = merge_games(std::mem::take(&mut self.games), found);
                store::migrate_covers(&mut self.games);
                let perdidos = store::prune_missing(&mut self.games);
                if self.selected.is_some_and(|index| index >= self.games.len()) {
                    self.selected = None;
                }
                self.busy = false;
                self.progress = 1.0;
                store::save_games(&self.games);
                self.status = if perdidos == 0 {
                    format!("{} jogos na biblioteca.", self.games.len())
                } else {
                    format!(
                        "{} jogos na biblioteca. {} sem pasta removid{}.",
                        self.games.len(),
                        perdidos,
                        if perdidos == 1 { "o" } else { "os" }
                    )
                };
            }
            Event::CoverSet(updated) => {
                if let Some(game) = self.games.iter_mut().find(|g| g.id == updated.id) {
                    *game = updated;
                    store::save_games(&self.games);
                    self.status = "Capa atualizada.".into();
                }
            }
            Event::GameAdded(mut game) => {
                scanner::enrich(&mut game);
                if game.cover.is_none() {
                    game.cover = store::cover_path_for(&game.executable);
                }
                if !self.games.iter().any(|g| g.executable == game.executable) {
                    self.status = format!("{} adicionado.", game.name);
                    self.games.push(game);
                    self.games
                        .sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
                    store::save_games(&self.games);
                } else {
                    self.status = "Esse executável já está na biblioteca.".into();
                }
            }
            Event::Status(text) => self.status = text,
            Event::InstallFinished(result) => {
                self.busy = false;
                self.progress = 1.0;
                match result {
                    Ok(name) => self.status = format!("OptiScaler installed em {name}."),
                    Err(err) => self.status = format!("Falha na instalação: {err}"),
                }
            }
            Event::PatchFinished(result) => {
                self.busy = false;
                self.progress = 1.0;
                match result {
                    Ok(name) => self.status = format!("OptiPatcher aplicado em {name}."),
                    Err(err) => self.status = format!("Falha no OptiPatcher: {err}"),
                }
            }
            Event::VersionFound(kind, version, path) => {
                self.versions.retain(|(k, _)| *k != kind);
                self.packages.retain(|(k, _)| *k != kind);
                self.status = format!("{}: {version}", kind.label());
                self.versions.push((kind, version));
                self.packages.push((kind, path));
            }
            Event::Failed(err) => {
                self.busy = false;
                self.status = format!("Erro: {err}");
            }
        }
    }

    fn scan(&mut self) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.progress = 0.15;
        self.status = "Escaneando bibliotecas...".into();
        let tx = self.tx.clone();
        let config = self.config.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Event::Status("Lendo manifests das bibliotecas...".into()));
            let games = scanner::scan(&config);
            let _ = tx.send(Event::ScanFinished(games));
        });
    }

    fn install_selected(&mut self) {
        if self.busy {
            return;
        }
        let Some(index) = self.selected else {
            self.status = "Selecione um jogo antes de instalar.".into();
            return;
        };
        let game = self.games[index].clone();
        let dll = self
            .packages
            .iter()
            .find(|(kind, _)| *kind == ComponentKind::OptiScaler)
            .map(|(_, path)| path.clone());
        self.busy = true;
        self.progress = 0.2;
        self.status = format!("Instalando OptiScaler em {}...", game.name);
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<String, String> {
                let dll = match dll {
                    Some(path) if path.is_file() => path,
                    _ => {
                        let release = network::latest(ComponentKind::OptiScaler)?;
                        network::download(ComponentKind::OptiScaler, &release)?
                    }
                };
                // Usa o OptiScaler.ini original que veio dentro do release,
                // ao lado do DLL. Só cai para o embedado se o pacote não trouxer.
                let profile = dll
                    .parent()
                    .map(|dir| dir.join("OptiScaler.ini"))
                    .filter(|path| path.is_file())
                    .and_then(|path| std::fs::read_to_string(path).ok())
                    .unwrap_or_else(|| install::standard_profile().to_string());
                install::install(&game, &dll, &profile)?;
                Ok(game.name.clone())
            })();
            let _ = tx.send(Event::InstallFinished(result));
        });
    }

    fn add_game(&mut self) {
        if self.busy {
            return;
        }
        self.status = "Escolha o executável do jogo...".into();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let escolhido = rfd::FileDialog::new()
                .set_title("Adicionar jogo")
                .add_filter("Executável", &["exe"])
                .pick_file();
            match escolhido.and_then(scanner::add_manual) {
                Some(game) => {
                    let _ = tx.send(Event::GameAdded(game));
                }
                None => {
                    let _ = tx.send(Event::Status("Seleção cancelada.".into()));
                }
            }
        });
    }

    fn set_cover(&mut self) {
        let Some(index) = self.selected else { return };
        let mut game = self.games[index].clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let picked = rfd::FileDialog::new()
                .set_title("Escolher capa do jogo")
                .add_filter("Imagem", &["jpg", "jpeg", "png", "webp"])
                .pick_file();
            if let Some(source) = picked {
                if let Some(target) = store::save_cover(&game.executable, &source) {
                    game.cover = Some(target);
                    let _ = tx.send(Event::CoverSet(game));
                } else {
                    let _ = tx.send(Event::Status("Não foi possível copiar a capa.".into()));
                }
            }
        });
    }

    fn run_game(&mut self) {
        let Some(game) = self
            .selected
            .and_then(|index| self.games.get(index))
            .cloned()
        else {
            return;
        };
        if install::is_patch_installed(&game) {
            let _ = install::ensure_patch_enabled(&game);
        }
        let _ = install::ensure_overlay_defaults(&game);
        if game.api == GraphicsApi::Dx12 {
            let _ = install::restore_upstream_defaults(&game);
        }
        let (api, fallback) = launch_api(&game);
        let args = api.launch_args();
        let result = std::process::Command::new(&game.executable)
            .current_dir(&game.directory)
            .args(args)
            .spawn();
        self.status = match result {
            Ok(_) => {
                store::log_launch(&game.name, api.label(), args);
                if fallback {
                    format!(
                        "Iniciando {} (Automático): {} sem shaders cozidos neste jogo.",
                        game.name,
                        game.api.label()
                    )
                } else {
                    format!("Iniciando {} ({}).", game.name, api.label())
                }
            }
            Err(err) => format!("Falha ao iniciar {}: {err}", game.name),
        };
    }

    /// Play do card: abre o jogo e recolhe o OptiScaler para a barra.
    fn run_game_at(&mut self, index: usize, ctx: &egui::Context) {
        let Some(game) = self.games.get(index).cloned() else {
            return;
        };
        if install::is_patch_installed(&game) {
            let _ = install::ensure_patch_enabled(&game);
        }
        let _ = install::ensure_overlay_defaults(&game);
        if game.api == GraphicsApi::Dx12 {
            let _ = install::restore_upstream_defaults(&game);
        }
        let (api, fallback) = launch_api(&game);
        let args = api.launch_args();
        match std::process::Command::new(&game.executable)
            .current_dir(&game.directory)
            .args(args)
            .spawn()
        {
            Ok(_) => {
                store::log_launch(&game.name, api.label(), args);
                self.status = if fallback {
                    format!(
                        "Iniciando {} (Automático): {} sem shaders cozidos neste jogo.",
                        game.name,
                        game.api.label()
                    )
                } else {
                    format!("Iniciando {} ({}).", game.name, api.label())
                };
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            Err(err) => self.status = format!("Falha ao iniciar {}: {err}", game.name),
        }
    }

    fn uninstall_selected(&mut self) {
        if self.busy {
            return;
        }
        let Some(index) = self.selected else {
            self.status = "Selecione um jogo antes de remover.".into();
            return;
        };
        let game = self.games[index].clone();
        self.busy = true;
        self.status = format!("Restaurando arquivos de {}...", game.name);
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = install::uninstall(&game)
                .map(|_| game.name.clone())
                .map_err(|e| e);
            let _ = tx.send(Event::InstallFinished(result));
        });
    }

    /// Tira o jogo da biblioteca: restaura os arquivos do OptiScaler antes de
    /// esquecer o executável, apaga o que é nosso e salva a lista na hora.
    fn remove_game_at(&mut self, index: usize) {
        if self.busy {
            return;
        }
        let Some(game) = self.games.get(index).cloned() else {
            return;
        };
        if install::is_installed(&game) {
            let _ = install::uninstall(&game);
        }
        if install::is_patch_installed(&game) {
            let _ = install::uninstall_patch(&game);
        }
        store::remove_game_data(&game.id);
        self.games.remove(index);
        self.selected = None;
        self.renaming = None;
        self.rename_buffer.clear();
        self.status = format!("{} removido da biblioteca.", game.name);
        store::save_games(&self.games);
    }

    fn install_patch(&mut self) {
        if self.busy {
            return;
        }
        let Some(game) = self.selected.and_then(|index| self.games.get(index)).cloned() else {
            return;
        };
        self.busy = true;
        self.status = format!("Baixando OptiPatcher para {}...", game.name);
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<String, String> {
                let release = network::latest(ComponentKind::OptiPatcher)?;
                let asi = network::download(ComponentKind::OptiPatcher, &release)?;
                install::install_patch(&game, &asi)?;
                Ok(game.name.clone())
            })();
            let _ = tx.send(Event::PatchFinished(result));
        });
    }

    fn uninstall_patch(&mut self) {
        if self.busy {
            return;
        }
        let Some(game) = self.selected.and_then(|index| self.games.get(index)).cloned() else {
            return;
        };
        self.busy = true;
        self.status = format!("Removendo OptiPatcher de {}...", game.name);
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = install::uninstall_patch(&game).map(|_| game.name.clone());
            let _ = tx.send(Event::PatchFinished(result));
        });
    }

    /// Atualização silenciosa na abertura: consulta cada release e guarda o
    /// pacote mais recente no cache, sem botão e sem bloquear a interface.
    fn update_packages(&mut self) {
        self.status = "Atualizando pacotes...".into();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            for kind in [
                ComponentKind::OptiScaler,
                ComponentKind::Fakenvapi,
                ComponentKind::Nukem,
                ComponentKind::Fsr4,
                ComponentKind::OptiPatcher,
                ComponentKind::DlssEnabler,
            ] {
                let result = (|| -> Result<(String, PathBuf), String> {
                    let release = network::latest(kind)?;
                    // Só o OptiScaler precisa do DLL baixado. Os demais só são
                    // consultados para mostrar a versão mais recente.
                    let path = if kind == ComponentKind::OptiScaler {
                        network::download(kind, &release)?
                    } else {
                        PathBuf::new()
                    };
                    Ok((release.tag, path))
                })();
                match result {
                    Ok((tag, path)) => {
                        let _ = tx.send(Event::VersionFound(kind, tag, path));
                    }
                    Err(err) => {
                        let _ = tx.send(Event::Status(format!(
                            "{}: não atualizado ({err})",
                            kind.label()
                        )));
                    }
                }
            }
            let _ = tx.send(Event::Status("Pacotes atualizados.".into()));
        });
    }

    fn commit_rename(&mut self) {
        let Some(index) = self.renaming else { return };
        let name = self.rename_buffer.trim().to_string();
        if !name.is_empty() {
            if let Some(game) = self.games.get_mut(index) {
                game.name = name;
                store::save_games(&self.games);
            }
        }
        self.renaming = None;
        self.rename_buffer.clear();
    }

    fn set_api(&mut self, index: usize, mut api: GraphicsApi) {
        let Some(name) = self.games.get(index).map(|game| game.name.clone()) else {
            return;
        };
        // O proxy continua sempre dxgi.dll: o jogo escolhe o RHI sozinho no
        // modo Automático e a troca por d3d12.dll não funcionou na prática.
        if !install::api_supported(&self.games[index], api) {
            self.status = format!(
                "{}: {} sem shaders cozidos; usando Automático.",
                name,
                api.label()
            );
            api = GraphicsApi::Auto;
        }
        if let Some(game) = self.games.get_mut(index) {
            game.api = api;
        }
        store::save_games(&self.games);
    }

    fn open_selected_folder(&self) {
        if let Some(index) = self.selected {
            let dir = self.games[index].directory.clone();
            let _ = std::process::Command::new("explorer").arg(dir).spawn();
        }
    }

    fn visible_indices(&self) -> Vec<usize> {
        self.games
            .iter()
            .enumerate()
            .filter(|(_, game)| {
                !game.hidden && self.platform_filter.is_none_or(|p| game.platform == p)
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// Tudo que roda a cada quadro: dreno do canal e atualização do cache de
    /// pacotes na abertura.
    fn tarefas(&mut self, ctx: &egui::Context) {
        ctx.request_repaint_after(Duration::from_millis(150));
        if !self.drain_started {
            self.drain_started = true;
            for game in &self.games {
                let _ = install::restore_upstream_defaults(game);
                let _ = install::ensure_overlay_defaults(game);
            }
            self.update_packages();
        }
        self.drenar();
    }

    // ------------------------------------------------------------- textura

    /// Carrega um PNG/JPG do disco como textura, uma vez por caminho.
    fn textura(&mut self, ctx: &egui::Context, path: &Path) -> Option<TextureId> {
        let chave = path.display().to_string();
        if let Some(handle) = self.texturas.get(&chave) {
            return Some(handle.id());
        }
        let bytes = std::fs::read(path).ok()?;
        let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
        let (w, h) = img.dimensions();
        if w == 0 || h == 0 {
            return None;
        }
        let color =
            egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
        let handle = ctx.load_texture(chave.clone(), color, egui::TextureOptions::LINEAR);
        let id = handle.id();
        self.texturas.insert(chave, handle);
        Some(id)
    }

    // --------------------------------------------------------------- render

    fn botao_icone(
        &self,
        ui: &mut Ui,
        nome: &'static str,
        tam: f32,
        size: Vec2,
        borda: bool,
        habilitado: bool,
    ) -> Response {
        let sense = if habilitado {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, resp) = ui.allocate_exact_size(size, sense);
        let raio = (size.y * 0.5).round() as u8;
        if ui.is_rect_visible(rect) {
            if habilitado && resp.hovered() {
                ui.painter().rect_filled(rect, raio, tint(rotulo(), 0.12));
            }
            if borda {
                ui.painter().rect_stroke(
                    rect,
                    raio,
                    Stroke::new(1.0, rotulo_terciario()),
                    StrokeKind::Inside,
                );
            }
            let child = ui.new_child(
                UiBuilder::new()
                    .max_rect(rect)
                    .layout(Layout::centered_and_justified(Direction::LeftToRight)),
            );
            icones::pintar(&child, rect, nome, tam, rotulo());
        }
        if habilitado {
            resp.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            resp
        }
    }

    /// Trilho lateral no padrão WinBoot/ThermalStrike: 184 de largura, item de
    /// 40 com barra âmbar à esquerda, fundo pressionado no ativo, ícone de 16
    /// e rótulo 13 semibold, ambos centrados pelo centro visual da galley.
    fn rail(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.add_space(4.0);
        let largura = ui.available_width();
        for (indice, secao) in [Section::Jogos, Section::Configuracoes].into_iter().enumerate() {
            if indice > 0 {
                ui.add_space(4.0);
            }
            let ativo = self.section == secao;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(largura, 40.0), Sense::click());
            resp.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::Button,
                    ui.is_enabled(),
                    ativo,
                    secao.label(),
                )
            });
            if ui.is_rect_visible(rect) {
                let sobre = resp.hovered();
                if ativo {
                    ui.painter().rect_filled(rect, 10, tema::pressionado());
                } else if sobre {
                    ui.painter().rect_filled(rect, 10, tint(rotulo(), 0.09));
                }
                let barra = Rect::from_min_size(
                    egui::pos2(rect.left() + 10.0, rect.center().y - 9.0),
                    Vec2::new(3.0, 18.0),
                );
                ui.painter().rect_filled(
                    barra,
                    0,
                    if ativo {
                        azul()
                    } else if sobre {
                        rotulo_secundario()
                    } else {
                        separador()
                    },
                );
                let cor = if ativo || sobre {
                    rotulo()
                } else {
                    rotulo_secundario()
                };
                let alvo = Rect::from_min_size(
                    egui::pos2(rect.left() + 22.0, rect.center().y - 8.0),
                    Vec2::splat(16.0),
                );
                icones::pintar(ui, alvo, secao.icone(), 16.0, cor);
                let g = ui
                    .painter()
                    .layout_no_wrap(secao.label().to_owned(), semibold(13.0), cor);
                ui.painter().galley(
                    egui::pos2(
                        rect.left() + 46.0,
                        rect.center().y - componentes::centro_visual(&g),
                    ),
                    g,
                    cor,
                );
            }
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                self.section = secao;
            }
        }
    }

    fn content(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let area = ui.max_rect();
        let interno = Rect::from_min_max(
            egui::pos2(area.left() + 28.0, area.top() + 22.0),
            egui::pos2(area.right() - 28.0, area.bottom() - 20.0),
        );
        let header = Rect::from_min_size(interno.min, Vec2::new(interno.width(), 36.0));
        let rodape = Rect::from_min_size(
            egui::pos2(interno.left(), interno.bottom() - 18.0),
            Vec2::new(interno.width(), 18.0),
        );
        let corpo = Rect::from_min_max(
            egui::pos2(interno.left(), header.bottom() + 12.0),
            egui::pos2(interno.right(), rodape.top() - 10.0),
        );

        let titulo = if self.section == Section::Jogos {
            self.selected
                .and_then(|index| self.games.get(index))
                .map(|game| game.name.clone())
                .unwrap_or_else(|| "Jogos".to_string())
        } else {
            self.section.label().to_string()
        };

        ui.scope_builder(UiBuilder::new().max_rect(header), |ui| {
            let galeria = ui
                .painter()
                .layout_no_wrap(titulo.clone(), display(22.0), rotulo());
            ui.painter().galley(
                egui::pos2(
                    header.left(),
                    header.center().y - componentes::centro_visual(&galeria),
                ),
                galeria,
                rotulo(),
            );
            let botoes = Rect::from_min_max(
                egui::pos2(header.right() - 100.0, header.top()),
                header.max,
            );
            ui.scope_builder(UiBuilder::new().max_rect(botoes), |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self
                        .botao_icone(ui, "steam", 15.0, Vec2::new(34.0, 32.0), true, !self.busy)
                        .on_hover_text("Escanear Steam")
                        .clicked()
                    {
                        self.scan();
                    }
                    if self
                        .botao_icone(ui, "plus", 16.0, Vec2::new(34.0, 32.0), true, !self.busy)
                        .on_hover_text("Adicionar jogo")
                        .clicked()
                    {
                        self.add_game();
                    }
                });
            });
        });

        ui.scope_builder(UiBuilder::new().max_rect(corpo), |ui| match self.section {
            Section::Jogos => {
                if let Some(index) = self.selected {
                    self.detalhe(ui, ctx, index);
                } else {
                    self.grade(ui, ctx);
                }
            }
            Section::Configuracoes => self.ajustes(ui),
        });

        ui.scope_builder(UiBuilder::new().max_rect(rodape), |ui| {
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(
                    Label::new(
                        RichText::new(self.status.clone())
                            .font(regular(12.0))
                            .color(rotulo_secundario()),
                    )
                    .truncate()
                    .selectable(false),
                );
            });
        });
    }

    fn grade(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let indices = self.visible_indices();
        if indices.is_empty() {
            componentes::vazio(ui, "Nenhum jogo encontrado", "use Escanear ou adicione um jogo");
            return;
        }
        ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(16.0, 16.0);
                    for index in indices {
                        if self.card_jogo(ui, ctx, index) {
                            self.selected = Some(index);
                        }
                    }
                });
            });
    }

    /// Card da grade; devolve true quando o clique selecionou o jogo.
    fn card_jogo(&mut self, ui: &mut Ui, ctx: &egui::Context, index: usize) -> bool {
        let game = self.games[index].clone();
        let mut selecionar = false;
        ui.allocate_ui_with_layout(
            Vec2::new(178.0, 276.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                ui.set_min_width(178.0);
                ui.set_max_width(178.0);

                let (capa_rect, resp) =
                    ui.allocate_exact_size(Vec2::new(178.0, 250.0), Sense::click());
                if ui.is_rect_visible(capa_rect) {
                    let painter = ui.painter_at(capa_rect);
                    let cover = game
                        .cover
                        .as_ref()
                        .filter(|path| path.is_file())
                        .and_then(|path| store::rounded_cover(path, &game.id, 356, 500, 24.0))
                        .or_else(|| game.cover.clone().filter(|path| path.is_file()));
                    let textura = cover
                        .as_deref()
                        .and_then(|path| self.textura(ctx, path));
                    match textura {
                        Some(id) => {
                            painter.image(id, capa_rect, uv(), Color32::WHITE);
                        }
                        None => {
                            painter.rect_filled(capa_rect, 12, elevado());
                            painter.text(
                                capa_rect.center(),
                                Align2::CENTER_CENTER,
                                "Sem Capa",
                                regular(13.0),
                                rotulo_secundario(),
                            );
                        }
                    }

                    if install::is_installed(&game) {
                        let glifo = painter.layout_no_wrap(
                            "Aplicado".into(),
                            bold(11.0),
                            Color32::WHITE,
                        );
                        let largura = (glifo.size().x + 16.0).ceil();
                        let selo_rect = Rect::from_min_size(
                            egui::pos2(capa_rect.right() - 8.0 - largura, capa_rect.top() + 8.0),
                            Vec2::new(largura, 22.0),
                        );
                        painter.rect_filled(selo_rect, 7, tema::verde());
                        painter.galley(
                            egui::pos2(
                                selo_rect.center().x - glifo.size().x / 2.0,
                                selo_rect.center().y - componentes::centro_visual(&glifo),
                            ),
                            glifo,
                            Color32::WHITE,
                        );
                    }
                }

                // Botão de play sobre a capa: inicia o jogo e recolhe a janela.
                let play_rect = Rect::from_min_size(
                    egui::pos2(capa_rect.right() - 38.0, capa_rect.bottom() - 38.0),
                    Vec2::splat(30.0),
                );
                let play = ui.interact(play_rect, Id::new(("play", index)), Sense::click());
                if ui.is_rect_visible(capa_rect) {
                    let painter = ui.painter_at(capa_rect);
                    let bg = if play.hovered() {
                        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x26)
                    } else {
                        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x12)
                    };
                    painter.rect_filled(play_rect, 9, bg);
                    if let Some(glass) = game
                        .cover
                        .as_ref()
                        .filter(|path| path.is_file())
                        .and_then(|path| store::play_glass(path, &game.id))
                    {
                        if let Some(id) = self.textura(ctx, &glass) {
                            painter.image(id, play_rect, uv(), Color32::WHITE);
                        }
                    }
                    let child = ui.new_child(
                        UiBuilder::new()
                            .max_rect(play_rect)
                            .layout(Layout::centered_and_justified(Direction::LeftToRight)),
                    );
                    if game.platform == Platform::Steam {
                        icones::pintar(&child, play_rect, "steam", 15.0, rotulo());
                    } else {
                        icones::pintar(&child, play_rect, "play", 14.0, rotulo());
                    }
                }
                if play.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    self.run_game_at(index, ctx);
                } else if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    selecionar = true;
                }

                ui.add_space(7.0);
                tema::nome_card(ui, game.name.clone());
            },
        );
        selecionar
    }

    fn detalhe(&mut self, ui: &mut Ui, ctx: &egui::Context, index: usize) {
        let game = self.games[index].clone();
        let installed = install::is_installed(&game);
        let patch_installed = install::is_patch_installed(&game);

        ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 16.0;
                ui.set_min_width(ui.available_width());

                // Voltar: só o chevron, como o botão de voltar do WinBoot.
                if self
                    .botao_icone(ui, "chevron-left", 16.0, Vec2::new(32.0, 32.0), true, true)
                    .on_hover_text("Voltar (Esc)")
                    .clicked()
                {
                    self.selected = None;
                    return;
                }

                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 20.0;

                    // Capa de 240x320 com raio 12 (pré-recortada pelo store).
                    let (capa_rect, _) =
                        ui.allocate_exact_size(Vec2::new(240.0, 320.0), Sense::hover());
                    if ui.is_rect_visible(capa_rect) {
                        let painter = ui.painter_at(capa_rect);
                        painter.rect_filled(capa_rect, 12, elevado());
                        let arquivo = match &game.cover {
                            Some(path) if path.is_file() => Some(
                                store::rounded_cover(path, &game.id, 480, 640, 24.0)
                                    .unwrap_or_else(|| path.clone()),
                            ),
                            _ => None,
                        };
                        match arquivo.and_then(|p| self.textura(ctx, &p)) {
                            Some(id) => {
                                painter.image(id, capa_rect, uv(), Color32::WHITE);
                            }
                            None => {
                                painter.text(
                                    capa_rect.center(),
                                    Align2::CENTER_CENTER,
                                    "Sem Capa",
                                    regular(13.0),
                                    rotulo_secundario(),
                                );
                            }
                        }
                    }

                    // Infos: nome (ou campo de renomeação) e leituras do jogo.
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        if self.renaming == Some(index) {
                            let mut buffer = std::mem::take(&mut self.rename_buffer);
                            let mut perdeu_foco = false;
                            egui::Frame::new()
                                .fill(tema::superficie())
                                .stroke(Stroke::new(1.0, tema::borda()))
                                .corner_radius(8)
                                .inner_margin(Margin::symmetric(10, 5))
                                .show(ui, |ui| {
                                    let resp = ui.add(
                                        egui::TextEdit::singleline(&mut buffer)
                                            .font(tema::regular(15.0))
                                            .text_color(rotulo())
                                            .desired_width(260.0),
                                    );
                                    if self.focar_rename {
                                        resp.request_focus();
                                        self.focar_rename = false;
                                    }
                                    perdeu_foco = resp.lost_focus();
                                });
                            self.rename_buffer = buffer;
                            let esc = ui.input(|i| i.key_pressed(Key::Escape));
                            let enter = ui.input(|i| i.key_pressed(Key::Enter));
                            if esc {
                                self.renaming = None;
                                self.rename_buffer.clear();
                            } else if enter || perdeu_foco {
                                self.commit_rename();
                            }
                        } else {
                            let gauge = ui
                                .painter()
                                .layout_no_wrap(game.name.clone(), semibold(17.0), rotulo());
                            let size = Vec2::new(gauge.size().x.max(1.0), 22.0);
                            let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
                            if ui.is_rect_visible(rect) {
                                let cor = if resp.hovered() { azul() } else { rotulo() };
                                let g = ui.painter().layout_no_wrap(
                                    game.name.clone(),
                                    semibold(17.0),
                                    cor,
                                );
                                ui.painter().galley(
                                    egui::pos2(
                                        rect.left(),
                                        rect.center().y - componentes::centro_visual(&g),
                                    ),
                                    g,
                                    cor,
                                );
                            }
                            if resp
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.renaming = Some(index);
                                self.rename_buffer = self.games[index].name.clone();
                                self.focar_rename = true;
                            }
                        }

                        tema::corpo(ui, format!("Plataforma: {}", game.platform.label()));
                        tema::corpo(ui, format!("Injeção: {}", game.injection.dll()));
                        tema::corpo(ui, format!("Upscaler: {}", game.upscaler.label()));
                        tema::corpo(ui, format!("Qualidade: {}", game.quality.label()));
                        tema::corpo(ui, format!("Backups: {}", install::backup_count(&game)));

                        if game.detected.is_empty() {
                            tema::nota(ui, "Nenhuma tecnologia detectada.");
                        } else {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                for tech in &game.detected {
                                    selo(ui, tech.name.clone(), rotulo_secundario());
                                }
                            });
                        }
                    });
                });

                // API gráfica.
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 7.0;
                    tema::nota(ui, "API gráfica");
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(7.0, 7.0);
                        for api in GraphicsApi::ALL {
                            let tipo = if game.api == api {
                                TipoBotao::Primario
                            } else {
                                TipoBotao::Secundario
                            };
                            if botao_pequeno(ui, api.label(), tipo, true).clicked() {
                                self.set_api(index, api);
                            }
                        }
                    });
                });

                // Ações do jogo.
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(10.0, 10.0);
                    if botao(
                        ui,
                        if installed {
                            "Reinstalar"
                        } else {
                            "Instalar OptiScaler"
                        },
                        TipoBotao::Primario,
                        !self.busy,
                    )
                    .clicked()
                    {
                        self.install_selected();
                    }
                    if installed
                        && botao(
                            ui,
                            "Remover OptiScaler",
                            TipoBotao::Destrutivo,
                            !self.busy,
                        )
                        .clicked()
                    {
                        self.uninstall_selected();
                    }
                    let (texto_patch, tipo_patch) = if patch_installed {
                        ("Remover OptiPatcher", TipoBotao::Destrutivo)
                    } else {
                        ("Instalar OptiPatcher", TipoBotao::Secundario)
                    };
                    if botao(ui, texto_patch, tipo_patch, !self.busy).clicked() {
                        if patch_installed {
                            self.uninstall_patch();
                        } else {
                            self.install_patch();
                        }
                    }
                    if botao(ui, "Rodar jogo", TipoBotao::Secundario, true).clicked() {
                        self.run_game();
                    }
                    if botao(ui, "Trocar capa", TipoBotao::Secundario, true).clicked() {
                        self.set_cover();
                    }
                    if botao(
                        ui,
                        "Remover jogo",
                        TipoBotao::Destrutivo,
                        !self.busy,
                    )
                    .clicked()
                    {
                        self.remove_game_at(index);
                    }

                    // Botão redondo de 38 px que abre a pasta do jogo.
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::click());
                    if ui.is_rect_visible(rect) {
                        let bg = if resp.hovered() {
                            tint(rotulo(), 0.18)
                        } else {
                            tema::pressionado()
                        };
                        ui.painter().rect_filled(rect, 19, bg);
                        let child = ui.new_child(
                            UiBuilder::new()
                                .max_rect(rect)
                                .layout(Layout::centered_and_justified(Direction::LeftToRight)),
                        );
                        icones::pintar(&child, rect, "folder", 16.0, rotulo());
                    }
                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        self.open_selected_folder();
                    }
                });
            });
    }

    fn ajustes(&mut self, ui: &mut Ui) {
        ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 12.0;
                ui.set_min_width(ui.available_width());

                tema::cabecalho(ui, "Componentes");
                componentes::grupo().show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    ui.set_min_width(ui.available_width());
                    let kinds = [
                        ComponentKind::OptiScaler,
                        ComponentKind::Fakenvapi,
                        ComponentKind::Nukem,
                        ComponentKind::Fsr4,
                        ComponentKind::OptiPatcher,
                        ComponentKind::DlssEnabler,
                    ];
                    for (position, kind) in kinds.iter().enumerate() {
                        if position > 0 {
                            componentes::separador(ui, 16.0);
                        }
                        let version = self
                            .versions
                            .iter()
                            .find(|(k, _)| k == kind)
                            .map(|(_, v)| v.clone())
                            .unwrap_or_else(|| "não consultado".into());
                        let color = if version == "não consultado" {
                            rotulo_terciario()
                        } else {
                            rotulo()
                        };
                        let (rect, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 40.0),
                            Sense::hover(),
                        );
                        if ui.is_rect_visible(rect) {
                            let p = ui.painter();
                            let g = p.layout_no_wrap(
                                kind.label().to_owned(),
                                regular(15.0),
                                rotulo(),
                            );
                            p.with_clip_rect(rect).galley(
                                egui::pos2(
                                    rect.left() + 16.0,
                                    rect.center().y - componentes::centro_visual(&g),
                                ),
                                g,
                                rotulo(),
                            );
                            componentes::selo_em(
                                ui,
                                rect.right() - 16.0,
                                rect.center().y,
                                version,
                                color,
                            );
                        }
                    }
                });

                tema::cabecalho(ui, "Ajustes");
                componentes::grupo().show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    ui.set_min_width(ui.available_width());
                    let rows: [(&str, bool, u8); 3] = [
                        ("Mostrar versões beta", self.config.show_beta, 0),
                        ("Mostrar versões nightly", self.config.show_nightly, 1),
                        ("Escanear Steam ao abrir", self.config.scan_steam, 2),
                    ];
                    let mut alternar: Option<u8> = None;
                    for (position, (label, value, qual)) in rows.into_iter().enumerate() {
                        if position > 0 {
                            componentes::separador(ui, 16.0);
                        }
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 40.0),
                            Sense::click(),
                        );
                        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                        if ui.is_rect_visible(rect) {
                            if resp.hovered() {
                                ui.painter().rect_filled(
                                    rect.shrink2(Vec2::new(4.0, 1.0)),
                                    8,
                                    tint(rotulo(), 0.08),
                                );
                            }
                            let g =
                                ui.painter()
                                    .layout_no_wrap(label.to_owned(), regular(15.0), rotulo());
                            ui.painter().galley(
                                egui::pos2(
                                    rect.left() + 16.0,
                                    rect.center().y - componentes::centro_visual(&g),
                                ),
                                g,
                                rotulo(),
                            );
                            let caixa = Rect::from_min_size(
                                egui::pos2(rect.right() - 16.0 - 20.0, rect.center().y - 10.0),
                                Vec2::splat(20.0),
                            );
                            componentes::caixa_em(ui, caixa, value);
                        }
                        if resp.clicked() {
                            alternar = Some(qual);
                        }
                    }
                    if let Some(qual) = alternar {
                        match qual {
                            0 => self.config.show_beta = !self.config.show_beta,
                            1 => self.config.show_nightly = !self.config.show_nightly,
                            _ => self.config.scan_steam = !self.config.scan_steam,
                        }
                        store::save_config(&self.config);
                    }
                });

                tema::nota(
                    ui,
                    format!(
                        "Cache: {} MB · dados em {}",
                        store::cache_size() / (1024 * 1024),
                        store::data_dir().display()
                    ),
                );
            });
    }
}

impl eframe::App for OptiApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if backdrop::active() {
            [0.0; 4]
        } else {
            tema::opaco().to_normalized_gamma_f32()
        }
    }

    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        backdrop::apply_frame(frame, true);
        self.tarefas(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let area = ui.max_rect();

        // Esc global: sai de Configurações ou limpa a seleção do jogo.
        if self.renaming.is_none() && ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.section == Section::Configuracoes {
                self.section = Section::Jogos;
            } else if self.selected.is_some() {
                self.selected = None;
            }
        }

        let trilho = Rect::from_min_size(area.min, Vec2::new(184.0, area.height()));
        ui.scope_builder(
            UiBuilder::new().max_rect(trilho.shrink2(Vec2::new(16.0, 16.0))),
            |ui| self.rail(ui),
        );
        let conteudo = Rect::from_min_max(egui::pos2(trilho.right(), area.top()), area.max);
        ui.scope_builder(UiBuilder::new().max_rect(conteudo), |ui| {
            self.content(ui, &ctx)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{launch_api, merge_games};
    use crate::model::{Game, GraphicsApi, Platform};
    use std::path::PathBuf;

    #[test]
    fn vulkan_without_shaders_falls_back_to_auto() {
        let dir = std::env::temp_dir().join("optiscaler-launch-api-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut game = Game::new("gpu".into(), dir.join("gpu.exe"), Platform::Manual);
        game.api = GraphicsApi::Vulkan;

        let (api, fallback) = launch_api(&game);
        assert_eq!(api, GraphicsApi::Auto);
        assert!(fallback);

        std::fs::create_dir_all(dir.join("Engine/EngineContent/Shaders")).unwrap();
        std::fs::write(
            dir.join("Engine/EngineContent/Shaders/COOKED_VULKAN_SM5.bin"),
            b"shader",
        )
        .unwrap();
        let (api, fallback) = launch_api(&game);
        assert_eq!(api, GraphicsApi::Vulkan);
        assert!(!fallback);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_keeps_manually_added_games() {
        let manual = Game::new(
            "Manual".into(),
            PathBuf::from(r"C:\ jogos\manual.exe"),
            Platform::Manual,
        );
        let found = Game::new(
            "Steam".into(),
            PathBuf::from(r"C:\ steam\steam.exe"),
            Platform::Steam,
        );
        let merged = merge_games(vec![manual.clone()], vec![found.clone()]);
        assert_eq!(merged.len(), 2);
        assert!(merged.iter().any(|g| g.executable == manual.executable));
        assert!(merged.iter().any(|g| g.executable == found.executable));
    }
}
