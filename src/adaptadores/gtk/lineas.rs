//! Margen de código compartido por los editores de JSON y TypeScript.
use gtk4::{cairo, prelude::*, DrawingArea, ScrolledWindow, TextView, TextWindowType};

/// Solo consulta las líneas visibles. No copia ni divide el contenido del documento.
pub fn numerar(vista: &TextView, scroll: &ScrolledWindow) {
    let margen = DrawingArea::new();
    margen.set_content_width(48);
    margen.add_css_class("numeracion");
    vista.set_gutter(TextWindowType::Left, Some(&margen));
    let texto = vista.downgrade();
    margen.set_draw_func(move |_, cr, ancho, alto| {
        let Some(texto) = texto.upgrade() else { return };
        let y = texto.visible_rect().y();
        let (mut linea, _) = texto.line_at_y(y);
        let buffer = texto.buffer();
        let actual = buffer.iter_at_offset(buffer.cursor_position()).line();
        cr.select_font_face(
            "monospace",
            cairo::FontSlant::Normal,
            cairo::FontWeight::Normal,
        );
        cr.set_font_size(11.);
        loop {
            let (inicio, altura) = texto.line_yrange(&linea);
            if inicio - y >= alto {
                break;
            }
            if linea.line() == actual {
                cr.set_source_rgb(0.39, 0.89, 0.77);
            } else {
                cr.set_source_rgb(0.54, 0.63, 0.72);
            }
            let numero = (linea.line() + 1).to_string();
            if let Ok(medida) = cr.text_extents(&numero) {
                cr.move_to(
                    ancho as f64 - medida.x_advance() - 9.,
                    (inicio - y + altura / 2 + 4) as f64,
                );
                let _ = cr.show_text(&numero);
            }
            if !linea.forward_line() {
                break;
            }
        }
    });
    let numeros = margen.clone();
    scroll
        .vadjustment()
        .connect_value_changed(move |_| numeros.queue_draw());
    let numeros = margen.clone();
    vista
        .buffer()
        .connect_changed(move |_| numeros.queue_draw());
    vista
        .buffer()
        .connect_cursor_position_notify(move |_| margen.queue_draw());
}
