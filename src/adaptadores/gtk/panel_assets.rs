//! Pestaña "Assets y Publicación": lista las claves de `assets.json`, regenera manifiestos
//! en Rust puro, configura la ruta del motor local y empaqueta el juego para publicar.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{
    Box as GtkBox, Button, CheckButton, Entry, Label, Orientation, ScrolledWindow, TextView,
};

use crate::aplicacion::controlador::ControladorDelIde;
use crate::aplicacion::empaquetar::OpcionesDeEmpaquetado;
use crate::dominio::assets::EntradaDeAsset;

pub struct VistaDeAssetsYPublicacion {
    pub contenedor: GtkBox,
    vista_assets: TextView,
    entrada_motor: Entry,
    entrada_salida: Entry,
    vista_reporte: TextView,
}

impl VistaDeAssetsYPublicacion {
    pub fn nueva(
        controlador: Rc<RefCell<ControladorDelIde>>,
        al_cambiar: Rc<dyn Fn()>,
    ) -> Rc<Self> {
        let contenedor = GtkBox::new(Orientation::Horizontal, 10);
        contenedor.set_margin_top(8);
        contenedor.set_margin_bottom(8);
        contenedor.set_margin_start(8);
        contenedor.set_margin_end(8);

        // Columna izquierda: manifiesto de assets del nivel activo.
        let panel_assets = GtkBox::new(Orientation::Vertical, 0);
        panel_assets.set_hexpand(true);
        panel_assets.set_vexpand(true);

        let barra_assets = GtkBox::new(Orientation::Horizontal, 6);
        barra_assets.add_css_class("barra-migas");
        let tit_assets = Label::new(Some("assets.json  —  manifiesto del nivel"));
        tit_assets.add_css_class("texto-migas");
        tit_assets.set_hexpand(true);
        tit_assets.set_halign(gtk4::Align::Start);
        let boton_regenerar = Button::with_label("↻ Regenerar assets.json");
        boton_regenerar.add_css_class("accion-primaria");
        barra_assets.append(&tit_assets);
        barra_assets.append(&boton_regenerar);
        panel_assets.append(&barra_assets);

        let vista_assets = TextView::new();
        vista_assets.set_editable(false);
        vista_assets.set_monospace(true);
        vista_assets.set_left_margin(12);
        vista_assets.set_right_margin(12);
        vista_assets.set_top_margin(10);
        vista_assets.set_bottom_margin(10);
        let scroll_assets = ScrolledWindow::new();
        scroll_assets.set_hexpand(true);
        scroll_assets.set_vexpand(true);
        scroll_assets.set_child(Some(&vista_assets));
        panel_assets.append(&scroll_assets);

        // Columna derecha: motor local y empaquetado para publicar.
        let panel_pub = GtkBox::new(Orientation::Vertical, 8);
        panel_pub.set_width_request(390);
        panel_pub.add_css_class("panel-toolwindow");
        panel_pub.set_margin_top(6);
        panel_pub.set_margin_bottom(8);
        panel_pub.set_margin_start(8);
        panel_pub.set_margin_end(8);

        let tit_motor = Label::new(Some("MOTOR LOCAL (escenario-engine)"));
        tit_motor.add_css_class("titulo-seccion");
        tit_motor.set_halign(gtk4::Align::Start);
        panel_pub.append(&tit_motor);

        let entrada_motor = Entry::new();
        entrada_motor.set_placeholder_text(Some("/ruta/a/escenario-engine"));
        panel_pub.append(&entrada_motor);

        let boton_guardar_motor = Button::with_label("Guardar ruta del motor");
        boton_guardar_motor.add_css_class("accion-primaria");
        panel_pub.append(&boton_guardar_motor);

        let tit_emp = Label::new(Some("EMPAQUETAR PARA PUBLICAR"));
        tit_emp.add_css_class("titulo-seccion");
        tit_emp.set_halign(gtk4::Align::Start);
        panel_pub.append(&tit_emp);

        let lbl_salida = Label::new(Some("Carpeta de salida"));
        lbl_salida.set_halign(gtk4::Align::Start);
        panel_pub.append(&lbl_salida);

        let entrada_salida = Entry::new();
        entrada_salida.set_text("./publicacion");
        panel_pub.append(&entrada_salida);

        let check_bundle =
            CheckButton::with_label("Compilar bundle estático (dist/juego.js) si Bun está disponible");
        check_bundle.set_active(true);
        panel_pub.append(&check_bundle);

        let check_forzar =
            CheckButton::with_label("Exportar aunque existan errores de validación (modo prototipo)");
        panel_pub.append(&check_forzar);

        let boton_empaquetar = Button::with_label("📦 Empaquetar proyecto");
        boton_empaquetar.add_css_class("accion-ejecutar");
        panel_pub.append(&boton_empaquetar);

        let vista_reporte = TextView::new();
        vista_reporte.set_editable(false);
        vista_reporte.set_wrap_mode(gtk4::WrapMode::WordChar);
        vista_reporte.set_monospace(true);
        vista_reporte.add_css_class("consola-texto");
        vista_reporte.set_left_margin(8);
        vista_reporte.set_right_margin(8);
        vista_reporte.set_top_margin(6);
        vista_reporte.set_bottom_margin(6);
        let scroll_rep = ScrolledWindow::new();
        scroll_rep.set_vexpand(true);
        scroll_rep.set_child(Some(&vista_reporte));
        panel_pub.append(&scroll_rep);

        contenedor.append(&panel_assets);
        contenedor.append(&panel_pub);

        let vista = Rc::new(Self {
            contenedor,
            vista_assets,
            entrada_motor,
            entrada_salida,
            vista_reporte,
        });

        // Regenerar manifiestos assets.json.
        {
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            let notificar = Rc::clone(&al_cambiar);
            boton_regenerar.connect_clicked(move |_| {
                match ctrl.borrow_mut().regenerar_assets_nivel_activo() {
                    Ok(res) => {
                        let mut lineas = vec![format!(
                            "✓ Manifiestos actualizados: {} claves.",
                            res.manifiesto.entradas.len()
                        )];
                        for a in res.resumen_animaciones {
                            lineas.push(format!("• {a}"));
                        }
                        for adv in res.advertencias {
                            lineas.push(format!("⚠ {adv}"));
                        }
                        for err in res.errores {
                            lineas.push(format!("✗ {err}"));
                        }
                        v.vista_reporte.buffer().set_text(&lineas.join("\n"));
                        v.refrescar(&ctrl.borrow());
                        notificar();
                    }
                    Err(err) => v
                        .vista_reporte
                        .buffer()
                        .set_text(&format!("Error al regenerar assets: {err}")),
                }
            });
        }

        // Guardar ruta del motor local.
        {
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            boton_guardar_motor.connect_clicked(move |_| {
                let ruta = v.entrada_motor.text().trim().to_string();
                let mut c = ctrl.borrow_mut();
                c.establecer_ruta_motor_local(if ruta.is_empty() { None } else { Some(ruta) });
                let _ = c.guardar_todo();
                v.vista_reporte
                    .buffer()
                    .set_text("Ruta del motor local guardada en proyecto.escenario.json.");
            });
        }

        // Empaquetar para publicar.
        {
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            let notificar = Rc::clone(&al_cambiar);
            boton_empaquetar.connect_clicked(move |_| {
                let carpeta = v.entrada_salida.text().trim().to_string();
                if carpeta.is_empty() {
                    v.vista_reporte
                        .buffer()
                        .set_text("Indica una carpeta de salida para el paquete.");
                    return;
                }
                let opciones = OpcionesDeEmpaquetado {
                    carpeta_salida: carpeta,
                    intentar_compilar_bundle_estatico: check_bundle.is_active(),
                    ignorar_errores_de_validacion: check_forzar.is_active(),
                };
                match ctrl.borrow_mut().empaquetar_proyecto(&opciones) {
                    Ok(reporte) => {
                        let mut lineas = Vec::new();
                        if reporte.errores.is_empty() {
                            lineas.push(format!(
                                "✓ Empaquetado listo en: {}",
                                reporte.carpeta_salida
                            ));
                            lineas.push(format!(
                                "Archivos escritos: {} ({:.1} KB)",
                                reporte.archivos_copiados,
                                (reporte.bytes_totales as f64) / 1024.0
                            ));
                            lineas.push(format!(
                                "Bundle estático compilado: {}",
                                if reporte.bundle_estatico_generado { "Sí" } else { "No" }
                            ));
                        } else {
                            lineas.push("✗ Empaquetado cancelado por errores:".to_string());
                            for err in &reporte.errores {
                                lineas.push(err.clone());
                            }
                        }
                        for adv in &reporte.advertencias {
                            lineas.push(format!("⚠ {adv}"));
                        }
                        v.vista_reporte.buffer().set_text(&lineas.join("\n"));
                        notificar();
                    }
                    Err(err) => v
                        .vista_reporte
                        .buffer()
                        .set_text(&format!("Error al empaquetar: {err}")),
                }
            });
        }

        vista
    }

    pub fn refrescar(&self, controlador: &ControladorDelIde) {
        if let Some(proyecto) = controlador.proyecto() {
            self.entrada_motor.set_text(
                proyecto
                    .configuracion
                    .ruta_motor_local
                    .as_deref()
                    .unwrap_or(""),
            );
            if self.entrada_salida.text().trim().is_empty()
                || self.entrada_salida.text() == "./publicacion"
            {
                self.entrada_salida
                    .set_text(&format!("{}/publicacion", proyecto.raiz.trim_end_matches('/')));
            }
        }

        let Some(nivel) = controlador.nivel_activo() else {
            self.vista_assets.buffer().set_text("Sin nivel abierto.");
            return;
        };

        let mut lineas = Vec::new();
        for (clave, entrada) in &nivel.assets_combinados.entradas {
            let detalle = match entrada {
                EntradaDeAsset::Imagen {
                    archivo,
                    ancho,
                    alto,
                } => format!("[imagen]    {clave:<24} -> {archivo} ({ancho:.0}x{alto:.0})"),
                EntradaDeAsset::Animacion {
                    cuadros,
                    fps,
                    ancho,
                    alto,
                } => format!(
                    "[animacion] {clave:<24} -> {} cuadros @ {fps}fps ({ancho:.0}x{alto:.0})",
                    cuadros.len()
                ),
                EntradaDeAsset::Audio { archivo } => format!("[audio]     {clave:<24} -> {archivo}"),
                EntradaDeAsset::Video { archivo } => format!("[video]     {clave:<24} -> {archivo}"),
            };
            lineas.push(detalle);
        }
        if lineas.is_empty() {
            lineas.push("No hay assets cargados. Pulsa «Regenerar assets.json».".to_string());
        }
        self.vista_assets.buffer().set_text(&lineas.join("\n"));
    }
}
