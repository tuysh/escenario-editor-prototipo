//! Pestaña "Minijuegos": editor básico de minijuegos para escenario-engine con plantillas
//! de Pardalis, inserción rápida de API y revisión estática del contrato.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{
    Box as GtkBox, Button, DropDown, Entry, Label, ListBox, Orientation, ScrolledWindow,
    StringList, TextView,
};

use crate::aplicacion::controlador::ControladorDelIde;
use crate::dominio::minijuego::PlantillaDeMinijuego;

pub struct VistaDeMinijuegos {
    pub contenedor: GtkBox,
    lista_minijuegos: ListBox,
    vista_codigo: TextView,
    etiqueta_revision: Label,
    bloqueando_lista: Cell<bool>,
}

impl VistaDeMinijuegos {
    pub fn nueva(
        controlador: Rc<RefCell<ControladorDelIde>>,
        al_cambiar: Rc<dyn Fn()>,
    ) -> Rc<Self> {
        let contenedor = GtkBox::new(Orientation::Horizontal, 10);
        contenedor.set_margin_top(8);
        contenedor.set_margin_bottom(8);
        contenedor.set_margin_start(8);
        contenedor.set_margin_end(8);

        // Panel izquierdo: lista y formulario para crear minijuegos con plantillas.
        let panel_izq = GtkBox::new(Orientation::Vertical, 6);
        panel_izq.set_width_request(290);
        panel_izq.add_css_class("panel-toolwindow");
        panel_izq.set_margin_top(6);
        panel_izq.set_margin_bottom(8);
        panel_izq.set_margin_start(8);
        panel_izq.set_margin_end(8);

        let tit_lista = Label::new(Some("MINIJUEGOS DEL PROYECTO"));
        tit_lista.add_css_class("titulo-seccion");
        tit_lista.set_halign(gtk4::Align::Start);
        panel_izq.append(&tit_lista);

        let lista_minijuegos = ListBox::new();
        lista_minijuegos.set_vexpand(true);
        let scroll_lista = ScrolledWindow::new();
        scroll_lista.set_vexpand(true);
        scroll_lista.set_min_content_height(160);
        scroll_lista.set_child(Some(&lista_minijuegos));
        panel_izq.append(&scroll_lista);

        let tit_nuevo = Label::new(Some("NUEVO MINIJUEGO (PARDALIS)"));
        tit_nuevo.add_css_class("titulo-seccion");
        tit_nuevo.set_halign(gtk4::Align::Start);
        panel_izq.append(&tit_nuevo);

        let entrada_nombre = Entry::new();
        entrada_nombre.set_placeholder_text(Some("Nombre (ej. Fruteria)"));
        panel_izq.append(&entrada_nombre);

        let entrada_objetivo = Entry::new();
        entrada_objetivo.set_placeholder_text(Some("Objetivo que otorga (ej. frutas)"));
        panel_izq.append(&entrada_objetivo);

        let etiquetas_plantillas: Vec<&str> = PlantillaDeMinijuego::TODAS
            .iter()
            .map(|p| p.etiqueta())
            .collect();
        let combo_plantilla = DropDown::new(
            Some(StringList::new(&etiquetas_plantillas)),
            None::<gtk4::Expression>,
        );
        panel_izq.append(&combo_plantilla);

        let boton_crear = Button::with_label("+ Crear minijuego");
        boton_crear.add_css_class("accion-ejecutar");
        panel_izq.append(&boton_crear);

        // Panel derecho: editor de código + snippets Pardalis + revisión.
        let panel_der = GtkBox::new(Orientation::Vertical, 0);
        panel_der.set_hexpand(true);
        panel_der.set_vexpand(true);

        let barra = GtkBox::new(Orientation::Horizontal, 6);
        barra.add_css_class("barra-migas");
        let boton_guardar = Button::with_label("Guardar");
        boton_guardar.add_css_class("accion-ejecutar");
        let recargar = Button::with_label("Recargar");
        let boton_revisar = Button::with_label("✓ Revisar contrato");
        boton_revisar.add_css_class("accion-primaria");
        let btn_snip_audio = Button::with_label("+ audio.decir");
        let btn_snip_anim = Button::with_label("+ assets.animar");
        let btn_snip_reloj = Button::with_label("+ enCadaCuadro");

        barra.append(&boton_guardar);
        barra.append(&recargar);
        barra.append(&boton_revisar);
        barra.append(&btn_snip_audio);
        barra.append(&btn_snip_anim);
        barra.append(&btn_snip_reloj);
        panel_der.append(&barra);

        let vista_codigo = TextView::new();
        vista_codigo.set_monospace(true);
        vista_codigo.set_left_margin(12);
        vista_codigo.set_right_margin(12);
        vista_codigo.set_top_margin(10);
        vista_codigo.set_bottom_margin(10);
        let scroll_codigo = ScrolledWindow::new();
        scroll_codigo.set_hexpand(true);
        scroll_codigo.set_vexpand(true);
        scroll_codigo.set_child(Some(&vista_codigo));
        super::lineas::numerar(&vista_codigo, &scroll_codigo);
        panel_der.append(&scroll_codigo);

        let etiqueta_revision = Label::new(Some("Selecciona o crea un minijuego."));
        etiqueta_revision.add_css_class("texto-migas");
        etiqueta_revision.set_halign(gtk4::Align::Start);
        etiqueta_revision.set_margin_start(10);
        etiqueta_revision.set_margin_top(4);
        etiqueta_revision.set_margin_bottom(4);
        etiqueta_revision.set_wrap(true);
        panel_der.append(&etiqueta_revision);

        contenedor.append(&panel_izq);
        contenedor.append(&panel_der);

        let vista = Rc::new(Self {
            contenedor,
            lista_minijuegos,
            vista_codigo,
            etiqueta_revision,
            bloqueando_lista: Cell::new(false),
        });

        {
            let ctrl = controlador.clone();
            let v = vista.clone();
            recargar.connect_clicked(move |_| {
                v.vista_codigo.buffer().set_modified(false);
                v.refrescar(&ctrl.borrow());
            });
        }

        // Seleccionar un minijuego en la lista (protegido contra reentrada).
        {
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            vista
                .lista_minijuegos
                .connect_row_selected(move |_lista, fila| {
                    if v.bloqueando_lista.get() {
                        return;
                    }
                    let Some(fila) = fila else {
                        return;
                    };
                    if let Some(etiqueta) = fila.child().and_then(|w| w.downcast::<Label>().ok()) {
                        if v.pendiente() {
                            v.marcar_activo(&ctrl.borrow());
                            v.etiqueta_revision.set_text(
                                "Guarda el código o pulsa Recargar para descartar los cambios.",
                            );
                            return;
                        }
                        let nombre = etiqueta.text().to_string();
                        {
                            ctrl.borrow_mut().seleccionar_minijuego(&nombre);
                        }
                        let c = ctrl.borrow();
                        v.cargar_codigo_activo(&c);
                    }
                });
        }

        // Crear nuevo minijuego desde plantilla.
        {
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            let notificar = Rc::clone(&al_cambiar);
            boton_crear.connect_clicked(move |_| {
                if v.pendiente() {
                    v.etiqueta_revision
                        .set_text("Guarda el código antes de crear otro minijuego.");
                    return;
                }
                let nombre = entrada_nombre.text().to_string();
                if nombre.trim().is_empty() {
                    v.etiqueta_revision
                        .set_text("Escribe un nombre para el minijuego.");
                    return;
                }
                let objetivo = entrada_objetivo.text().to_string();
                let idx = combo_plantilla.selected() as usize;
                let plantilla = PlantillaDeMinijuego::TODAS
                    .get(idx)
                    .copied()
                    .unwrap_or(PlantillaDeMinijuego::TocarYEscuchar);
                let res = {
                    ctrl.borrow_mut()
                        .crear_minijuego(&nombre, &objetivo, plantilla)
                };
                match res {
                    Ok(_) => {
                        entrada_nombre.set_text("");
                        entrada_objetivo.set_text("");
                        notificar();
                    }
                    Err(err) => v.etiqueta_revision.set_text(&format!("Error: {err}")),
                }
            });
        }

        // Guardar minijuego activo.
        {
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            let notificar = Rc::clone(&al_cambiar);
            boton_guardar.connect_clicked(move |_| {
                let res = v.guardar_pendiente(&mut ctrl.borrow_mut());
                match res {
                    Ok(()) => notificar(),
                    Err(err) => v.etiqueta_revision.set_text(&format!("Error: {err}")),
                }
            });
        }

        // Revisar contrato Pardalis.
        {
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            boton_revisar.connect_clicked(move |_| {
                // Revisar el borrador nunca debe modificar el archivo.
                if let Some(mut copia) = ctrl.borrow().minijuego_activo().cloned() {
                    copia.codigo_fuente = v.texto();
                    v.pintar_revision(crate::dominio::minijuego::revisar_minijuego(&copia));
                }
            });
        }

        // Botones de snippets rápidos de la API de escenario-engine.
        conectar_snippet(
            &btn_snip_audio,
            &vista.vista_codigo,
            "\n    await audio.decir('apple', 'en');\n",
        );
        conectar_snippet(
            &btn_snip_anim,
            &vista.vista_codigo,
            "\n    const img = document.createElement('img');\n    const anim = assets.animar(img, 'clave_animacion');\n",
        );
        conectar_snippet(
            &btn_snip_reloj,
            &vista.vista_codigo,
            "\n    const detener = enCadaCuadro((segundos) => {\n      // actualiza animaciones respetando pausa\n    });\n",
        );

        vista
    }

    pub fn pendiente(&self) -> bool {
        self.vista_codigo.buffer().is_modified()
    }

    fn texto(&self) -> String {
        let buf = self.vista_codigo.buffer();
        buf.text(&buf.start_iter(), &buf.end_iter(), false)
            .to_string()
    }

    pub fn guardar_pendiente(&self, ctrl: &mut ControladorDelIde) -> Result<(), String> {
        if self.pendiente() {
            ctrl.actualizar_codigo_minijuego_activo(self.texto())?;
            self.vista_codigo.buffer().set_modified(false);
        }
        Ok(())
    }

    fn marcar_activo(&self, ctrl: &ControladorDelIde) {
        self.bloqueando_lista.set(true);
        if let (Some(proyecto), Some(activo)) = (ctrl.proyecto(), ctrl.minijuego_activo()) {
            if let Some(idx) = proyecto.minijuegos.keys().position(|n| n == &activo.nombre) {
                let fila = self.lista_minijuegos.row_at_index(idx as i32);
                self.lista_minijuegos.select_row(fila.as_ref());
            }
        }
        self.bloqueando_lista.set(false);
    }

    pub fn refrescar(&self, controlador: &ControladorDelIde) {
        self.bloqueando_lista.set(true);
        while let Some(hijo) = self.lista_minijuegos.first_child() {
            self.lista_minijuegos.remove(&hijo);
        }
        if let Some(proyecto) = controlador.proyecto() {
            for nombre in proyecto.minijuegos.keys() {
                let lbl = Label::new(Some(nombre));
                lbl.set_halign(gtk4::Align::Start);
                lbl.set_margin_top(4);
                lbl.set_margin_bottom(4);
                lbl.set_margin_start(6);
                self.lista_minijuegos.append(&lbl);
            }
        }
        self.marcar_activo(controlador);
        if !self.pendiente() {
            self.cargar_codigo_activo(controlador);
        }
    }

    fn cargar_codigo_activo(&self, controlador: &ControladorDelIde) {
        if let Some(minijuego) = controlador.minijuego_activo() {
            if self.texto() != minijuego.codigo_fuente {
                self.vista_codigo
                    .buffer()
                    .set_text(&minijuego.codigo_fuente);
            }
            self.vista_codigo.buffer().set_modified(false);
            self.mostrar_revision(controlador);
        } else {
            self.vista_codigo.buffer().set_text("");
            self.vista_codigo.buffer().set_modified(false);
            self.etiqueta_revision
                .set_text("No hay ningún minijuego seleccionado.");
        }
    }

    fn mostrar_revision(&self, controlador: &ControladorDelIde) {
        self.pintar_revision(controlador.revisar_minijuego_activo());
    }

    fn pintar_revision(&self, problemas: Vec<crate::dominio::validacion::ProblemaDeValidacion>) {
        if problemas.is_empty() {
            self.etiqueta_revision
                .set_text("✓ Contrato de minijuego y principios de Pardalis verificados.");
        } else {
            let lineas: Vec<String> = problemas.iter().map(|p| p.formatear()).collect();
            self.etiqueta_revision.set_text(&lineas.join("\n"));
        }
    }
}

fn conectar_snippet(boton: &Button, vista: &TextView, fragmento: &'static str) {
    let vista_ref = vista.clone();
    boton.connect_clicked(move |_| {
        vista_ref.buffer().insert_at_cursor(fragmento);
    });
}
