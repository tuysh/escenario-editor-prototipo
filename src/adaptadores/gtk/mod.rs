//! Adaptador de entrada visual en GTK4 (compatible con Linux, Windows y macOS).

pub mod bienvenida;
pub mod editor_contenido;
pub mod editor_minijuegos;
pub mod estilos;
pub mod explorador_assets;
pub mod inspector;
pub mod lienzo;
mod lineas;
mod objetos;
mod paginador;
mod portada;
pub mod panel_assets;
pub mod selectores;
pub mod svg_cairo;
pub mod ventana;

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::Application;

use crate::aplicacion::controlador::ControladorDelIde;

/// Arranca el bucle gráfico de GTK4 conectando el `ControladorDelIde` ya ensamblado.
pub fn ejecutar_aplicacion_gtk(controlador: ControladorDelIde) -> i32 {
    let app = Application::builder()
        .application_id("org.pardalis.EscenarioEditor")
        .build();

    let controlador_compartido = Rc::new(RefCell::new(controlador));

    app.connect_activate(move |aplicacion| {
        ventana::construir_y_mostrar_ventana(aplicacion, Rc::clone(&controlador_compartido));
    });

    // Pasamos argumentos vacíos a GTK porque ya interpretamos los del CLI en `main.rs`.
    app.run_with_args::<&str>(&[]).into()
}
