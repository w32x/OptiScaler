// idioma: Rust 2021, arquivo: icones.rs, alvo: Windows 11 x64 / egui 0.36
//! Ícones SVG embutidos (assets/icons, Lucide v0.469.0 e o glifo da Steam)
//! rasterizados pelo resvg via egui_extras na resolução física exata e
//! tingidos no painter: os arquivos são brancos puros e a cor vem do tint,
//! então o mesmo SVG serve para qualquer estado. Nada de glifo traçado.

use std::cell::RefCell;
use std::collections::HashMap;

use egui::{Color32, Context, Rect, SizeHint, TextureHandle, TextureOptions, Ui, Vec2};

fn svg(nome: &str) -> &'static str {
    match nome {
        "steam" => include_str!("../assets/icons/steam.svg"),
        "games" => include_str!("../assets/icons/games.svg"),
        "settings" => include_str!("../assets/icons/settings.svg"),
        "play" => include_str!("../assets/icons/play.svg"),
        "folder" => include_str!("../assets/icons/folder.svg"),
        "check" => include_str!("../assets/icons/check.svg"),
        "chevron-left" => include_str!("../assets/icons/chevron-left.svg"),
        "plus" => include_str!("../assets/icons/plus.svg"),
        _ => include_str!("../assets/icons/games.svg"),
    }
}

thread_local! {
    /// Texturas brancas por (nome, lado em pixels físicos). Vivem enquanto o
    /// contexto do egui viver; o pintor só tinge na hora de desenhar.
    static TEXTURAS: RefCell<HashMap<(String, u32), TextureHandle>> =
        RefCell::new(HashMap::new());
}

fn textura(ctx: &Context, nome: &str, px: u32) -> Option<TextureHandle> {
    let chave = (nome.to_owned(), px);
    if let Some(handle) = TEXTURAS.with(|cache| cache.borrow().get(&chave).cloned()) {
        return Some(handle);
    }
    let imagem = egui_extras::image::load_svg_bytes_with_size(
        svg(nome).as_bytes(),
        SizeHint::Size {
            width: px,
            height: px,
            maintain_aspect_ratio: true,
        },
        &Default::default(),
    )
    .ok()?;
    let handle = ctx.load_texture(
        format!("icone-{nome}-{px}"),
        imagem,
        TextureOptions::LINEAR,
    );
    TEXTURAS.with(|cache| cache.borrow_mut().insert(chave, handle.clone()));
    Some(handle)
}

/// Desenha o glifo centrado em `alvo`, com o lado dado por `tamanho` e a cor
/// `cor` (alpha incluso) aplicada como tint sobre o traço branco.
pub fn pintar(ui: &Ui, alvo: Rect, nome: &str, tamanho: f32, cor: Color32) {
    let ppp = ui.ctx().pixels_per_point();
    let lado = ((tamanho * ppp).ceil().max(1.0) as u32).clamp(16, 128);
    let px = lado.div_ceil(8) * 8;
    let Some(tex) = textura(ui.ctx(), nome, px) else {
        return;
    };
    let rect = Rect::from_center_size(alvo.center(), Vec2::splat(tamanho));
    ui.painter().image(
        tex.id(),
        rect,
        Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        cor,
    );
}

/// O check do Lucide centrado em `alvo`, no lado `tamanho`.
pub fn check(ui: &Ui, alvo: Rect, tamanho: f32, cor: Color32) {
    pintar(ui, alvo, "check", tamanho, cor);
}
