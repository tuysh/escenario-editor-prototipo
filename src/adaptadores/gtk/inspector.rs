//! Panel derecho del Inspector de Propiedades para el elemento seleccionado del mapa.
//!
//! Se reconstruye solo cuando cambia la selección o se recarga el nivel, manteniendo baja
//! la cantidad de widgets GTK en memoria.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{Box as GtkBox, Button, DropDown, Entry, Label, Orientation, SpinButton, StringList};

use crate::aplicacion::controlador::ControladorDelIde;
use crate::dominio::mapa::{
    ClaseDeDecorado, DireccionDeMirada, FormaDeArea, ReferenciaDeElemento,
};

/// Reconstruye el contenido del contenedor del inspector según `elemento_seleccionado`.
pub fn refrescar_inspector(
    contenedor: &GtkBox,
    controlador: Rc<RefCell<ControladorDelIde>>,
    al_cambiar: Rc<dyn Fn()>,
) {
    limpiar_hijos(contenedor);

    let (referencia, mapa_clon, claves_assets) = {
        let ctrl = controlador.borrow();
        let Some(ref_sel) = ctrl.elemento_seleccionado() else {
            let ayuda = Label::new(Some(
                "Selecciona un elemento en mapa.tmj o arrastra una pieza desde Paleta para inspeccionar y editar sus propiedades.",
            ));
            ayuda.add_css_class("texto-migas");
            ayuda.set_wrap(true);
            ayuda.set_halign(gtk4::Align::Start);
            contenedor.append(&ayuda);
            return;
        };
        let Some(nivel) = ctrl.nivel_activo() else {
            return;
        };
        let claves: Vec<String> = nivel.assets_combinados.entradas.keys().cloned().collect();
        (ref_sel, nivel.mapa.clone(), claves)
    };

    match referencia {
        ReferenciaDeElemento::Decorado(id) => {
            if let Some(obj) = mapa_clon.decorado.iter().find(|o| o.id_objeto == id) {
                let entry_nombre = fila_texto(contenedor, "Nombre", &obj.nombre);
                let combo_clase = fila_desplegable(
                    contenedor,
                    "Clase",
                    &["parado", "plano", "colgado"],
                    match obj.clase {
                        ClaseDeDecorado::Parado => 0,
                        ClaseDeDecorado::Plano => 1,
                        ClaseDeDecorado::Colgado => 2,
                    },
                );
                let entry_asset = fila_texto(contenedor, "Asset (clave)", &obj.asset);
                if !claves_assets.is_empty() {
                    let pista = Label::new(Some(&format!(
                        "Assets disponibles: {}",
                        claves_assets.iter().take(6).cloned().collect::<Vec<_>>().join(", ")
                    )));
                    pista.set_wrap(true);
                    pista.set_halign(gtk4::Align::Start);
                    contenedor.append(&pista);
                }
                let entry_id = fila_texto(
                    contenedor,
                    "ID interactivo (opcional)",
                    obj.id_logico.as_deref().unwrap_or(""),
                );
                let spin_altura = fila_numero(
                    contenedor,
                    "Altura colgado (px)",
                    obj.altura_en_pixeles.unwrap_or(220.0),
                    0.0,
                    2000.0,
                );
                let entry_vis = fila_texto(
                    contenedor,
                    "visibleCuando (opcional)",
                    obj.visible_cuando.as_deref().unwrap_or(""),
                );
                let spin_x = fila_numero(contenedor, "X (px)", obj.rectangulo.x, -5000.0, 10000.0);
                let spin_y = fila_numero(contenedor, "Y (px)", obj.rectangulo.y, -5000.0, 10000.0);
                let spin_w = fila_numero(contenedor, "Ancho (px)", obj.rectangulo.ancho, 10.0, 10000.0);
                let spin_h = fila_numero(contenedor, "Alto (px)", obj.rectangulo.alto, 10.0, 10000.0);

                let boton_aplicar = Button::with_label("Aplicar cambios");
                boton_aplicar.add_css_class("accion-primaria");
                let ctrl = Rc::clone(&controlador);
                let notificar = Rc::clone(&al_cambiar);
                boton_aplicar.connect_clicked(move |_| {
                    let clase = match combo_clase.selected() {
                        1 => ClaseDeDecorado::Plano,
                        2 => ClaseDeDecorado::Colgado,
                        _ => ClaseDeDecorado::Parado,
                    };
                    {
                        let mut c = ctrl.borrow_mut();
                        c.registrar_punto_de_deshacer_del_mapa();
                        if let Some(nivel) = c.nivel_activo_mut() {
                            if let Some(o) = nivel.mapa.decorado.iter_mut().find(|o| o.id_objeto == id) {
                                o.nombre = entry_nombre.text().to_string();
                                o.clase = clase;
                                o.asset = entry_asset.text().trim().to_string();
                                let id_txt = entry_id.text().trim().to_string();
                                o.id_logico = if id_txt.is_empty() { None } else { Some(id_txt) };
                                o.altura_en_pixeles = if clase == ClaseDeDecorado::Colgado {
                                    Some(spin_altura.value())
                                } else {
                                    None
                                };
                                let vis_txt = entry_vis.text().trim().to_string();
                                o.visible_cuando = if vis_txt.is_empty() { None } else { Some(vis_txt) };
                                o.rectangulo.x = spin_x.value();
                                o.rectangulo.y = spin_y.value();
                                o.rectangulo.ancho = spin_w.value();
                                o.rectangulo.alto = spin_h.value();
                                nivel.modificado = true;
                            }
                        }
                        c.validar_nivel_activo();
                    }
                    notificar();
                });
                contenedor.append(&boton_aplicar);
            }
        }
        ReferenciaDeElemento::Npc(id) => {
            if let Some(npc) = mapa_clon.npcs.iter().find(|n| n.id_objeto == id) {
                let entry_nombre = fila_texto(contenedor, "Nombre", &npc.nombre);
                let entry_id = fila_texto(contenedor, "ID personaje (meta.personajes)", &npc.id_personaje);
                let combo_mira = fila_desplegable(
                    contenedor,
                    "Mira hacia",
                    &["derecha", "izquierda"],
                    if npc.mira == DireccionDeMirada::Derecha { 0 } else { 1 },
                );
                let entry_anima = fila_texto(
                    contenedor,
                    "Pose inicial (anima)",
                    npc.anima.as_deref().unwrap_or(""),
                );
                let spin_x = fila_numero(contenedor, "X (px)", npc.posicion.x, -5000.0, 10000.0);
                let spin_y = fila_numero(contenedor, "Y (px)", npc.posicion.y, -5000.0, 10000.0);

                let boton_aplicar = Button::with_label("Aplicar cambios");
                boton_aplicar.add_css_class("accion-primaria");
                let ctrl = Rc::clone(&controlador);
                let notificar = Rc::clone(&al_cambiar);
                boton_aplicar.connect_clicked(move |_| {
                    {
                        let mut c = ctrl.borrow_mut();
                        c.registrar_punto_de_deshacer_del_mapa();
                        if let Some(nivel) = c.nivel_activo_mut() {
                            if let Some(n) = nivel.mapa.npcs.iter_mut().find(|n| n.id_objeto == id) {
                                n.nombre = entry_nombre.text().to_string();
                                n.id_personaje = entry_id.text().trim().to_string();
                                n.mira = if combo_mira.selected() == 0 {
                                    DireccionDeMirada::Derecha
                                } else {
                                    DireccionDeMirada::Izquierda
                                };
                                let anima_txt = entry_anima.text().trim().to_string();
                                n.anima = if anima_txt.is_empty() { None } else { Some(anima_txt) };
                                n.posicion.x = spin_x.value();
                                n.posicion.y = spin_y.value();
                                nivel.modificado = true;
                            }
                        }
                        c.validar_nivel_activo();
                    }
                    notificar();
                });
                contenedor.append(&boton_aplicar);
            }
        }
        ReferenciaDeElemento::InicioJugador(_) => {
            if let Some(inicio) = &mapa_clon.inicio_jugador {
                let combo_mira = fila_desplegable(
                    contenedor,
                    "Mira hacia",
                    &["derecha", "izquierda"],
                    if inicio.mira == DireccionDeMirada::Derecha { 0 } else { 1 },
                );
                let entry_anima = fila_texto(
                    contenedor,
                    "Pose inicial (anima)",
                    inicio.anima.as_deref().unwrap_or(""),
                );
                let spin_x = fila_numero(contenedor, "X (px)", inicio.posicion.x, -5000.0, 10000.0);
                let spin_y = fila_numero(contenedor, "Y (px)", inicio.posicion.y, -5000.0, 10000.0);

                let boton_aplicar = Button::with_label("Aplicar cambios");
                boton_aplicar.add_css_class("accion-primaria");
                let ctrl = Rc::clone(&controlador);
                let notificar = Rc::clone(&al_cambiar);
                boton_aplicar.connect_clicked(move |_| {
                    {
                        let mut c = ctrl.borrow_mut();
                        c.registrar_punto_de_deshacer_del_mapa();
                        if let Some(nivel) = c.nivel_activo_mut() {
                            if let Some(ini) = &mut nivel.mapa.inicio_jugador {
                                ini.mira = if combo_mira.selected() == 0 {
                                    DireccionDeMirada::Derecha
                                } else {
                                    DireccionDeMirada::Izquierda
                                };
                                let anima_txt = entry_anima.text().trim().to_string();
                                ini.anima = if anima_txt.is_empty() { None } else { Some(anima_txt) };
                                ini.posicion.x = spin_x.value();
                                ini.posicion.y = spin_y.value();
                                nivel.modificado = true;
                            }
                        }
                        c.validar_nivel_activo();
                    }
                    notificar();
                });
                contenedor.append(&boton_aplicar);
            }
        }
        ReferenciaDeElemento::Punto(id) => {
            if let Some(punto) = mapa_clon.puntos.iter().find(|p| p.id_objeto == id) {
                let entry_nombre = fila_texto(contenedor, "Nombre del punto", &punto.nombre);
                let spin_x = fila_numero(contenedor, "X (px)", punto.posicion.x, -5000.0, 10000.0);
                let spin_y = fila_numero(contenedor, "Y (px)", punto.posicion.y, -5000.0, 10000.0);

                let boton_aplicar = Button::with_label("Aplicar cambios");
                boton_aplicar.add_css_class("accion-primaria");
                let ctrl = Rc::clone(&controlador);
                let notificar = Rc::clone(&al_cambiar);
                boton_aplicar.connect_clicked(move |_| {
                    {
                        let mut c = ctrl.borrow_mut();
                        c.registrar_punto_de_deshacer_del_mapa();
                        if let Some(nivel) = c.nivel_activo_mut() {
                            if let Some(p) = nivel.mapa.puntos.iter_mut().find(|p| p.id_objeto == id) {
                                p.nombre = entry_nombre.text().trim().to_string();
                                p.posicion.x = spin_x.value();
                                p.posicion.y = spin_y.value();
                                nivel.modificado = true;
                            }
                        }
                        c.validar_nivel_activo();
                    }
                    notificar();
                });
                contenedor.append(&boton_aplicar);
            }
        }
        ReferenciaDeElemento::Zona(id) => {
            if let Some(zona) = mapa_clon.zonas.iter().find(|z| z.id_objeto == id) {
                let entry_nombre = fila_texto(contenedor, "Nombre de zona", &zona.nombre);
                let entry_grupo = fila_texto(
                    contenedor,
                    "Grupo de comentarios",
                    zona.grupo.as_deref().unwrap_or(""),
                );
                let spin_espera = fila_numero(
                    contenedor,
                    "Espera (segundos)",
                    zona.espera_en_segundos.unwrap_or(20.0),
                    0.0,
                    600.0,
                );
                let boton_aplicar = Button::with_label("Aplicar cambios");
                boton_aplicar.add_css_class("accion-primaria");
                let ctrl = Rc::clone(&controlador);
                let notificar = Rc::clone(&al_cambiar);
                boton_aplicar.connect_clicked(move |_| {
                    {
                        let mut c = ctrl.borrow_mut();
                        c.registrar_punto_de_deshacer_del_mapa();
                        if let Some(nivel) = c.nivel_activo_mut() {
                            if let Some(z) = nivel.mapa.zonas.iter_mut().find(|z| z.id_objeto == id) {
                                z.nombre = entry_nombre.text().trim().to_string();
                                let grp = entry_grupo.text().trim().to_string();
                                z.grupo = if grp.is_empty() { None } else { Some(grp) };
                                z.espera_en_segundos = Some(spin_espera.value());
                                nivel.modificado = true;
                            }
                        }
                        c.validar_nivel_activo();
                    }
                    notificar();
                });
                contenedor.append(&boton_aplicar);
            }
        }
        ReferenciaDeElemento::Telon(id) => {
            if let Some(telon) = mapa_clon.telones.iter().find(|t| t.id_objeto == id) {
                let entry_nombre = fila_texto(contenedor, "Nombre", &telon.nombre);
                let entry_asset = fila_texto(contenedor, "Asset (clave)", &telon.asset);
                let spin_alto = fila_numero(contenedor, "Alto (px)", telon.alto_en_pixeles, 10.0, 5000.0);
                let spin_x1 = fila_numero(contenedor, "Inicio X", telon.inicio.x, -5000.0, 10000.0);
                let spin_y1 = fila_numero(contenedor, "Inicio Y", telon.inicio.y, -5000.0, 10000.0);
                let spin_x2 = fila_numero(contenedor, "Fin X", telon.fin.x, -5000.0, 10000.0);
                let spin_y2 = fila_numero(contenedor, "Fin Y", telon.fin.y, -5000.0, 10000.0);

                let boton_aplicar = Button::with_label("Aplicar cambios");
                boton_aplicar.add_css_class("accion-primaria");
                let ctrl = Rc::clone(&controlador);
                let notificar = Rc::clone(&al_cambiar);
                boton_aplicar.connect_clicked(move |_| {
                    {
                        let mut c = ctrl.borrow_mut();
                        c.registrar_punto_de_deshacer_del_mapa();
                        if let Some(nivel) = c.nivel_activo_mut() {
                            if let Some(t) = nivel.mapa.telones.iter_mut().find(|t| t.id_objeto == id) {
                                t.nombre = entry_nombre.text().to_string();
                                t.asset = entry_asset.text().trim().to_string();
                                t.alto_en_pixeles = spin_alto.value();
                                t.inicio.x = spin_x1.value();
                                t.inicio.y = spin_y1.value();
                                t.fin.x = spin_x2.value();
                                t.fin.y = spin_y2.value();
                                nivel.modificado = true;
                            }
                        }
                        c.validar_nivel_activo();
                    }
                    notificar();
                });
                contenedor.append(&boton_aplicar);
            }
        }
        ReferenciaDeElemento::Salida(_) => {
            if let Some(salida) = &mapa_clon.salida {
                let etiqueta = Label::new(Some(&format!("Área de salida: {}", salida.nombre)));
                etiqueta.set_halign(gtk4::Align::Start);
                contenedor.append(&etiqueta);
                if let FormaDeArea::Rectangulo(rect) = salida.forma {
                    let spin_x = fila_numero(contenedor, "X (px)", rect.x, -5000.0, 10000.0);
                    let spin_y = fila_numero(contenedor, "Y (px)", rect.y, -5000.0, 10000.0);
                    let spin_w = fila_numero(contenedor, "Ancho (px)", rect.ancho, 10.0, 10000.0);
                    let spin_h = fila_numero(contenedor, "Alto (px)", rect.alto, 10.0, 10000.0);
                    let boton_aplicar = Button::with_label("Aplicar cambios");
                boton_aplicar.add_css_class("accion-primaria");
                    let ctrl = Rc::clone(&controlador);
                    let notificar = Rc::clone(&al_cambiar);
                    boton_aplicar.connect_clicked(move |_| {
                        {
                            let mut c = ctrl.borrow_mut();
                            c.registrar_punto_de_deshacer_del_mapa();
                            if let Some(nivel) = c.nivel_activo_mut() {
                                if let Some(s) = &mut nivel.mapa.salida {
                                    s.forma = FormaDeArea::Rectangulo(
                                        crate::dominio::geometria::Rectangulo::nuevo(
                                            spin_x.value(),
                                            spin_y.value(),
                                            spin_w.value(),
                                            spin_h.value(),
                                        ),
                                    );
                                    nivel.modificado = true;
                                }
                            }
                            c.validar_nivel_activo();
                        }
                        notificar();
                    });
                    contenedor.append(&boton_aplicar);
                }
            }
        }
        ReferenciaDeElemento::Piso(id) => {
            if let Some(piso) = mapa_clon.piso.iter().find(|p| p.id_objeto == id) {
                let entry_nombre = fila_texto(contenedor, "Nombre del piso", &piso.nombre);
                let boton_aplicar = Button::with_label("Aplicar cambios");
                boton_aplicar.add_css_class("accion-primaria");
                let ctrl = Rc::clone(&controlador);
                let notificar = Rc::clone(&al_cambiar);
                boton_aplicar.connect_clicked(move |_| {
                    {
                        let mut c = ctrl.borrow_mut();
                        c.registrar_punto_de_deshacer_del_mapa();
                        if let Some(nivel) = c.nivel_activo_mut() {
                            if let Some(p) = nivel.mapa.piso.iter_mut().find(|p| p.id_objeto == id) {
                                p.nombre = entry_nombre.text().to_string();
                                nivel.modificado = true;
                            }
                        }
                        c.validar_nivel_activo();
                    }
                    notificar();
                });
                contenedor.append(&boton_aplicar);
            }
        }
    }

    let boton_eliminar = Button::with_label("Eliminar elemento");
    boton_eliminar.add_css_class("destructive-action");
    {
        let ctrl = Rc::clone(&controlador);
        let notificar = Rc::clone(&al_cambiar);
        boton_eliminar.connect_clicked(move |_| {
            if ctrl.borrow_mut().eliminar_elemento_seleccionado() {
                notificar();
            }
        });
    }
    contenedor.append(&boton_eliminar);
}

fn limpiar_hijos(contenedor: &GtkBox) {
    while let Some(hijo) = contenedor.first_child() {
        contenedor.remove(&hijo);
    }
}

fn fila_texto(contenedor: &GtkBox, etiqueta: &str, valor: &str) -> Entry {
    let caja = GtkBox::new(Orientation::Vertical, 2);
    let lbl = Label::new(Some(etiqueta));
    lbl.set_halign(gtk4::Align::Start);
    let entrada = Entry::new();
    entrada.set_text(valor);
    caja.append(&lbl);
    caja.append(&entrada);
    contenedor.append(&caja);
    entrada
}

fn fila_numero(contenedor: &GtkBox, etiqueta: &str, valor: f64, min: f64, max: f64) -> SpinButton {
    let caja = GtkBox::new(Orientation::Vertical, 2);
    let lbl = Label::new(Some(etiqueta));
    lbl.set_halign(gtk4::Align::Start);
    let spin = SpinButton::with_range(min, max, 5.0);
    spin.set_value(valor);
    caja.append(&lbl);
    caja.append(&spin);
    contenedor.append(&caja);
    spin
}

fn fila_desplegable(
    contenedor: &GtkBox,
    etiqueta: &str,
    opciones: &[&str],
    seleccionado: u32,
) -> DropDown {
    let caja = GtkBox::new(Orientation::Vertical, 2);
    let lbl = Label::new(Some(etiqueta));
    lbl.set_halign(gtk4::Align::Start);
    let lista = StringList::new(opciones);
    let desplegable = DropDown::new(Some(lista), None::<gtk4::Expression>);
    desplegable.set_selected(seleccionado);
    caja.append(&lbl);
    caja.append(&desplegable);
    contenedor.append(&caja);
    desplegable
}
