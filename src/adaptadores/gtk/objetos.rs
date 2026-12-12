//! Selector del inspector. Solo se crean widgets para la página visible.
use std::{cell::RefCell, rc::Rc};

use gtk4::prelude::*;
use gtk4::{Box as GtkBox, Button, Label, Orientation, SearchEntry};

use crate::aplicacion::controlador::ControladorDelIde;
use crate::dominio::mapa::{MapaDelNivel, ReferenciaDeElemento as Elemento};

const POR_PAGINA: usize = 10;

struct Objeto {
    nombre: String,
    tipo: &'static str,
    referencia: Elemento,
}

fn objetos(mapa: &MapaDelNivel) -> Vec<Objeto> {
    let mut lista = Vec::new();
    let mut agregar = |nombre: &str, tipo, referencia| {
        lista.push(Objeto {
            nombre: nombre.to_owned(),
            tipo,
            referencia,
        });
    };
    if let Some(o) = &mapa.inicio_jugador {
        agregar(&o.nombre, "Inicio", Elemento::InicioJugador(o.id_objeto));
    }
    for o in &mapa.npcs {
        agregar(&o.id_personaje, "NPC", Elemento::Npc(o.id_objeto));
    }
    for o in &mapa.decorado {
        let nombre = if o.nombre.is_empty() {
            &o.asset
        } else {
            &o.nombre
        };
        agregar(nombre, "Decorado", Elemento::Decorado(o.id_objeto));
    }
    for o in &mapa.telones {
        agregar(&o.nombre, "Telón", Elemento::Telon(o.id_objeto));
    }
    for o in &mapa.puntos {
        agregar(&o.nombre, "Punto", Elemento::Punto(o.id_objeto));
    }
    for o in &mapa.zonas {
        agregar(&o.nombre, "Zona", Elemento::Zona(o.id_objeto));
    }
    if let Some(o) = &mapa.salida {
        agregar(&o.nombre, "Salida", Elemento::Salida(o.id_objeto));
    }
    for o in &mapa.piso {
        agregar(&o.nombre, "Piso", Elemento::Piso(o.id_objeto));
    }
    lista
}

pub fn mostrar_objetos(
    panel: &GtkBox,
    ctrl: Rc<RefCell<ControladorDelIde>>,
    cambiar: Rc<dyn Fn()>,
) {
    let Some(objetos) = ctrl
        .borrow()
        .nivel_activo()
        .map(|nivel| objetos(&nivel.mapa))
    else {
        return;
    };
    let titulo = Label::new(Some("OBJETOS DEL MAPA"));
    titulo.add_css_class("titulo-seccion");
    titulo.set_xalign(0.0);
    titulo.set_wrap(true);
    panel.append(&titulo);
    let buscar = SearchEntry::new();
    buscar.set_placeholder_text(Some("Buscar nombre o tipo…"));
    panel.append(&buscar);
    let lista = GtkBox::new(Orientation::Vertical, 3);
    panel.append(&lista);
    let paginas = super::paginador::Paginador::nuevo(panel, POR_PAGINA);
    let busqueda = buscar.downgrade();
    let paginador = Rc::downgrade(&paginas);
    let render = Rc::new(move || {
        let (Some(busqueda), Some(paginador)) = (busqueda.upgrade(), paginador.upgrade()) else {
            return;
        };
        let filtro = busqueda.text().trim().to_lowercase();
        let resultados: Vec<_> = objetos
            .iter()
            .filter(|o| {
                filtro.is_empty()
                    || o.nombre.to_lowercase().contains(&filtro)
                    || o.tipo.to_lowercase().contains(&filtro)
            })
            .collect();
        while let Some(hijo) = lista.first_child() {
            lista.remove(&hijo);
        }
        for objeto in &resultados[paginador.rango(resultados.len())] {
            let boton = Button::new();
            boton.add_css_class("objeto");
            let fila = GtkBox::new(Orientation::Horizontal, 6);
            let texto = if objeto.nombre.is_empty() {
                "Sin nombre"
            } else {
                &objeto.nombre
            };
            let nombre = Label::new(Some(texto));
            nombre.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            nombre.set_hexpand(true);
            nombre.set_xalign(0.0);
            let tipo = Label::new(Some(objeto.tipo));
            tipo.add_css_class("tipo-objeto");
            fila.append(&nombre);
            fila.append(&tipo);
            boton.set_child(Some(&fila));
            boton.set_tooltip_text(Some(texto));
            let referencia = objeto.referencia;
            let ctrl = ctrl.clone();
            let cambiar = cambiar.clone();
            boton.connect_clicked(move |_| {
                ctrl.borrow_mut().seleccionar_elemento(Some(referencia));
                cambiar();
            });
            lista.append(&boton);
        }
    });
    render();
    paginas.conectar(render.clone());
    buscar.connect_search_changed(move |_| {
        paginas.reiniciar();
        render();
    });
}
