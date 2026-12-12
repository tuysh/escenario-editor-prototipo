//! Estilos CSS livianos para la interfaz GTK4 del IDE.

use gtk4::gdk::Display;
use gtk4::{CssProvider, STYLE_PROVIDER_PRIORITY_APPLICATION};

const CSS_DEL_IDE: &str = r#"
.barra-superior {
  padding: 6px 10px;
  border-bottom: 1px solid alpha(@borders, 0.7);
}
.panel-lateral {
  padding: 8px;
  background-color: alpha(@window_bg_color, 0.95);
}
.titulo-seccion {
  font-weight: 700;
  font-size: 13px;
  margin-top: 6px;
  margin-bottom: 4px;
}
.pieza-paleta {
  padding: 6px 10px;
  margin-bottom: 4px;
  border-radius: 6px;
}
.editor-codigo {
  font-family: monospace;
  font-size: 13px;
}
.barra-estado {
  padding: 4px 10px;
  border-top: 1px solid alpha(@borders, 0.7);
  font-size: 12px;
}
.texto-error {
  color: #e05252;
  font-weight: 600;
}
.texto-ok {
  color: #2f9e44;
  font-weight: 600;
}
"#;

pub fn aplicar_estilos_css() {
    let proveedor = CssProvider::new();
    proveedor.load_from_string(CSS_DEL_IDE);
    if let Some(pantalla) = Display::default() {
        gtk4::style_context_add_provider_for_display(
            &pantalla,
            &proveedor,
            STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}
