// idioma: Rust 2021, arquivo: tema.rs, alvo: Windows 11 x64 / egui 0.36
//! Tokens no estilo da casa (ThermalStrike / WinBoot): carvão vulcânico, um
//! acento âmbar, superfícies preenchidas e véu translúcido sobre o acrílico
//! escuro.

use std::sync::Arc;

use egui::epaint::text::VariationCoords;
use egui::{
    Color32, FontData, FontDefinitions, FontFamily, FontId, FontTweak, Label, Response, RichText,
    Ui,
};

/// Fundo do cliente: zero alfa em toda a janela, o material aparece atrás.
pub fn fundo() -> Color32 {
    Color32::TRANSPARENT
}

/// Cor sólida da janela quando o material não está ativo.
pub fn opaco() -> Color32 {
    Color32::from_rgb(0x0C, 0x0B, 0x0A)
}

/// Moldura e trilho lateral: carvão vulcânico (#0c0b0a) com véu.
pub fn superficie() -> Color32 {
    Color32::from_rgba_unmultiplied(0x0C, 0x0B, 0x0A, 0xD9)
}

/// Cartões e linhas elevadas.
pub fn elevado() -> Color32 {
    Color32::from_rgba_unmultiplied(0x17, 0x15, 0x13, 0xE6)
}

/// Superfície preenchida de controles (botões, linhas, seleção).
pub fn pressionado() -> Color32 {
    Color32::from_rgb(0x24, 0x20, 0x1D)
}

pub fn rotulo() -> Color32 {
    Color32::from_rgb(0xF2, 0xED, 0xE9)
}

pub fn rotulo_secundario() -> Color32 {
    Color32::from_rgb(0xA6, 0x9B, 0x93)
}

pub fn rotulo_terciario() -> Color32 {
    Color32::from_rgb(0x76, 0x6C, 0x65)
}

pub fn separador() -> Color32 {
    Color32::from_rgb(0x33, 0x2E, 0x2A)
}

pub fn borda() -> Color32 {
    Color32::from_rgb(0x33, 0x2E, 0x2A)
}

/// Acento âmbar / ember: ação principal e ícones da operação.
pub fn azul() -> Color32 {
    Color32::from_rgb(0xFF, 0x6B, 0x2B)
}

/// Amarelo de potência, distinto do âmbar de ações.
pub fn laranja() -> Color32 {
    Color32::from_rgb(0xFF, 0xB8, 0x4A)
}

pub fn ciano() -> Color32 {
    Color32::from_rgb(0xE8, 0xA8, 0x60)
}

pub fn magenta() -> Color32 {
    Color32::from_rgb(0xFF, 0x3B, 0x5C)
}

pub fn vermelho() -> Color32 {
    magenta()
}

pub fn cinza() -> Color32 {
    rotulo_secundario()
}

/// Selo "Aplicado" dos cards.
pub fn verde() -> Color32 {
    Color32::from_rgb(0x7B, 0xD8, 0x8F)
}

/// Escuro do texto sobre o acento.
pub fn sobre_acento() -> Color32 {
    Color32::from_rgb(0x0C, 0x0B, 0x0A)
}

// ---------------------------------------------------------------- tipografia

/// Bahnschrift (variável, eixo `wght`) nas quatro famílias do app e Consolas
/// no mono. Sem o arquivo, cai em Segoe UI Variable ou na face embutida do egui.
pub fn instalar(ctx: &egui::Context) {
    egui_extras::install_image_loaders(ctx);

    let ler = |arquivo: &str| std::fs::read(format!(r"C:\Windows\Fonts\{arquivo}")).ok();
    let mut fonts = FontDefinitions::default();

    fn inserir(fonts: &mut FontDefinitions, chave: &str, data: FontData) {
        fonts.font_data.insert(chave.to_owned(), Arc::new(data));
        fonts
            .families
            .insert(FontFamily::Name(chave.into()), vec![chave.to_owned()]);
    }

    match ler("bahnschrift.ttf") {
        Some(bytes) => {
            for (chave, peso) in [
                ("os-regular", 400.0f32),
                ("os-semibold", 600.0),
                ("os-bold", 700.0),
                ("os-display", 700.0),
            ] {
                let data = FontData::from_owned(bytes.clone()).tweak(FontTweak {
                    coords: VariationCoords::new([("wght", peso)]),
                    ..Default::default()
                });
                inserir(&mut fonts, chave, data);
            }
            if let Some(default) = fonts.families.get_mut(&FontFamily::Proportional) {
                default.insert(0, "os-regular".to_owned());
            }
        }
        None => {
            match ler("SegUIVar.ttf") {
                Some(bytes) => {
                    for (chave, wght) in [
                        ("os-regular", 400.0f32),
                        ("os-semibold", 600.0),
                        ("os-bold", 700.0),
                        ("os-display", 700.0),
                    ] {
                        let data = FontData::from_owned(bytes.clone()).tweak(FontTweak {
                            coords: VariationCoords::new([("wght", wght), ("opsz", 12.0)]),
                            ..Default::default()
                        });
                        inserir(&mut fonts, chave, data);
                    }
                }
                None => {
                    for (chave, arquivo) in [
                        ("os-regular", "segoeui.ttf"),
                        ("os-semibold", "seguisb.ttf"),
                        ("os-bold", "segoeuib.ttf"),
                        ("os-display", "segoeuib.ttf"),
                    ] {
                        if let Some(bytes) = ler(arquivo) {
                            inserir(&mut fonts, chave, FontData::from_owned(bytes));
                        }
                    }
                }
            }
            if let Some(default) = fonts.families.get_mut(&FontFamily::Proportional) {
                default.insert(0, "os-regular".to_owned());
            }
        }
    }

    if let Some(bytes) = ler("consola.ttf") {
        inserir(&mut fonts, "os-mono", FontData::from_owned(bytes));
        if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
            mono.insert(0, "os-mono".to_owned());
        }
    }
    if let Some(bytes) = ler("consolab.ttf") {
        inserir(&mut fonts, "os-mono-bold", FontData::from_owned(bytes));
    }

    for chave in [
        "os-regular",
        "os-semibold",
        "os-bold",
        "os-display",
        "os-mono",
        "os-mono-bold",
    ] {
        fonts
            .families
            .entry(FontFamily::Name(chave.into()))
            .or_insert_with(|| vec!["Ubuntu-Light".to_owned()]);
    }

    ctx.set_fonts(fonts);

    // O estilo global não pinta painéis opacos: a superfície é transparente.
    let mut style = (*ctx.global_style()).clone();
    style.visuals.dark_mode = true;
    style.visuals.panel_fill = Color32::TRANSPARENT;
    style.visuals.window_fill = superficie();
    style.visuals.override_text_color = Some(rotulo());
    style.interaction.selectable_labels = false;
    ctx.set_global_style(style);
    ctx.options_mut(|options| options.reduce_texture_memory = true);
}

pub fn regular(tamanho: f32) -> FontId {
    FontId::new(tamanho, FontFamily::Name("os-regular".into()))
}

pub fn semibold(tamanho: f32) -> FontId {
    FontId::new(tamanho, FontFamily::Name("os-semibold".into()))
}

pub fn bold(tamanho: f32) -> FontId {
    FontId::new(tamanho, FontFamily::Name("os-bold".into()))
}

pub fn display(tamanho: f32) -> FontId {
    FontId::new(tamanho, FontFamily::Name("os-display".into()))
}

pub fn mono(tamanho: f32) -> FontId {
    FontId::new(tamanho, FontFamily::Name("os-mono".into()))
}

pub fn mono_bold(tamanho: f32) -> FontId {
    FontId::new(tamanho, FontFamily::Name("os-mono-bold".into()))
}

pub fn titulo_janela(ui: &mut Ui, texto: impl Into<String>) -> Response {
    ui.add(
        Label::new(
            RichText::new(texto.into())
                .font(display(22.0))
                .color(rotulo()),
        )
        .selectable(false),
    )
}

pub fn cabecalho(ui: &mut Ui, texto: impl Into<String>) -> Response {
    ui.add(
        Label::new(
            RichText::new(texto.into())
                .font(semibold(17.0))
                .color(rotulo()),
        )
        .selectable(false),
    )
}

pub fn corpo(ui: &mut Ui, texto: impl Into<String>) -> Response {
    ui.add(
        Label::new(
            RichText::new(texto.into())
                .font(regular(15.0))
                .color(rotulo()),
        )
        .selectable(false),
    )
}

pub fn nota(ui: &mut Ui, texto: impl Into<String>) -> Response {
    ui.add(
        Label::new(
            RichText::new(texto.into())
                .font(regular(13.0))
                .color(rotulo_secundario()),
        )
        .wrap()
        .selectable(false),
    )
}

/// Nome do jogo sob a capa, em negrito, truncado na largura do card.
pub fn nome_card(ui: &mut Ui, texto: impl Into<String>) -> Response {
    ui.add(
        Label::new(
            RichText::new(texto.into())
                .font(bold(14.0))
                .color(rotulo()),
        )
        .truncate()
        .selectable(false),
    )
}

pub fn legenda(ui: &mut Ui, texto: impl Into<String>) -> Response {
    ui.add(
        Label::new(
            RichText::new(texto.into())
                .font(semibold(12.0))
                .color(rotulo_secundario()),
        )
        .selectable(false),
    )
}

pub fn secao(ui: &mut Ui, texto: impl Into<String>) -> Response {
    ui.add(
        Label::new(
            RichText::new(texto.into().to_uppercase())
                .font(mono_bold(11.0))
                .color(rotulo_terciario()),
        )
        .selectable(false),
    )
}

pub fn numero(ui: &mut Ui, texto: impl Into<String>, tamanho: f32, cor: Color32) -> Response {
    ui.add(
        Label::new(
            RichText::new(texto.into())
                .font(display(tamanho))
                .color(cor),
        )
        .selectable(false),
    )
}
