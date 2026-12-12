//! Pantalla de Bienvenida estilo IntelliJ IDEA Welcome Screen + Godot Project Manager.
//!
//! Se muestra al iniciar el IDE sin proyecto y puede reabrirse desde `⌂ Proyectos`:
//! - Proyectos recientes con buscador, estado de disponibilidad en disco y avatar de iniciales.
//! - Creación de nuevo proyecto con selector visual de carpeta de destino y vista previa en vivo.
//! - Apertura directa de cualquier carpeta existente (como `escenario-engine/ejemplo`).

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

use gtk4::gio;
use gtk4::prelude::*;
use gtk4::{
    Box as GtkBox, Button, Entry, FileDialog, Label, Orientation, ScrolledWindow, SearchEntry,
    Stack, Window,
};

use crate::adaptadores::gtk::selectores::crear_selector_de_carpeta;
use crate::adaptadores::sistema::carpeta_proyectos_predeterminada;
use crate::aplicacion::controlador::ControladorDelIde;
use crate::dominio::recientes::iniciales_de_titulo;

pub struct VistaDeBienvenida {
    pub contenedor: GtkBox,
    stack_paginas: Stack,
    btn_nav_recientes: Button,
    btn_nav_nuevo: Button,
    btn_volver_editor: Button,
    lista_recientes_box: GtkBox,
    buscador: SearchEntry,
    banner_error_recientes: Label,
    btn_tema: Button,
    lbl_ram: Label,
}

impl VistaDeBienvenida {
    pub fn nueva(
        ventana: &Window,
        controlador: Rc<RefCell<ControladorDelIde>>,
        al_entrar_al_editor: Rc<dyn Fn()>,
        al_cambiar_tema: Rc<dyn Fn()>,
    ) -> Rc<Self> {
        let contenedor = GtkBox::new(Orientation::Horizontal, 0);
        contenedor.set_hexpand(true);
        contenedor.set_vexpand(true);

        // -----------------------------------------------------------------
        // 1. Barra lateral izquierda (estilo IntelliJ Welcome)
        // -----------------------------------------------------------------
        let sidebar = GtkBox::new(Orientation::Vertical, 10);
        sidebar.set_width_request(238);
        sidebar.set_hexpand(false);
        sidebar.add_css_class("bienvenida-sidebar");

        let cabecera_marca = GtkBox::new(Orientation::Horizontal, 10);
        let emblema = super::estilos::emblema(40);
        let textos_marca = GtkBox::new(Orientation::Vertical, 2);
        let lbl_app = Label::new(Some("Escenario Editor"));
        lbl_app.add_css_class("titulo-bienvenida");
        lbl_app.set_halign(gtk4::Align::Start);
        let lbl_sub = Label::new(Some("Pardalis 3.0"));
        lbl_sub.add_css_class("subtitulo-bienvenida");
        lbl_sub.set_halign(gtk4::Align::Start);
        textos_marca.append(&lbl_app);
        textos_marca.append(&lbl_sub);
        cabecera_marca.append(&emblema);
        cabecera_marca.append(&textos_marca);
        sidebar.append(&cabecera_marca);

        let sep_top = GtkBox::new(Orientation::Vertical, 0);
        sep_top.set_margin_top(6);
        sidebar.append(&sep_top);

        let btn_nav_recientes = crear_boton_nav("Proyectos recientes", true);
        let btn_nav_nuevo = crear_boton_nav("Nuevo proyecto", false);
        let btn_nav_abrir = crear_boton_nav("Abrir carpeta…", false);
        let btn_volver_editor = Button::with_label("▶  Volver al editor");
        btn_volver_editor.add_css_class("accion-ejecutar");
        btn_volver_editor.set_visible(false);

        sidebar.append(&btn_nav_recientes);
        sidebar.append(&btn_nav_nuevo);
        sidebar.append(&btn_nav_abrir);
        sidebar.append(&btn_volver_editor);

        let espaciador = GtkBox::new(Orientation::Vertical, 0);
        espaciador.set_vexpand(true);
        sidebar.append(&espaciador);

        let pie_sidebar = GtkBox::new(Orientation::Horizontal, 8);
        let btn_tema = Button::with_label("Tema: Codely");
        btn_tema.add_css_class("boton-estado");
        btn_tema.set_hexpand(true);
        btn_tema.set_halign(gtk4::Align::Start);
        let lbl_ram = Label::new(Some("RAM —"));
        lbl_ram.add_css_class("insignia-ram");
        pie_sidebar.append(&btn_tema);
        pie_sidebar.append(&lbl_ram);
        sidebar.append(&pie_sidebar);

        // -----------------------------------------------------------------
        // 2. Contenido derecho (Stack: "recientes" | "nuevo")
        // -----------------------------------------------------------------
        let stack_paginas = Stack::new();
        stack_paginas.set_hexpand(true);
        stack_paginas.set_vexpand(true);

        // --- Página A: Proyectos recientes ---
        let pagina_recientes = GtkBox::new(Orientation::Vertical, 12);
        pagina_recientes.add_css_class("bienvenida-contenido");

        let cabecera_rec = GtkBox::new(Orientation::Horizontal, 8);
        let tit_rec = Label::new(Some("Proyectos recientes"));
        tit_rec.add_css_class("titulo-pagina-bienvenida");
        tit_rec.set_hexpand(true);
        tit_rec.set_halign(gtk4::Align::Start);

        let btn_ir_nuevo = Button::with_label("+  Nuevo proyecto");
        btn_ir_nuevo.add_css_class("accion-ejecutar");
        let btn_ir_abrir = Button::with_label("Abrir carpeta…");
        btn_ir_abrir.add_css_class("accion-primaria");
        let portada = gtk4::Overlay::new();
        portada.set_child(Some(&super::portada::paisaje()));
        portada.add_css_class("portada");
        portada.set_overflow(gtk4::Overflow::Hidden);
        let acciones = GtkBox::new(Orientation::Vertical, 18);
        acciones.set_margin_start(28);
        acciones.set_valign(gtk4::Align::Center);
        acciones.set_halign(gtk4::Align::Start);
        let titulo = Label::new(Some("Proyectos"));
        titulo.add_css_class("titulo-portada");
        titulo.set_xalign(0.0);
        acciones.append(&titulo);
        cabecera_rec.append(&btn_ir_nuevo);
        cabecera_rec.append(&btn_ir_abrir);
        acciones.append(&cabecera_rec);
        portada.add_overlay(&acciones);
        pagina_recientes.append(&portada);
        tit_rec.set_margin_top(18);
        pagina_recientes.append(&tit_rec);

        let buscador = SearchEntry::new();
        buscador.set_placeholder_text(Some("Buscar proyecto reciente por nombre o ruta…"));
        pagina_recientes.append(&buscador);

        let banner_error_recientes = Label::new(None);
        banner_error_recientes.add_css_class("banner-error");
        banner_error_recientes.set_halign(gtk4::Align::Fill);
        banner_error_recientes.set_wrap(true);
        banner_error_recientes.set_visible(false);
        pagina_recientes.append(&banner_error_recientes);

        let lista_recientes_box = GtkBox::new(Orientation::Vertical, 8);
        let scroll_rec = ScrolledWindow::new();
        scroll_rec.set_vexpand(true);
        scroll_rec.set_child(Some(&lista_recientes_box));
        pagina_recientes.append(&scroll_rec);

        // --- Página B: Nuevo proyecto con selector de carpeta destino ---
        let pagina_nuevo = GtkBox::new(Orientation::Vertical, 12);
        pagina_nuevo.add_css_class("bienvenida-contenido");

        let tit_nuevo = Label::new(Some("Nuevo proyecto"));
        tit_nuevo.add_css_class("titulo-pagina-bienvenida");
        tit_nuevo.set_halign(gtk4::Align::Start);
        pagina_nuevo.append(&tit_nuevo);

        let sub_nuevo = Label::new(Some(
            "Elige el nombre y la carpeta de destino donde se guardarán tus niveles, SVGs y minijuegos.",
        ));
        sub_nuevo.add_css_class("subtitulo-bienvenida");
        sub_nuevo.set_halign(gtk4::Align::Start);
        sub_nuevo.set_wrap(true);
        pagina_nuevo.append(&sub_nuevo);

        let lbl_titulo = campo_etiqueta(&pagina_nuevo, "Título de la aventura");
        let _ = lbl_titulo;
        let entrada_titulo = Entry::new();
        entrada_titulo.set_text("Mi aventura en Pardalis");
        pagina_nuevo.append(&entrada_titulo);

        let _ = campo_etiqueta(&pagina_nuevo, "Carpeta padre de destino");
        let carpeta_defecto = carpeta_proyectos_predeterminada();
        let (selector_padre, entrada_padre) = crear_selector_de_carpeta(
            ventana,
            &carpeta_defecto,
            "Selecciona la carpeta donde crear el proyecto",
            "Seleccionar carpeta de destino",
        );
        pagina_nuevo.append(&selector_padre);

        let _ = campo_etiqueta(&pagina_nuevo, "Nombre de la subcarpeta del proyecto");
        let entrada_subcarpeta = Entry::new();
        entrada_subcarpeta.set_text("mi-aventura-en-pardalis");
        pagina_nuevo.append(&entrada_subcarpeta);

        let banner_destino = Label::new(Some(""));
        banner_destino.add_css_class("banner-destino");
        banner_destino.set_halign(gtk4::Align::Fill);
        banner_destino.set_wrap(true);
        pagina_nuevo.append(&banner_destino);

        let _ = campo_etiqueta(&pagina_nuevo, "ID del primer nivel (sin espacios)");
        let entrada_nivel = Entry::new();
        entrada_nivel.set_text("barrio");
        pagina_nuevo.append(&entrada_nivel);

        let _ = campo_etiqueta(
            &pagina_nuevo,
            "Motor para probar y publicar · Puedes configurarlo después",
        );
        let btn_crear_proyecto = Button::with_label("Crear y abrir proyecto");
        let (selector_motor, entrada_motor) = super::selectores::selector_motor(ventana, &btn_crear_proyecto);
        pagina_nuevo.append(&selector_motor);

        let banner_error_nuevo = Label::new(None);
        banner_error_nuevo.add_css_class("banner-error");
        banner_error_nuevo.set_wrap(true);
        banner_error_nuevo.set_visible(false);
        pagina_nuevo.append(&banner_error_nuevo);

        let fila_acciones_nuevo = GtkBox::new(Orientation::Horizontal, 8);
        let btn_cancelar_nuevo = Button::with_label("← Volver a recientes");
        btn_crear_proyecto.add_css_class("accion-ejecutar");
        fila_acciones_nuevo.append(&btn_cancelar_nuevo);
        fila_acciones_nuevo.append(&btn_crear_proyecto);
        pagina_nuevo.append(&fila_acciones_nuevo);

        let scroll_nuevo = ScrolledWindow::new();
        scroll_nuevo.set_vexpand(true);
        scroll_nuevo.set_child(Some(&pagina_nuevo));

        stack_paginas.add_named(&scroll_rec_o_pagina(pagina_recientes), Some("recientes"));
        stack_paginas.add_named(&scroll_nuevo, Some("nuevo"));
        stack_paginas.set_visible_child_name("recientes");

        contenedor.append(&sidebar);
        contenedor.append(&stack_paginas);

        let vista = Rc::new(Self {
            contenedor,
            stack_paginas,
            btn_nav_recientes,
            btn_nav_nuevo,
            btn_volver_editor,
            lista_recientes_box,
            buscador,
            banner_error_recientes,
            btn_tema,
            lbl_ram,
        });

        // Actualizar banner de ruta final y auto-sugerencia de slug en vivo.
        let subcarpeta_editada = Rc::new(Cell::new(false));
        let bloqueando_subcarpeta = Rc::new(Cell::new(false));
        let actualizar_banner_destino: Rc<dyn Fn()> = {
            let e_padre = entrada_padre.clone();
            let e_sub = entrada_subcarpeta.clone();
            let banner = banner_destino.clone();
            Rc::new(move || {
                let ruta = unir_destino(&e_padre.text(), &e_sub.text());
                banner.set_text(&format!("📁 Destino final: {ruta}"));
            })
        };
        actualizar_banner_destino();

        {
            let e_sub = entrada_subcarpeta.clone();
            let editada = Rc::clone(&subcarpeta_editada);
            let bloq = Rc::clone(&bloqueando_subcarpeta);
            let act = Rc::clone(&actualizar_banner_destino);
            entrada_titulo.connect_changed(move |entry| {
                if !editada.get() {
                    bloq.set(true);
                    e_sub.set_text(&sugerir_slug(&entry.text()));
                    bloq.set(false);
                }
                act();
            });
        }
        {
            let editada = Rc::clone(&subcarpeta_editada);
            let bloq = Rc::clone(&bloqueando_subcarpeta);
            let act = Rc::clone(&actualizar_banner_destino);
            entrada_subcarpeta.connect_changed(move |_| {
                if !bloq.get() {
                    editada.set(true);
                }
                act();
            });
        }
        {
            let act = Rc::clone(&actualizar_banner_destino);
            entrada_padre.connect_changed(move |_| act());
        }

        // Navegación entre páginas de Bienvenida.
        {
            let v = Rc::clone(&vista);
            vista.btn_nav_recientes.connect_clicked(move |_| {
                v.mostrar_pagina("recientes");
            });
        }
        {
            let v = Rc::clone(&vista);
            btn_cancelar_nuevo.connect_clicked(move |_| {
                v.mostrar_pagina("recientes");
            });
        }
        {
            let v = Rc::clone(&vista);
            vista.btn_nav_nuevo.connect_clicked(move |_| {
                v.mostrar_pagina("nuevo");
            });
        }
        {
            let v = Rc::clone(&vista);
            btn_ir_nuevo.connect_clicked(move |_| {
                v.mostrar_pagina("nuevo");
            });
        }

        // Volver al editor si ya hay un proyecto cargado.
        {
            let entrar = Rc::clone(&al_entrar_al_editor);
            vista.btn_volver_editor.connect_clicked(move |_| entrar());
        }

        // Cambiar tema desde la bienvenida.
        {
            let cambiar_t = Rc::clone(&al_cambiar_tema);
            vista.btn_tema.connect_clicked(move |_| cambiar_t());
        }

        // Abrir carpeta existente desde sidebar o cabecera.
        for boton in [&btn_nav_abrir, &btn_ir_abrir] {
            let win_ref = ventana.clone();
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            let entrar = Rc::clone(&al_entrar_al_editor);
            boton.connect_clicked(move |_| {
                let dialogo = FileDialog::builder()
                    .title("Abrir carpeta de proyecto o ejemplo de escenario-engine")
                    .modal(true)
                    .build();
                let ctrl_clon = Rc::clone(&ctrl);
                let v_clon = Rc::clone(&v);
                let entrar_clon = Rc::clone(&entrar);
                dialogo.select_folder(Some(&win_ref), None::<&gio::Cancellable>, move |res| {
                    if let Ok(archivo) = res {
                        if let Some(ruta) = archivo.path() {
                            let ruta_str = ruta.to_string_lossy().into_owned();
                            let resultado = { ctrl_clon.borrow_mut().abrir_proyecto(&ruta_str) };
                            match resultado {
                                Ok(()) => {
                                    v_clon.banner_error_recientes.set_visible(false);
                                    entrar_clon();
                                }
                                Err(err) => {
                                    v_clon
                                        .banner_error_recientes
                                        .set_text(&format!("No se pudo abrir \"{ruta_str}\": {err}"));
                                    v_clon.banner_error_recientes.set_visible(true);
                                }
                            }
                        }
                    }
                });
            });
        }

        // Crear proyecto nuevo desde la página de creación.
        {
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            let entrar = Rc::clone(&al_entrar_al_editor);
            let err_lbl = banner_error_nuevo.clone();
            btn_crear_proyecto.connect_clicked(move |_| {
                let destino = unir_destino(&entrada_padre.text(), &entrada_subcarpeta.text());
                let titulo = entrada_titulo.text().trim().to_string();
                let nivel = entrada_nivel.text().trim().to_string();
                let motor = match super::selectores::leer_motor(&entrada_motor) {
                    Ok(ruta) => ruta,
                    Err(error) => {
                        err_lbl.set_text(&error);
                        err_lbl.set_visible(true);
                        return;
                    }
                };

                if destino.is_empty() {
                    err_lbl.set_text("Elige una carpeta de destino válida.");
                    err_lbl.set_visible(true);
                    return;
                }

                let resultado = {
                    ctrl.borrow_mut()
                        .crear_proyecto_nuevo(&destino, &titulo, &nivel, motor)
                };
                match resultado {
                    Ok(()) => {
                        err_lbl.set_visible(false);
                        v.refrescar_lista(
                            Rc::clone(&ctrl),
                            Rc::clone(&entrar),
                        );
                        entrar();
                    }
                    Err(err) => {
                        err_lbl.set_text(&format!("No se pudo crear el proyecto: {err}"));
                        err_lbl.set_visible(true);
                    }
                }
            });
        }

        // Buscador en vivo de proyectos recientes.
        {
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            let entrar = Rc::clone(&al_entrar_al_editor);
            vista.buscador.connect_search_changed(move |_| {
                v.refrescar_lista(Rc::clone(&ctrl), Rc::clone(&entrar));
            });
        }

        vista
    }

    pub fn mostrar_pagina(&self, nombre: &str) {
        self.stack_paginas.set_visible_child_name(nombre);
        if nombre == "nuevo" {
            self.btn_nav_recientes.remove_css_class("activa");
            self.btn_nav_nuevo.add_css_class("activa");
        } else {
            self.btn_nav_nuevo.remove_css_class("activa");
            self.btn_nav_recientes.add_css_class("activa");
        }
    }

    pub fn actualizar_tema_y_ram(&self, etiqueta_tema: &str, ram_mb: Option<f64>) {
        self.btn_tema.set_label(&format!("Tema: {etiqueta_tema}"));
        if let Some(mb) = ram_mb {
            self.lbl_ram.set_text(&format!("RAM {:.1} MB", mb));
        }
    }

    pub fn refrescar_lista(
        &self,
        controlador: Rc<RefCell<ControladorDelIde>>,
        al_entrar_al_editor: Rc<dyn Fn()>,
    ) {
        while let Some(hijo) = self.lista_recientes_box.first_child() {
            self.lista_recientes_box.remove(&hijo);
        }

        let consulta = self.buscador.text().to_string();
        let (hay_proyecto_abierto, proyectos) = {
            let c = controlador.borrow();
            let filtrados: Vec<_> = c
                .filtrar_proyectos_recientes(&consulta)
                .into_iter()
                .map(|p| {
                    let existe = c.ruta_proyecto_existe(&p.ruta);
                    (p, existe)
                })
                .collect();
            (c.proyecto().is_some(), filtrados)
        };

        self.btn_volver_editor.set_visible(hay_proyecto_abierto);

        if proyectos.is_empty() {
            let vacio = GtkBox::new(Orientation::Vertical, 8);
            vacio.add_css_class("tarjeta-proyecto");
            vacio.set_margin_top(12);
            let msg = if consulta.trim().is_empty() {
                "Aquí aparecerán tus proyectos. Para empezar, crea uno o abre la carpeta de un juego existente."
            } else {
                "Ningún proyecto reciente coincide con tu búsqueda."
            };
            let lbl = Label::new(Some(msg));
            lbl.add_css_class("subtitulo-bienvenida");
            lbl.set_wrap(true);
            lbl.set_halign(gtk4::Align::Start);
            vacio.append(&lbl);
            self.lista_recientes_box.append(&vacio);
            return;
        }

        for (proyecto, existe) in proyectos {
            let tarjeta = GtkBox::new(Orientation::Horizontal, 12);
            tarjeta.add_css_class("tarjeta-proyecto");

            let avatar = Label::new(Some(&iniciales_de_titulo(&proyecto.titulo)));
            avatar.add_css_class("avatar-proyecto");
            avatar.set_halign(gtk4::Align::Center);
            avatar.set_valign(gtk4::Align::Center);

            let info = GtkBox::new(Orientation::Vertical, 3);
            info.set_hexpand(true);

            let fila_tit = GtkBox::new(Orientation::Horizontal, 8);
            let lbl_tit = Label::new(Some(&proyecto.titulo));
            lbl_tit.add_css_class("titulo-proyecto-tarjeta");
            lbl_tit.set_halign(gtk4::Align::Start);
            fila_tit.append(&lbl_tit);

            if let Some(nivel) = &proyecto.ultimo_nivel {
                let badge_nivel = Label::new(Some(&format!("• {nivel}")));
                badge_nivel.add_css_class("subtitulo-bienvenida");
                fila_tit.append(&badge_nivel);
            }

            let estado_lbl = if existe {
                let l = Label::new(Some("✓ Disponible"));
                l.add_css_class("insignia-ok");
                l
            } else {
                let l = Label::new(Some("⚠ Carpeta no encontrada"));
                l.add_css_class("insignia-advertencia");
                l
            };
            fila_tit.append(&estado_lbl);

            let lbl_ruta = Label::new(Some(&proyecto.ruta));
            lbl_ruta.add_css_class("ruta-proyecto");
            lbl_ruta.set_halign(gtk4::Align::Start);
            lbl_ruta.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);

            info.append(&fila_tit);
            info.append(&lbl_ruta);

            let btn_abrir = Button::with_label("Abrir →");
            btn_abrir.add_css_class("accion-primaria");
            btn_abrir.set_sensitive(existe);

            let btn_quitar = Button::with_label("✕");
            btn_quitar.add_css_class("boton-estado");
            btn_quitar.set_tooltip_text(Some("Quitar de proyectos recientes"));

            tarjeta.append(&avatar);
            tarjeta.append(&info);
            tarjeta.append(&btn_abrir);
            tarjeta.append(&btn_quitar);

            // Conectar Abrir.
            {
                let ctrl = Rc::clone(&controlador);
                let ruta_abrir = proyecto.ruta.clone();
                let err_banner = self.banner_error_recientes.clone();
                let entrar = Rc::clone(&al_entrar_al_editor);
                let lista_box = self.lista_recientes_box.clone();
                let busq = self.buscador.clone();
                let btn_volver = self.btn_volver_editor.clone();
                btn_abrir.connect_clicked(move |_| {
                    let resultado = { ctrl.borrow_mut().abrir_proyecto(&ruta_abrir) };
                    match resultado {
                        Ok(()) => {
                            err_banner.set_visible(false);
                            btn_volver.set_visible(true);
                            entrar();
                        }
                        Err(err) => {
                            err_banner.set_text(&format!("Error al abrir \"{ruta_abrir}\": {err}"));
                            err_banner.set_visible(true);
                            let _ = (&lista_box, &busq);
                        }
                    }
                });
            }

            // Conectar Quitar.
            {
                let ctrl = Rc::clone(&controlador);
                let ruta_quitar = proyecto.ruta.clone();
                let entrar = Rc::clone(&al_entrar_al_editor);
                let tarjeta_ref = tarjeta.clone();
                let padre_lista = self.lista_recientes_box.clone();
                btn_quitar.connect_clicked(move |_| {
                    {
                        ctrl.borrow_mut().quitar_proyecto_reciente(&ruta_quitar);
                    }
                    padre_lista.remove(&tarjeta_ref);
                    let _ = &entrar;
                });
            }

            self.lista_recientes_box.append(&tarjeta);
        }
    }
}

fn scroll_rec_o_pagina(contenido: GtkBox) -> GtkBox {
    contenido
}

fn crear_boton_nav(etiqueta: &str, activa: bool) -> Button {
    let btn = Button::with_label(etiqueta);
    btn.add_css_class("nav-bienvenida");
    if activa {
        btn.add_css_class("activa");
    }
    if let Some(child) = btn.child().and_then(|w| w.downcast::<Label>().ok()) {
        child.set_halign(gtk4::Align::Start);
        child.set_hexpand(true);
    }
    btn
}

fn campo_etiqueta(contenedor: &GtkBox, texto: &str) -> Label {
    let lbl = Label::new(Some(texto));
    lbl.add_css_class("titulo-seccion");
    lbl.set_halign(gtk4::Align::Start);
    contenedor.append(&lbl);
    lbl
}

fn unir_destino(padre: &str, subcarpeta: &str) -> String {
    let p = padre.trim().trim_end_matches(['/', '\\']);
    let s = subcarpeta.trim().trim_matches(['/', '\\']);
    if s.is_empty() {
        p.to_string()
    } else if p.is_empty() {
        s.to_string()
    } else {
        Path::new(p).join(s).to_string_lossy().into_owned()
    }
}

fn sugerir_slug(titulo: &str) -> String {
    let mut salida = String::new();
    let mut guion_previo = false;
    for c in titulo.chars() {
        if c.is_ascii_alphanumeric() {
            salida.push(c.to_ascii_lowercase());
            guion_previo = false;
        } else if !guion_previo && !salida.is_empty() {
            salida.push('-');
            guion_previo = true;
        }
    }
    let limpio = salida.trim_end_matches('-');
    if limpio.is_empty() {
        "mi-aventura".to_string()
    } else {
        limpio.to_string()
    }
}
