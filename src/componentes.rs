// idioma: Rust 2021, arquivo: componentes.rs, alvo: Windows 11 x64 / egui 0.36
//! Primitivos da mesma família do VOIDCLEANNER: cartão, grupo, linha, botão,
//! chip, selo, caixa de marcação e barra de progresso.

use egui::{
    Color32, CursorIcon, Frame, Margin, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::tema;

/// Aplica alfa a uma cor do sistema sem sair da paleta.
pub fn tint(cor: Color32, alfa: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        cor.r(),
        cor.g(),
        cor.b(),
        (alfa.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

/// Centro vertical do desenho real dos glifos dentro da galley. O layout do
/// egui reserva descendente e entrelinha abaixo do texto, então `size().y / 2`
/// deixa o texto alguns pixels acima do centro do controle; a caixa justa do
/// mesh (`mesh_bounds`) é a altura que o olho enxerga. Todo item de uma linha
/// (nome, selo, ícone, botão) centraliza por este eixo, nunca pelo `size()`.
pub fn centro_visual(galley: &egui::Galley) -> f32 {
    if galley.mesh_bounds.is_positive() {
        galley.mesh_bounds.center().y
    } else {
        galley.size().y / 2.0
    }
}

/// Posição para centralizar a galley no rect, usando o centro visual.
pub fn pos_texto_centrado(rect: Rect, galley: &egui::Galley) -> egui::Pos2 {
    egui::pos2(
        rect.center().x - galley.size().x / 2.0,
        rect.center().y - centro_visual(galley),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TipoBotao {
    Primario,
    Secundario,
    Destrutivo,
}

/// Cartão de superfície elevada, raio 16, padding 18.
pub fn cartao() -> Frame {
    Frame::new()
        .fill(tema::elevado())
        .corner_radius(16)
        .inner_margin(Margin::same(18))
}

/// Grupo de linhas: superfície translúcida, raio 14, borda de 1 px.
pub fn grupo() -> Frame {
    Frame::new()
        .fill(tema::superficie())
        .corner_radius(14)
        .stroke(Stroke::new(1.0, tint(tema::borda(), 0.55)))
}

/// Separador horizontal de 0.5 px com recuo à esquerda.
pub fn separador(ui: &mut Ui, recuo: f32) {
    let largura = (ui.available_width() - recuo).max(1.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(largura, 0.5), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(
            Rect::from_min_size(
                egui::pos2(rect.left() + recuo, rect.top()),
                Vec2::new(largura, 0.5),
            ),
            0,
            tema::separador(),
        );
    }
}

/// Pinta a caixa de marcação de 20 px dentro do retângulo dado.
pub fn caixa_em(ui: &Ui, rect: Rect, ligada: bool) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        6,
        if ligada {
            tema::azul()
        } else {
            tema::elevado()
        },
    );
    painter.rect_stroke(
        rect,
        6,
        Stroke::new(
            1.0,
            if ligada {
                tema::azul()
            } else {
                tema::borda()
            },
        ),
        StrokeKind::Inside,
    );
    if ligada {
        crate::icones::check(ui, rect, 13.0, tema::sobre_acento());
    }
}

/// Caixa de marcação de 20 px como widget.
pub fn caixa_marcacao(ui: &mut Ui, ligada: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
    caixa_em(ui, rect, ligada);
    resp
}

/// Selo arredondado de 20 px com a cor do sistema em 16% de alfa.
pub fn selo(ui: &mut Ui, texto: impl Into<String>, cor: Color32) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(texto.into(), tema::semibold(12.0), cor);
    let size = Vec2::new((galley.size().x + 16.0).ceil(), 20.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, 10, tint(cor, 0.16));
        let pos = pos_texto_centrado(rect, &galley);
        ui.painter().galley(pos, galley, cor);
    }
    resp
}

/// Selo de 20 px colado à direita de uma linha: `direita` é a borda direita,
/// `centro_y` o centro vertical da linha (o mesmo do nome à esquerda). O texto
/// usa o centro visual, então nome e selo sentam no mesmo eixo.
pub fn selo_em(
    ui: &Ui,
    direita: f32,
    centro_y: f32,
    texto: impl Into<String>,
    cor: Color32,
) -> Rect {
    let galley = ui
        .painter()
        .layout_no_wrap(texto.into(), tema::semibold(12.0), cor);
    let largura = (galley.size().x + 16.0).ceil();
    let rect = Rect::from_min_size(
        egui::pos2(direita - largura, centro_y - 10.0),
        Vec2::new(largura, 20.0),
    );
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, 10, tint(cor, 0.16));
        let pos = pos_texto_centrado(rect, &galley);
        ui.painter().galley(pos, galley, cor);
    }
    rect
}

/// Barra de progresso de 4 px com a fração preenchida na cor pedida.
pub fn barra_progresso(ui: &mut Ui, valor: f32, cor: Color32) {
    let largura = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(largura.max(1.0), 4.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    painter.rect_filled(rect, 2, tema::pressionado());
    let fracao = valor.clamp(0.0, 1.0);
    if fracao > 0.0 {
        let cheia = Rect::from_min_size(rect.min, Vec2::new(rect.width() * fracao, 4.0));
        painter.rect_filled(cheia, 2, cor);
    }
}

fn misturar(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(
        m(a.r(), b.r()),
        m(a.g(), b.g()),
        m(a.b(), b.b()),
        a.a(),
    )
}

fn estilo_pill(tipo: TipoBotao, habilitado: bool) -> (Color32, Color32, Color32) {
    match tipo {
        TipoBotao::Primario => {
            let fill = if habilitado {
                tema::azul()
            } else {
                tint(tema::azul(), 0.35)
            };
            let text = if habilitado {
                tema::sobre_acento()
            } else {
                tema::rotulo_terciario()
            };
            (fill, fill, text)
        }
        TipoBotao::Secundario => {
            let fill = if habilitado {
                tema::pressionado()
            } else {
                tema::elevado()
            };
            let text = if habilitado {
                tema::rotulo()
            } else {
                tema::rotulo_terciario()
            };
            (fill, fill, text)
        }
        TipoBotao::Destrutivo => {
            let fill = if habilitado {
                tema::vermelho()
            } else {
                tint(tema::vermelho(), 0.35)
            };
            let text = if habilitado {
                tema::sobre_acento()
            } else {
                tema::rotulo_terciario()
            };
            (fill, fill, text)
        }
    }
}

fn fill_estado(tipo: TipoBotao, fill: Color32, hover: bool, pressionado: bool) -> Color32 {
    if pressionado {
        match tipo {
            TipoBotao::Secundario => misturar(fill, tema::rotulo(), 0.22),
            _ => misturar(fill, Color32::BLACK, 0.16),
        }
    } else if hover {
        match tipo {
            TipoBotao::Secundario => misturar(fill, tema::rotulo(), 0.12),
            _ => misturar(fill, Color32::WHITE, 0.18),
        }
    } else {
        fill
    }
}
fn botao_base(
    ui: &mut Ui,
    texto: &str,
    tipo: TipoBotao,
    habilitado: bool,
    altura: f32,
    pad_h: f32,
) -> Response {
    let (fill, border, text) = estilo_pill(tipo, habilitado);
    let galley = ui
        .painter()
        .layout_no_wrap(texto.to_owned(), tema::semibold(13.0), text);
    let size = Vec2::new((galley.size().x + pad_h * 2.0).ceil(), altura);
    let sense = if habilitado {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    if ui.is_rect_visible(rect) {
        let raio = (altura * 0.5).round() as u8;
        let _ = border;
        let ativo = fill_estado(
            tipo,
            fill,
            habilitado && response.hovered(),
            habilitado && response.is_pointer_button_down_on(),
        );
        let bg = if habilitado { ativo } else { fill };
        let texto_cor = if habilitado { text } else { text };
        ui.painter().rect_filled(rect, raio, bg);
        ui.painter().rect_stroke(
            rect,
            raio,
            Stroke::new(1.0, bg),
            StrokeKind::Inside,
        );
        let galley = ui
            .painter()
            .layout_no_wrap(texto.to_owned(), tema::semibold(13.0), texto_cor);
        let pos = pos_texto_centrado(rect, &galley);
        ui.painter().galley(pos, galley, texto_cor);
    }
    if habilitado {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}

/// Pílula de 38 px: primário preenchido, secundário só contornado,
/// destrutivo com tinta vermelha.
pub fn botao(ui: &mut Ui, texto: &str, tipo: TipoBotao, habilitado: bool) -> Response {
    botao_base(ui, texto, tipo, habilitado, 38.0, 18.0)
}

/// Pílula compacta de 32 px para ações de linha e do topo.
pub fn botao_pequeno(ui: &mut Ui, texto: &str, tipo: TipoBotao, habilitado: bool) -> Response {
    botao_base(ui, texto, tipo, habilitado, 32.0, 13.0)
}

/// Estado vazio centralizado do painel de jogos.
pub fn vazio(ui: &mut Ui, titulo: &str, detalhe: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(48.0);
        tema::cabecalho(ui, titulo);
        ui.add_space(6.0);
        tema::nota(ui, detalhe);
        ui.add_space(48.0);
    });
}

/// Aviso de linha com marcador à esquerda (mantido da família do CEMO).
pub fn aviso(ui: &mut Ui, texto: impl Into<String>, cor: Color32) {
    let frame = Frame::new()
        .fill(tint(cor, 0.12))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(14, 10));
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (marca, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
            if ui.is_rect_visible(marca) {
                ui.painter().rect_filled(marca, 4, cor);
            }
            ui.add(
                egui::Label::new(
                    egui::RichText::new(texto.into())
                        .font(tema::regular(13.0))
                        .color(tema::rotulo()),
                )
                .wrap()
                .selectable(false),
            );
        });
    });
}
