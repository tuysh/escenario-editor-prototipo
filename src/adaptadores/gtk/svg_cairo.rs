//! Renderizado vectorial ligero de SVGs en Cairo + caché acotada en RAM.
//!
//! Convierte las `EscenaSvg` de `dominio::svg_mini` directamente en llamadas Cairo
//! para dibujar miniaturas estilo Godot y sprites sobre el mapa sin guardar bitmaps en RAM.

use std::cell::RefCell;
use std::collections::BTreeMap;

use gtk4::cairo;
use gtk4::prelude::*;
use gtk4::DrawingArea;

use crate::dominio::assets::EntradaDeAsset;
use crate::dominio::svg_mini::{analizar_svg, ComandoDeCamino, EscenaSvg, EstiloSvg, FormaSvg};

const LIMITE_DE_CACHE_SVG: usize = 128;

/// Caché acotada de escenas vectoriales ya parseadas (`clave -> EscenaSvg`).
#[derive(Debug, Default)]
pub struct CacheDeEscenasSvg {
    entradas: RefCell<BTreeMap<String, Option<EscenaSvg>>>,
}

impl CacheDeEscenasSvg {
    pub fn nueva() -> Self {
        Self::default()
    }

    pub fn limpiar(&self) {
        self.entradas.borrow_mut().clear();
    }

    pub fn obtener_o_cargar<F>(&self, clave_cache: &str, cargador: F) -> Option<EscenaSvg>
    where
        F: FnOnce() -> Option<String>,
    {
        if let Some(existente) = self.entradas.borrow().get(clave_cache) {
            return existente.clone();
        }

        let escena = cargador().and_then(|txt| analizar_svg(&txt));
        let mut mapa = self.entradas.borrow_mut();
        if mapa.len() >= LIMITE_DE_CACHE_SVG {
            if let Some(primera_clave) = mapa.keys().next().cloned() {
                mapa.remove(&primera_clave);
            }
        }
        mapa.insert(clave_cache.to_string(), escena.clone());
        escena
    }
}

/// Dibuja una `EscenaSvg` escalada y centrada dentro de `(x, y, ancho, alto)`.
pub fn dibujar_escena_svg(
    cr: &cairo::Context,
    escena: &EscenaSvg,
    x: f64,
    y: f64,
    ancho: f64,
    alto: f64,
    voltear_horizontal: bool,
) {
    if escena.ancho <= 0.0 || escena.alto <= 0.0 || ancho <= 0.0 || alto <= 0.0 {
        return;
    }

    let escala_x = ancho / escena.ancho;
    let escala_y = alto / escena.alto;
    let escala = escala_x.min(escala_y);

    let ancho_real = escena.ancho * escala;
    let alto_real = escena.alto * escala;
    let offset_x = x + (ancho - ancho_real) * 0.5;
    let offset_y = y + (alto - alto_real) * 0.5;

    let _ = cr.save();
    if voltear_horizontal {
        cr.translate(offset_x + ancho_real, offset_y);
        cr.scale(-escala, escala);
    } else {
        cr.translate(offset_x, offset_y);
        cr.scale(escala, escala);
    }
    cr.translate(-escena.min_x, -escena.min_y);

    for elemento in &escena.elementos {
        trazar_forma_svg(cr, &elemento.forma);
        aplicar_pintado_svg(cr, &elemento.estilo);
    }

    let _ = cr.restore();
}

/// Dibuja una `EscenaSvg` llenando exactamente `(x, y, ancho, alto)` (ideal para suelo o telones).
pub fn dibujar_escena_svg_estirada(
    cr: &cairo::Context,
    escena: &EscenaSvg,
    x: f64,
    y: f64,
    ancho: f64,
    alto: f64,
) {
    if escena.ancho <= 0.0 || escena.alto <= 0.0 || ancho <= 0.0 || alto <= 0.0 {
        return;
    }

    let escala_x = ancho / escena.ancho;
    let escala_y = alto / escena.alto;

    let _ = cr.save();
    cr.translate(x, y);
    cr.scale(escala_x, escala_y);
    cr.translate(-escena.min_x, -escena.min_y);

    for elemento in &escena.elementos {
        trazar_forma_svg(cr, &elemento.forma);
        aplicar_pintado_svg(cr, &elemento.estilo);
    }

    let _ = cr.restore();
}

/// Crea un `DrawingArea` que muestra la miniatura vectorial de un asset (SVG, audio o video).
pub fn crear_miniatura_asset(
    entrada: EntradaDeAsset,
    svg_texto: Option<String>,
    tamano: i32,
) -> DrawingArea {
    let escena = svg_texto.as_deref().and_then(analizar_svg);
    let area = DrawingArea::new();
    area.set_content_width(tamano);
    area.set_content_height(tamano);

    area.set_draw_func(move |_area, cr, ancho, alto| {
        let w = ancho as f64;
        let h = alto as f64;
        dibujar_fondo_damero(cr, w, h);

        match &entrada {
            EntradaDeAsset::Imagen { .. } | EntradaDeAsset::Animacion { .. } => {
                if let Some(escena_svg) = &escena {
                    let margen = 6.0;
                    dibujar_escena_svg(
                        cr,
                        escena_svg,
                        margen,
                        margen,
                        (w - margen * 2.0).max(4.0),
                        (h - margen * 2.0).max(4.0),
                        false,
                    );
                } else {
                    dibujar_insignia_central(cr, w, h, "SVG", (0.514, 0.647, 0.596));
                }

                if let EntradaDeAsset::Animacion { cuadros, fps, .. } = &entrada {
                    dibujar_pildora_superior(
                        cr,
                        w,
                        &format!("{}f·{fps:.0}", cuadros.len()),
                        (0.235, 1.0, 0.392),
                    );
                }
            }
            EntradaDeAsset::Audio { .. } => {
                dibujar_ondas_audio(cr, w, h);
                dibujar_pildora_superior(cr, w, "AUDIO", (0.980, 0.741, 0.184));
            }
            EntradaDeAsset::Video { .. } => {
                dibujar_fotograma_video(cr, w, h);
                dibujar_pildora_superior(cr, w, "MP4", (0.663, 0.420, 0.753));
            }
        }
    });

    area
}

fn dibujar_fondo_damero(cr: &cairo::Context, w: f64, h: f64) {
    cr.set_source_rgb(0.11, 0.12, 0.14);
    cr.rectangle(0.0, 0.0, w, h);
    let _ = cr.fill();

    let cuadro = 12.0;
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.035);
    let mut fila = 0usize;
    let mut y = 0.0;
    while y < h {
        let mut col = 0usize;
        let mut x = 0.0;
        while x < w {
            if (fila + col) % 2 == 0 {
                cr.rectangle(x, y, cuadro, cuadro);
            }
            x += cuadro;
            col += 1;
        }
        y += cuadro;
        fila += 1;
    }
    let _ = cr.fill();
}

fn dibujar_pildora_superior(cr: &cairo::Context, w: f64, texto: &str, color: (f64, f64, f64)) {
    let ancho_pill = (texto.len() as f64 * 6.5 + 10.0).min(w - 6.0);
    cr.set_source_rgba(0.06, 0.07, 0.08, 0.88);
    cr.rectangle(w - ancho_pill - 3.0, 3.0, ancho_pill, 14.0);
    let _ = cr.fill();
    cr.set_source_rgb(color.0, color.1, color.2);
    cr.select_font_face(
        "JetBrains Mono",
        cairo::FontSlant::Normal,
        cairo::FontWeight::Bold,
    );
    cr.set_font_size(9.5);
    cr.move_to(w - ancho_pill + 1.0, 13.0);
    let _ = cr.show_text(texto);
}

fn dibujar_insignia_central(cr: &cairo::Context, w: f64, h: f64, texto: &str, color: (f64, f64, f64)) {
    cr.set_source_rgb(color.0, color.1, color.2);
    cr.select_font_face(
        "JetBrains Mono",
        cairo::FontSlant::Normal,
        cairo::FontWeight::Bold,
    );
    cr.set_font_size(14.0);
    cr.move_to(w * 0.5 - 16.0, h * 0.5 + 5.0);
    let _ = cr.show_text(texto);
}

fn dibujar_ondas_audio(cr: &cairo::Context, w: f64, h: f64) {
    let alturas = [0.28, 0.52, 0.78, 0.44, 0.68, 0.36, 0.56];
    let ancho_barra = 4.0;
    let espacio = 3.0;
    let total = alturas.len() as f64 * (ancho_barra + espacio) - espacio;
    let mut x = (w - total) * 0.5;
    let centro_y = h * 0.54;

    cr.set_source_rgb(0.980, 0.741, 0.184); // Codely yellow #fabd2f
    for factor in alturas {
        let alto_b = (h * 0.55) * factor;
        cr.rectangle(x, centro_y - alto_b * 0.5, ancho_barra, alto_b);
        x += ancho_barra + espacio;
    }
    let _ = cr.fill();
}

fn dibujar_fotograma_video(cr: &cairo::Context, w: f64, h: f64) {
    let m = (w.min(h) * 0.24).max(10.0);
    cr.set_source_rgb(0.663, 0.420, 0.753); // Codely purple #a96bc0
    cr.set_line_width(2.0);
    cr.rectangle(m, m, w - m * 2.0, h - m * 2.0);
    let _ = cr.stroke();

    // Triángulo de reproducción centrado.
    let cx = w * 0.5;
    let cy = h * 0.5;
    let r = (w.min(h) * 0.16).max(6.0);
    cr.move_to(cx - r * 0.5, cy - r * 0.8);
    cr.line_to(cx + r, cy);
    cr.line_to(cx - r * 0.5, cy + r * 0.8);
    cr.close_path();
    let _ = cr.fill();
}

fn trazar_forma_svg(cr: &cairo::Context, forma: &FormaSvg) {
    match forma {
        FormaSvg::Rectangulo {
            x,
            y,
            ancho,
            alto,
            rx,
        } => {
            if *rx <= 0.1 {
                cr.rectangle(*x, *y, *ancho, *alto);
            } else {
                let r = (*rx).min(ancho * 0.5).min(alto * 0.5);
                let pi = std::f64::consts::PI;
                cr.new_sub_path();
                cr.arc(x + ancho - r, y + r, r, -pi * 0.5, 0.0);
                cr.arc(x + ancho - r, y + alto - r, r, 0.0, pi * 0.5);
                cr.arc(x + r, y + alto - r, r, pi * 0.5, pi);
                cr.arc(x + r, y + r, r, pi, pi * 1.5);
                cr.close_path();
            }
        }
        FormaSvg::Circulo { cx, cy, r } => {
            cr.new_sub_path();
            cr.arc(*cx, *cy, *r, 0.0, std::f64::consts::TAU);
        }
        FormaSvg::Elipse { cx, cy, rx, ry } => {
            let _ = cr.save();
            cr.translate(*cx, *cy);
            cr.scale(*rx, *ry);
            cr.new_sub_path();
            cr.arc(0.0, 0.0, 1.0, 0.0, std::f64::consts::TAU);
            let _ = cr.restore();
        }
        FormaSvg::Linea { x1, y1, x2, y2 } => {
            cr.move_to(*x1, *y1);
            cr.line_to(*x2, *y2);
        }
        FormaSvg::Polilinea { puntos, cerrado } => {
            if let Some(primero) = puntos.first() {
                cr.move_to(primero.0, primero.1);
                for p in &puntos[1..] {
                    cr.line_to(p.0, p.1);
                }
                if *cerrado {
                    cr.close_path();
                }
            }
        }
        FormaSvg::Camino { comandos } => {
            let mut cur_x = 0.0;
            let mut cur_y = 0.0;
            for cmd in comandos {
                match *cmd {
                    ComandoDeCamino::MoverA(x, y) => {
                        cr.move_to(x, y);
                        cur_x = x;
                        cur_y = y;
                    }
                    ComandoDeCamino::LineaA(x, y) => {
                        cr.line_to(x, y);
                        cur_x = x;
                        cur_y = y;
                    }
                    ComandoDeCamino::CuadraticaA(qx, qy, x, y) => {
                        // Conversión exacta de Bézier cuadrática a cúbica para Cairo.
                        let c1x = cur_x + (2.0 / 3.0) * (qx - cur_x);
                        let c1y = cur_y + (2.0 / 3.0) * (qy - cur_y);
                        let c2x = x + (2.0 / 3.0) * (qx - x);
                        let c2y = y + (2.0 / 3.0) * (qy - y);
                        cr.curve_to(c1x, c1y, c2x, c2y, x, y);
                        cur_x = x;
                        cur_y = y;
                    }
                    ComandoDeCamino::CubicaA(c1x, c1y, c2x, c2y, x, y) => {
                        cr.curve_to(c1x, c1y, c2x, c2y, x, y);
                        cur_x = x;
                        cur_y = y;
                    }
                    ComandoDeCamino::Cerrar => {
                        cr.close_path();
                    }
                }
            }
        }
    }
}

fn aplicar_pintado_svg(cr: &cairo::Context, estilo: &EstiloSvg) {
    if let Some(relleno) = estilo.relleno {
        cr.set_source_rgba(
            relleno.r,
            relleno.g,
            relleno.b,
            relleno.a * estilo.opacidad,
        );
        if estilo.trazo.is_some() && estilo.grosor_trazo > 0.0 {
            let _ = cr.fill_preserve();
        } else {
            let _ = cr.fill();
            return;
        }
    }

    if let Some(trazo) = estilo.trazo {
        if estilo.grosor_trazo > 0.0 {
            cr.set_source_rgba(trazo.r, trazo.g, trazo.b, trazo.a * estilo.opacidad);
            cr.set_line_width(estilo.grosor_trazo);
            cr.set_line_cap(cairo::LineCap::Round);
            cr.set_line_join(cairo::LineJoin::Round);
            let _ = cr.stroke();
            return;
        }
    }

    cr.new_path();
}
