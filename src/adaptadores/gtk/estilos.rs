//! Tema del editor en CSS nativo de GTK4 y colores para el lienzo Cairo.

use gtk4::gdk::Display;
use gtk4::prelude::*;
use gtk4::{CssProvider, Settings, STYLE_PROVIDER_PRIORITY_APPLICATION};

/// Variantes oficiales del tema Codely disponibles sin costo extra de memoria.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VarianteDeTemaCodely {
    Codely,
    CodelyDark,
    CodelyBlue,
}

impl VarianteDeTemaCodely {
    pub fn etiqueta(self) -> &'static str {
        match self {
            VarianteDeTemaCodely::Codely => "Codely",
            VarianteDeTemaCodely::CodelyDark => "Codely Dark",
            VarianteDeTemaCodely::CodelyBlue => "Codely Blue",
        }
    }

    pub fn siguiente(self) -> Self {
        match self {
            VarianteDeTemaCodely::Codely => VarianteDeTemaCodely::CodelyDark,
            VarianteDeTemaCodely::CodelyDark => VarianteDeTemaCodely::CodelyBlue,
            VarianteDeTemaCodely::CodelyBlue => VarianteDeTemaCodely::Codely,
        }
    }

    /// Colores principales `(darker_grey, dark_grey, bg, bg0, bg1, bg2, bg3)` para CSS y Cairo.
    pub fn paleta_superficies(self) -> (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str) {
        match self {
            VarianteDeTemaCodely::Codely => (
                "#0c111a", "#111823", "#141d29", "#192331", "#202d3e", "#304055", "#40556c",
            ),
            VarianteDeTemaCodely::CodelyDark => (
                "#0d0d0d", "#141414", "#1e1e1e", "#202020", "#262626", "#303030", "#404040",
            ),
            VarianteDeTemaCodely::CodelyBlue => (
                "#121a1d", "#172126", "#1e2832", "#222d35", "#2a363e", "#33434f", "#384956",
            ),
        }
    }

    /// Fondo RGB `(exterior, lienzo, cuadricula, borde)` para el renderizador Cairo.
    pub fn colores_cairo(self) -> ((f64, f64, f64), (f64, f64, f64), (f64, f64, f64), (f64, f64, f64)) {
        match self {
            VarianteDeTemaCodely::Codely => (
                (0.046, 0.068, 0.104), // #111823
                (0.087, 0.125, 0.177), // #141d29
                (0.14, 0.19, 0.25), // #2c2d35
                (0.224, 0.231, 0.306), // #40556c
            ),
            VarianteDeTemaCodely::CodelyDark => (
                (0.078, 0.078, 0.078), // #141414
                (0.118, 0.118, 0.118), // #1e1e1e
                (0.165, 0.165, 0.165), // #2a2a2a
                (0.251, 0.251, 0.251), // #404040
            ),
            VarianteDeTemaCodely::CodelyBlue => (
                (0.090, 0.129, 0.149), // #172126
                (0.118, 0.157, 0.196), // #1e2832
                (0.165, 0.212, 0.243), // #2a363e
                (0.220, 0.286, 0.337), // #384956
            ),
        }
    }
}

/// Controlador liviano del proveedor CSS para permitir alternar variantes de Codely sin fugas.
pub struct GestorDeTema {
    proveedor: CssProvider,
    variante_actual: VarianteDeTemaCodely,
}

impl GestorDeTema {
    pub fn instalar(variante: VarianteDeTemaCodely) -> Self {
        if let Some(ajustes) = Settings::default() {
            ajustes.set_gtk_application_prefer_dark_theme(true);
            ajustes.set_gtk_font_name(Some("Sans 10"));
        }

        let proveedor = CssProvider::new();
        proveedor.load_from_string(&generar_css_codely(variante));

        if let Some(pantalla) = Display::default() {
            gtk4::style_context_add_provider_for_display(
                &pantalla,
                &proveedor,
                STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }

        Self {
            proveedor,
            variante_actual: variante,
        }
    }

    pub fn variante(&self) -> VarianteDeTemaCodely {
        self.variante_actual
    }

    pub fn cambiar_a(&mut self, variante: VarianteDeTemaCodely) {
        self.variante_actual = variante;
        self.proveedor.load_from_string(&generar_css_codely(variante));
    }
}

fn generar_css_codely(variante: VarianteDeTemaCodely) -> String {
    let (darker, dark, bg, bg0, bg1, bg2, bg3) = variante.paleta_superficies();
    format!(
        r#"
window {{
  font-family: "Inter", "Segoe UI", "DejaVu Sans", sans-serif;
  font-size: 13px;
}}

window,
window.background {{
  background-color: {bg};
  color: #e7edf6;
}}

/* --- Barra superior estilo IntelliJ IDEA New UI --- */
.barra-superior {{
  background-color: {dark};
  border-bottom: 1px solid {darker};
  padding: 5px 10px;
}}

.grupo-toolbar, .run-widget {{
  padding: 3px 0;
}}

button.boton-riel {{
  min-height: 22px;
  margin: 6px 2px;
  padding: 3px 12px;
  background-color: transparent;
  border: 1px solid {bg2};
  color: #a6b7ca;
  font-size: 12px;
}}

button.boton-riel.activo {{
  color: #79dfc4;
  background-color: rgba(69,202,176,0.10);
  border-color: rgba(69,202,176,0.25);
}}

button.boton-riel:hover {{
  background-color: {bg2};
}}

/* --- Encabezados de Tool Window (Paleta, Inspector, Problemas) --- */
.panel-toolwindow {{
  background-color: {bg0};
}}

.cabecera-toolwindow {{
  background-color: {dark};
  border-bottom: 1px solid {bg1};
  padding: 5px 10px;
  min-height: 28px;
}}

.titulo-toolwindow {{
  color: #e7edf6;
  font-weight: 700;
  font-size: 12px;
  letter-spacing: 0.3px;
}}

.subtitulo-toolwindow {{
  color: #a6b7ca;
  font-size: 11px;
}}

.titulo-seccion {{
  color: #63d4bf;
  font-weight: 700;
  font-size: 11.5px;
  margin-top: 8px;
  margin-bottom: 3px;
  letter-spacing: 0.4px;
}}

/* --- Barra de pestañas estilo IntelliJ EditorTabs --- */
.barra-pestanas {{
  background-color: {dark};
  border-bottom: 1px solid {bg1};
  padding: 0 8px;
}}

button.pestana-editor {{
  background-color: transparent;
  border: none;
  border-bottom: 2px solid transparent;
  border-radius: 0;
  padding: 9px 18px;
  color: #a6b7ca;
  font-weight: 500;
}}

button.pestana-editor:hover {{
  background-color: {bg0};
  color: #e7edf6;
}}

button.pestana-editor.activa {{
  background-color: {bg0};
  color: #79dfc4;
  font-weight: 700;
  border-bottom: 2px solid #63d4bf;
}}

/* --- Barra de migas de pan / contexto del lienzo --- */
.barra-migas {{
  background-color: {bg0};
  border-bottom: 1px solid {bg1};
  padding: 4px 10px;
}}

.texto-migas {{
  color: #a6b7ca;
  font-size: 11.5px;
}}

/* --- Botones generales, Run / Debug / Stop --- */
button {{
  background-image: none;
  background-color: {bg1};
  color: #e7edf6;
  border: 1px solid {bg2};
  border-radius: 6px;
  padding: 4px 10px;
  box-shadow: none;
}}

button:focus-visible {{
  outline: 2px solid #63e4c5;
  outline-offset: -2px;
}}

button:hover {{
  background-color: {bg2};
  border-color: {bg3};
}}

button:active {{
  background-color: {bg3};
}}

button:disabled {{
  opacity: 0.54;
}}

button.accion-ejecutar {{
  background-color: #63e4c5;
  border-color: #63e4c5;
  padding: 5px 16px;
  color: #092921;
  font-weight: 700;
}}

button.accion-ejecutar:hover {{
  background-color: #99f1dc;
}}

button.accion-depurar {{
  background-color: {bg1};
  border-color: {bg2};
  color: #e7edf6;
  font-weight: 600;
}}

button.accion-depurar:hover {{
  background-color: rgba(250, 189, 47, 0.24);
}}

button.accion-detener {{
  background-color: {bg1};
  border-color: {bg2};
  color: #ff807e;
}}

button.accion-detener:hover {{
  background-color: rgba(251, 73, 52, 0.26);
}}

button.accion-primaria {{
  background-color: rgba(69, 202, 176, 0.18);
  border-color: #63d4bf;
  color: #e7edf6;
  font-weight: 700;
}}

button.accion-primaria:hover {{
  background-color: rgba(69, 202, 176, 0.30);
}}

button.destructive-action {{
  background-color: rgba(204, 36, 29, 0.20);
  border-color: #cc241d;
  color: #ff807e;
}}

button.destructive-action:hover {{
  background-color: rgba(204, 36, 29, 0.35);
}}

.inspector {{ padding: 6px 10px 10px; }}

button.objeto {{
  background-color: {bg};
  border: 1px solid transparent;
  padding: 5px 10px;
}}

button.objeto:hover {{
  background-color: {bg2};
  border-color: #63d4bf;
}}

.tipo-objeto {{
  font-size: 11px;
  color: #a6b7ca;
}}

button.pieza-paleta {{
  background-color: {bg};
  border: 1px solid {bg1};
  border-left: 3px solid #63d4bf;
  border-radius: 5px;
  padding: 3px 10px;
  margin-bottom: 3px;
  color: #e7edf6;
}}

button.pieza-paleta:hover {{
  background-color: {bg2};
  border-color: {bg3};
  border-left-color: #63e4c5;
}}

button.pieza-parado {{ border-left-color: #ff807e; }}
button.pieza-plano {{ border-left-color: #fe8019; }}
button.pieza-colgado {{ border-left-color: #ffca80; }}
button.pieza-npc {{ border-left-color: #ffca80; }}
button.pieza-inicio {{ border-left-color: #63e4c5; }}
button.pieza-punto {{ border-left-color: #eb64b9; }}
button.pieza-zona {{ border-left-color: #458588; }}
button.pieza-salida {{ border-left-color: #a96bc0; }}
button.pieza-telon {{ border-left-color: #63d4bf; }}
button.pieza-piso {{ border-left-color: #79dfc4; }}

/* --- Entradas, listas y editores de código --- */
entry,
spinbutton,
dropdown > button {{
  background-color: {bg};
  color: #e7edf6;
  border: 1px solid {bg2};
  border-radius: 5px;
  padding: 3px 7px;
  caret-color: #63e4c5;
}}

entry:focus-within,
spinbutton:focus-within {{
  border-color: #63d4bf;
}}

textview,
textview text {{
  background-color: {bg};
  color: #e7edf6;
  caret-color: #63e4c5;
  font-family: "JetBrains Mono", "DejaVu Sans Mono", monospace;
  font-size: 12.5px;
}}

.consola-texto,
.consola-texto text {{
  background-color: {dark};
  color: #e7edf6;
  font-size: 12px;
}}

.numeracion {{
  background-color: {dark};
  border-right: 1px solid {bg2};
}}

list {{
  background-color: {bg};
  color: #e7edf6;
  border: 1px solid {bg1};
  border-radius: 5px;
}}

list row {{
  padding: 7px 10px;
}}

list row:selected {{
  background-color: rgba(69,202,176,0.15);
  color: #79dfc4;
}}

paned > separator {{
  background-color: {darker};
  min-width: 2px;
  min-height: 2px;
}}

scrollbar slider {{
  background-color: {bg2};
  border-radius: 4px;
  min-width: 6px;
  min-height: 6px;
}}

scrollbar slider:hover {{
  background-color: {bg3};
}}

/* --- Barra de estado inferior estilo IntelliJ (con indicador de RAM) --- */
.barra-estado {{
  background-color: {dark};
  border-top: 1px solid {darker};
  padding: 3px 10px;
  min-height: 24px;
}}

.texto-estado {{
  color: #a6b7ca;
  font-size: 11.5px;
}}

.insignia-ram {{
  background-color: {bg1};
  border: 1px solid {bg2};
  border-radius: 4px;
  padding: 1px 8px;
  color: #79dfc4;
  font-size: 11.5px;
  font-weight: 600;
}}

.insignia-ok {{
  color: #63e4c5;
  font-weight: 600;
  font-size: 11.5px;
}}

.insignia-error {{
  color: #ff807e;
  font-weight: 700;
  font-size: 11.5px;
}}

.insignia-advertencia {{
  color: #ffca80;
  font-weight: 600;
  font-size: 11.5px;
}}

button.boton-estado {{
  background-color: transparent;
  border: 1px solid transparent;
  padding: 1px 7px;
  font-size: 11.5px;
  color: #a6b7ca;
  border-radius: 4px;
}}

button.boton-estado:hover {{
  background-color: {bg1};
  color: #e7edf6;
}}

/* --- Pantalla de Bienvenida estilo IntelliJ IDEA Welcome Screen --- */
.bienvenida-sidebar {{
  background-color: {dark};
  border-right: 1px solid {darker};
  padding: 20px 14px;
}}

.bienvenida-contenido {{
  background-color: {bg};
  padding: 30px 36px;
}}

.portada {{
  border-radius: 14px;
}}

.titulo-portada {{
  color: #f4f9ff;
  font-size: 32px;
  font-weight: 800;
}}

.titulo-bienvenida {{
  color: #e7edf6;
  font-weight: 700;
  font-size: 16px;
}}

.titulo-pagina-bienvenida {{
  color: #e7edf6;
  font-weight: 700;
  font-size: 22px;
}}

.subtitulo-bienvenida {{
  color: #a6b7ca;
  font-size: 12px;
}}

button.nav-bienvenida {{
  background-color: transparent;
  border: 1px solid transparent;
  border-radius: 7px;
  padding: 8px 12px;
  color: #a6b7ca;
  font-weight: 600;
}}

button.nav-bienvenida:hover {{
  background-color: {bg1};
  color: #e7edf6;
}}

button.nav-bienvenida.activa {{
  background-color: rgba(69,202,176,0.12);
  border-color: transparent;
  color: #79dfc4;
}}

.tarjeta-proyecto {{
  background-color: {bg0};
  border: 1px solid {bg1};
  border-radius: 8px;
  padding: 16px 18px;
}}

.tarjeta-proyecto:hover {{
  background-color: {bg1};
  border-color: #63d4bf;
}}

.avatar-proyecto {{
  background-color: {bg2};
  border: 1px solid rgba(69,202,176,0.32);
  color: #63e4c5;
  font-weight: 700;
  font-size: 14px;
  border-radius: 8px;
  min-width: 40px;
  min-height: 40px;
}}

.titulo-proyecto-tarjeta {{
  color: #e7edf6;
  font-weight: 700;
  font-size: 13.5px;
}}

.ruta-proyecto {{
  color: #a6b7ca;
  font-size: 11.5px;
}}

.banner-destino {{
  background-color: {bg0};
  border: 1px solid {bg2};
  border-left: 3px solid #63d4bf;
  border-radius: 6px;
  padding: 8px 12px;
  color: #79dfc4;
  font-size: 12px;
}}

.banner-error {{
  background-color: rgba(204, 36, 29, 0.16);
  border: 1px solid #ff807e;
  border-radius: 6px;
  padding: 8px 12px;
  color: #ff807e;
  font-size: 12px;
}}

/* --- Explorador Visual de Assets estilo Godot --- */
flowboxchild {{
  padding: 2px;
  border-radius: 6px;
}}

flowboxchild:selected {{
  background-color: transparent;
}}

.tarjeta-asset {{
  background-color: {bg0};
  border: 1px solid {bg1};
  border-radius: 7px;
  padding: 6px;
}}

.tarjeta-asset:hover {{
  background-color: {bg1};
  border-color: #63d4bf;
}}

.tarjeta-asset-activa {{
  background-color: {bg2};
  border: 1.5px solid #63e4c5;
  border-radius: 7px;
  padding: 6px;
}}

.etiqueta-clave-asset {{
  color: #e7edf6;
  font-size: 11px;
  font-weight: 600;
}}

.insignia-tipo-asset {{
  color: #a6b7ca;
  font-size: 10px;
}}

button.pildora-filtro {{
  background-color: {bg0};
  border: 1px solid {bg1};
  border-radius: 14px;
  padding: 3px 10px;
  font-size: 11.5px;
  color: #a6b7ca;
}}

button.pildora-filtro:hover {{
  background-color: {bg1};
  color: #e7edf6;
}}

button.pildora-filtro.activa {{
  background-color: rgba(69, 202, 176, 0.22);
  border-color: #63d4bf;
  color: #e7edf6;
  font-weight: 700;
}}

.panel-detalle-asset {{
  background-color: {bg0};
  border-top: 1px solid {bg1};
  padding: 10px 12px;
}}
"#
    )
}

/// Tres planos superpuestos. Cairo los dibuja a la escala de cada pantalla.
pub fn emblema(lado: i32) -> gtk4::DrawingArea {
    let area = gtk4::DrawingArea::new();
    area.set_content_width(lado);
    area.set_content_height(lado);
    area.set_valign(gtk4::Align::Center);
    area.set_draw_func(|_, cr, ancho, alto| {
        cr.scale(ancho as f64 / 32.0, alto as f64 / 32.0);
        for (y, r, g, b) in [(22.,0.24,0.42,0.74), (16.,0.16,0.68,0.68), (10.,0.43,0.94,0.78)] {
            cr.set_source_rgb(r,g,b);
            cr.move_to(1.,y);
            cr.line_to(16.,y-8.);
            cr.line_to(31.,y);
            cr.line_to(16.,y+8.);
            cr.close_path();
            let _ = cr.fill();
        }
    });
    area
}
