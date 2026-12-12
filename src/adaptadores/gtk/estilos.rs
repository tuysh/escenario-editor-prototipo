//! Tema visual inspirado en Codely Theme (CodelyTV) para JetBrains IntelliJ IDEA New UI,
//! con JetBrains Mono como fuente predeterminada.
//!
//! No agrega dependencias ni imágenes: solo CSS nativo de GTK4 (~5 KB en memoria) y
//! ajustes globales de `gtk4::Settings` (modo oscuro y tipografía).

use gtk4::gdk::Display;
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
                "#0e0f11", "#191b1f", "#202124", "#232429", "#26282d", "#333541", "#393b4e",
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
                (0.098, 0.106, 0.122), // #191b1f
                (0.125, 0.129, 0.141), // #202124
                (0.173, 0.176, 0.208), // #2c2d35
                (0.224, 0.231, 0.306), // #393b4e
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
            ajustes.set_gtk_font_name(Some("JetBrains Mono 10"));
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
* {{
  font-family: "JetBrains Mono", "DejaVu Sans Mono", monospace;
  font-size: 12.5px;
}}

window,
window.background {{
  background-color: {bg};
  color: #ebdbb2;
}}

/* --- Barra superior estilo IntelliJ IDEA New UI --- */
.barra-superior {{
  background-color: {dark};
  border-bottom: 1px solid {darker};
  padding: 5px 10px;
}}

.marca-ide {{
  color: #3cff64;
  font-weight: 700;
  font-size: 13px;
  padding: 2px 8px;
  background-color: {bg1};
  border: 1px solid {bg3};
  border-radius: 6px;
}}

.grupo-toolbar {{
  background-color: {bg0};
  border: 1px solid {bg1};
  border-radius: 7px;
  padding: 2px 4px;
}}

.run-widget {{
  background-color: {bg0};
  border: 1px solid {bg2};
  border-radius: 7px;
  padding: 2px 6px;
}}

/* --- Rieles laterales (Tool Window Stripes de IntelliJ) --- */
.riel-herramientas {{
  background-color: {dark};
  padding: 6px 4px;
  border-right: 1px solid {darker};
}}

.riel-herramientas-der {{
  background-color: {dark};
  padding: 6px 4px;
  border-left: 1px solid {darker};
}}

button.boton-riel {{
  min-width: 32px;
  min-height: 32px;
  padding: 4px;
  border-radius: 6px;
  background-color: transparent;
  border: 1px solid transparent;
  color: #a89984;
  font-size: 14px;
}}

button.boton-riel:hover {{
  background-color: {bg2};
  color: #ebdbb2;
}}

button.boton-riel.activo {{
  background-color: {bg2};
  border-color: #83a598;
  color: #3cff64;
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
  color: #ebdbb2;
  font-weight: 700;
  font-size: 12px;
  letter-spacing: 0.3px;
}}

.subtitulo-toolwindow {{
  color: #a89984;
  font-size: 11px;
}}

.titulo-seccion {{
  color: #83a598;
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
  padding: 7px 14px;
  color: #a89984;
  font-weight: 500;
}}

button.pestana-editor:hover {{
  background-color: {bg0};
  color: #ebdbb2;
}}

button.pestana-editor.activa {{
  background-color: {bg};
  color: #ebdbb2;
  font-weight: 700;
  border-bottom: 2px solid #83a598;
}}

/* --- Barra de migas de pan / contexto del lienzo --- */
.barra-migas {{
  background-color: {bg0};
  border-bottom: 1px solid {bg1};
  padding: 4px 10px;
}}

.texto-migas {{
  color: #a89984;
  font-size: 11.5px;
}}

/* --- Botones generales, Run / Debug / Stop --- */
button {{
  background-image: none;
  background-color: {bg1};
  color: #ebdbb2;
  border: 1px solid {bg2};
  border-radius: 6px;
  padding: 4px 10px;
  box-shadow: none;
}}

button:hover {{
  background-color: {bg2};
  border-color: {bg3};
}}

button:active {{
  background-color: {bg3};
}}

button:disabled {{
  opacity: 0.45;
}}

button.accion-ejecutar {{
  background-color: rgba(60, 255, 100, 0.14);
  border-color: #3cff64;
  color: #3cff64;
  font-weight: 700;
}}

button.accion-ejecutar:hover {{
  background-color: rgba(60, 255, 100, 0.25);
}}

button.accion-depurar {{
  background-color: rgba(250, 189, 47, 0.14);
  border-color: #fabd2f;
  color: #fabd2f;
  font-weight: 600;
}}

button.accion-depurar:hover {{
  background-color: rgba(250, 189, 47, 0.24);
}}

button.accion-detener {{
  background-color: rgba(251, 73, 52, 0.14);
  border-color: #fb4934;
  color: #fb4934;
}}

button.accion-detener:hover {{
  background-color: rgba(251, 73, 52, 0.26);
}}

button.accion-primaria {{
  background-color: rgba(131, 165, 152, 0.18);
  border-color: #83a598;
  color: #ebdbb2;
  font-weight: 700;
}}

button.accion-primaria:hover {{
  background-color: rgba(131, 165, 152, 0.30);
}}

button.destructive-action {{
  background-color: rgba(204, 36, 29, 0.20);
  border-color: #cc241d;
  color: #fb4934;
}}

button.destructive-action:hover {{
  background-color: rgba(204, 36, 29, 0.35);
}}

button.pieza-paleta {{
  background-color: {bg};
  border: 1px solid {bg1};
  border-left: 3px solid #83a598;
  border-radius: 5px;
  padding: 5px 8px;
  margin-bottom: 3px;
  color: #ebdbb2;
}}

button.pieza-paleta:hover {{
  background-color: {bg2};
  border-color: {bg3};
  border-left-color: #3cff64;
}}

button.pieza-parado {{ border-left-color: #fb4934; }}
button.pieza-plano {{ border-left-color: #fe8019; }}
button.pieza-colgado {{ border-left-color: #fabd2f; }}
button.pieza-npc {{ border-left-color: #fabd2f; }}
button.pieza-inicio {{ border-left-color: #3cff64; }}
button.pieza-punto {{ border-left-color: #eb64b9; }}
button.pieza-zona {{ border-left-color: #458588; }}
button.pieza-salida {{ border-left-color: #a96bc0; }}
button.pieza-telon {{ border-left-color: #83a598; }}
button.pieza-piso {{ border-left-color: #8ec07c; }}

/* --- Entradas, listas y editores de código --- */
entry,
spinbutton,
dropdown > button {{
  background-color: {bg};
  color: #ebdbb2;
  border: 1px solid {bg2};
  border-radius: 5px;
  padding: 3px 7px;
  caret-color: #3cff64;
}}

entry:focus-within,
spinbutton:focus-within {{
  border-color: #83a598;
}}

textview,
textview text {{
  background-color: {bg};
  color: #ebdbb2;
  caret-color: #3cff64;
  font-family: "JetBrains Mono", "DejaVu Sans Mono", monospace;
  font-size: 12.5px;
}}

.consola-texto,
.consola-texto text {{
  background-color: {dark};
  color: #ebdbb2;
  font-size: 12px;
}}

listbox {{
  background-color: {bg};
  color: #ebdbb2;
  border: 1px solid {bg1};
  border-radius: 5px;
}}

listbox row:selected {{
  background-color: {bg2};
  color: #ebdbb2;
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
  color: #a89984;
  font-size: 11.5px;
}}

.insignia-ram {{
  background-color: {bg1};
  border: 1px solid {bg2};
  border-radius: 4px;
  padding: 1px 8px;
  color: #8ec07c;
  font-size: 11.5px;
  font-weight: 600;
}}

.insignia-ok {{
  color: #3cff64;
  font-weight: 600;
  font-size: 11.5px;
}}

.insignia-error {{
  color: #fb4934;
  font-weight: 700;
  font-size: 11.5px;
}}

.insignia-advertencia {{
  color: #fabd2f;
  font-weight: 600;
  font-size: 11.5px;
}}

button.boton-estado {{
  background-color: transparent;
  border: 1px solid transparent;
  padding: 1px 7px;
  font-size: 11.5px;
  color: #a89984;
  border-radius: 4px;
}}

button.boton-estado:hover {{
  background-color: {bg1};
  color: #ebdbb2;
}}

/* --- Pantalla de Bienvenida estilo IntelliJ IDEA Welcome Screen --- */
.bienvenida-sidebar {{
  background-color: {dark};
  border-right: 1px solid {darker};
  padding: 20px 14px;
}}

.bienvenida-contenido {{
  background-color: {bg};
  padding: 24px 32px;
}}

.emblema-grande {{
  background: linear-gradient(135deg, #458588, #3cff64);
  color: #0e0f11;
  font-weight: 800;
  font-size: 20px;
  border-radius: 10px;
  padding: 10px 14px;
}}

.titulo-bienvenida {{
  color: #ebdbb2;
  font-weight: 700;
  font-size: 16px;
}}

.titulo-pagina-bienvenida {{
  color: #ebdbb2;
  font-weight: 700;
  font-size: 18px;
}}

.subtitulo-bienvenida {{
  color: #a89984;
  font-size: 12px;
}}

button.nav-bienvenida {{
  background-color: transparent;
  border: 1px solid transparent;
  border-radius: 7px;
  padding: 8px 12px;
  color: #a89984;
  font-weight: 600;
}}

button.nav-bienvenida:hover {{
  background-color: {bg1};
  color: #ebdbb2;
}}

button.nav-bienvenida.activa {{
  background-color: {bg2};
  border-color: #83a598;
  color: #ebdbb2;
}}

.tarjeta-proyecto {{
  background-color: {bg0};
  border: 1px solid {bg1};
  border-radius: 8px;
  padding: 10px 14px;
}}

.tarjeta-proyecto:hover {{
  background-color: {bg1};
  border-color: #83a598;
}}

.avatar-proyecto {{
  background-color: {bg2};
  border: 1px solid #83a598;
  color: #3cff64;
  font-weight: 700;
  font-size: 14px;
  border-radius: 8px;
  min-width: 40px;
  min-height: 40px;
}}

.titulo-proyecto-tarjeta {{
  color: #ebdbb2;
  font-weight: 700;
  font-size: 13.5px;
}}

.ruta-proyecto {{
  color: #a89984;
  font-size: 11.5px;
}}

.banner-destino {{
  background-color: {bg0};
  border: 1px solid {bg2};
  border-left: 3px solid #83a598;
  border-radius: 6px;
  padding: 8px 12px;
  color: #8ec07c;
  font-size: 12px;
}}

.banner-error {{
  background-color: rgba(204, 36, 29, 0.16);
  border: 1px solid #fb4934;
  border-radius: 6px;
  padding: 8px 12px;
  color: #fb4934;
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
  border-color: #83a598;
}}

.tarjeta-asset-activa {{
  background-color: {bg2};
  border: 1.5px solid #3cff64;
  border-radius: 7px;
  padding: 6px;
}}

.etiqueta-clave-asset {{
  color: #ebdbb2;
  font-size: 11px;
  font-weight: 600;
}}

.insignia-tipo-asset {{
  color: #a89984;
  font-size: 10px;
}}

button.pildora-filtro {{
  background-color: {bg0};
  border: 1px solid {bg1};
  border-radius: 14px;
  padding: 3px 10px;
  font-size: 11.5px;
  color: #a89984;
}}

button.pildora-filtro:hover {{
  background-color: {bg1};
  color: #ebdbb2;
}}

button.pildora-filtro.activa {{
  background-color: rgba(131, 165, 152, 0.22);
  border-color: #83a598;
  color: #ebdbb2;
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
