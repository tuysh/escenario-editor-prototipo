//! Pestaña "Contenido y Mundo" para configurar meta, jugador, cámara, personajes, planos y JSON.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{
    Box as GtkBox, Button, DropDown, Entry, Label, Orientation, ScrolledWindow, SpinButton,
    StringList, TextView,
};

use crate::aplicacion::controlador::ControladorDelIde;
use crate::dominio::contenido::{Idioma, PlanoDeCamara};

pub struct VistaDeContenido {
    pub contenedor: GtkBox,
    basico_modificado: Cell<bool>,
    refrescando: Cell<bool>,
    aplicar_json: Button,
    entrada_titulo: Entry,
    entrada_fondo: Entry,
    entrada_jugador: Entry,
    entrada_acompanante: Entry,
    vista_json: TextView,
    etiqueta_estado: Label,
}

impl VistaDeContenido {
    pub fn nueva(
        controlador: Rc<RefCell<ControladorDelIde>>,
        al_cambiar: Rc<dyn Fn()>,
    ) -> Rc<Self> {
        let contenedor = GtkBox::new(Orientation::Horizontal, 10);
        contenedor.set_margin_top(8);
        contenedor.set_margin_bottom(8);
        contenedor.set_margin_start(8);
        contenedor.set_margin_end(8);

        // Columna izquierda: formularios rápidos de configuración visual.
        let panel_izq = GtkBox::new(Orientation::Vertical, 6);
        panel_izq.set_width_request(315);
        panel_izq.add_css_class("panel-toolwindow");
        panel_izq.set_margin_top(6);
        panel_izq.set_margin_bottom(8);
        panel_izq.set_margin_start(8);
        panel_izq.set_margin_end(8);

        let titulo_sec = Label::new(Some("CONFIGURACIÓN DEL NIVEL"));
        titulo_sec.add_css_class("titulo-seccion");
        titulo_sec.set_halign(gtk4::Align::Start);
        panel_izq.append(&titulo_sec);

        let entrada_titulo = campo_texto(&panel_izq, "Título del nivel");
        let entrada_fondo = campo_texto(&panel_izq, "Color de fondo (#rrggbb)");
        let entrada_jugador = campo_texto(&panel_izq, "Personaje jugador (meta.personajes)");
        let entrada_acompanante = campo_texto(&panel_izq, "Acompañante (opcional)");

        let boton_aplicar_basico = Button::with_label("Aplicar configuración");
        boton_aplicar_basico.add_css_class("accion-primaria");
        panel_izq.append(&boton_aplicar_basico);

        // Sección rápida: agregar personaje.
        let tit_pers = Label::new(Some("PERSONAJES (meta.personajes)"));
        tit_pers.add_css_class("titulo-seccion");
        tit_pers.set_halign(gtk4::Align::Start);
        panel_izq.append(&tit_pers);

        let p_id = campo_texto(&panel_izq, "ID del personaje (ej. tortu)");
        let p_sprite = campo_texto(&panel_izq, "Sprite (clave de assets.json)");
        let lista_idiomas = StringList::new(&["es", "en"]);
        let p_idioma = DropDown::new(Some(lista_idiomas), None::<gtk4::Expression>);
        panel_izq.append(&p_idioma);
        let p_tono = SpinButton::with_range(0.5, 2.0, 0.1);
        p_tono.set_value(1.0);
        panel_izq.append(&p_tono);
        let boton_agregar_personaje = Button::with_label("Guardar personaje");
        boton_agregar_personaje.add_css_class("accion-primaria");
        panel_izq.append(&boton_agregar_personaje);

        // Sección rápida: agregar plano de cámara.
        let tit_plano = Label::new(Some("PLANOS DE CÁMARA (mundo.planos)"));
        tit_plano.add_css_class("titulo-seccion");
        tit_plano.set_halign(gtk4::Align::Start);
        panel_izq.append(&tit_plano);

        let pl_nombre = campo_texto(&panel_izq, "Nombre del plano (ej. plano_puesto)");
        let pl_mira = campo_texto(&panel_izq, "Mira a (personaje, punto o decorado)");
        let pl_dist = SpinButton::with_range(1.0, 30.0, 0.5);
        pl_dist.set_value(6.0);
        panel_izq.append(&pl_dist);
        let pl_altura = SpinButton::with_range(0.5, 15.0, 0.5);
        pl_altura.set_value(3.0);
        panel_izq.append(&pl_altura);
        let pl_giro = SpinButton::with_range(-180.0, 180.0, 5.0);
        pl_giro.set_value(0.0);
        panel_izq.append(&pl_giro);
        let boton_agregar_plano = Button::with_label("Guardar plano");
        boton_agregar_plano.add_css_class("accion-primaria");
        panel_izq.append(&boton_agregar_plano);

        let scroll_izq = ScrolledWindow::new();
        scroll_izq.set_child(Some(&panel_izq));
        scroll_izq.set_min_content_width(330);

        // Columna derecha: editor JSON completo de contenido.json (diálogos, cinemáticas, secuencias).
        let panel_der = GtkBox::new(Orientation::Vertical, 0);
        panel_der.set_hexpand(true);
        panel_der.set_vexpand(true);

        let barra_json = GtkBox::new(Orientation::Horizontal, 6);
        barra_json.add_css_class("barra-migas");
        let lbl_json = Label::new(Some(
            "contenido.json  —  diálogos, secuencias, cinemáticas y salida",
        ));
        lbl_json.add_css_class("texto-migas");
        lbl_json.set_hexpand(true);
        lbl_json.set_halign(gtk4::Align::Start);
        let boton_aplicar_json = Button::with_label("✓ Aplicar JSON");
        boton_aplicar_json.add_css_class("accion-ejecutar");
        let boton_recargar_json = Button::with_label("Recargar");
        barra_json.append(&lbl_json);
        barra_json.append(&boton_recargar_json);
        barra_json.append(&boton_aplicar_json);
        panel_der.append(&barra_json);

        let vista_json = TextView::new();
        vista_json.set_monospace(true);
        vista_json.set_left_margin(12);
        vista_json.set_right_margin(12);
        vista_json.set_top_margin(10);
        vista_json.set_bottom_margin(10);
        let scroll_json = ScrolledWindow::new();
        scroll_json.set_hexpand(true);
        scroll_json.set_vexpand(true);
        scroll_json.set_child(Some(&vista_json));
        super::lineas::numerar(&vista_json, &scroll_json);
        panel_der.append(&scroll_json);

        let etiqueta_estado = Label::new(Some(""));
        etiqueta_estado.add_css_class("texto-migas");
        etiqueta_estado.set_wrap(true);
        etiqueta_estado.set_halign(gtk4::Align::Start);
        etiqueta_estado.set_margin_start(10);
        etiqueta_estado.set_margin_top(4);
        etiqueta_estado.set_margin_bottom(4);
        panel_der.append(&etiqueta_estado);

        contenedor.append(&scroll_izq);
        contenedor.append(&panel_der);

        let vista = Rc::new(Self {
            contenedor,
            basico_modificado: Cell::new(false),
            refrescando: Cell::new(false),
            aplicar_json: boton_aplicar_json.clone(),
            entrada_titulo,
            entrada_fondo,
            entrada_jugador,
            entrada_acompanante,
            vista_json,
            etiqueta_estado,
        });

        // Evita que los formularios sustituyan un borrador de JSON sin aplicar.
        let formulario = panel_izq.downgrade();
        let debil = Rc::downgrade(&vista);
        vista
            .vista_json
            .buffer()
            .connect_modified_changed(move |buf| {
                if debil.upgrade().is_some_and(|v| v.refrescando.get()) {
                    return;
                }
                if let Some(panel) = formulario.upgrade() {
                    panel.set_sensitive(!buf.is_modified());
                }
            });

        for campo in [
            &vista.entrada_titulo,
            &vista.entrada_fondo,
            &vista.entrada_jugador,
            &vista.entrada_acompanante,
        ] {
            let debil = Rc::downgrade(&vista);
            let aplicar = boton_aplicar_json.downgrade();
            campo.connect_changed(move |_| {
                if let Some(v) = debil.upgrade() {
                    if v.refrescando.get() {
                        return;
                    }
                    v.basico_modificado.set(true);
                    v.vista_json.set_editable(false);
                    if let Some(b) = aplicar.upgrade() {
                        b.set_sensitive(false);
                    }
                }
            });
        }

        // Conectar botón de configuración básica.
        {
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            let notificar = Rc::clone(&al_cambiar);
            boton_aplicar_basico.connect_clicked(move |_| {
                {
                    let mut c = ctrl.borrow_mut();
                    v.aplicar_basico(&mut c);
                    c.validar_nivel_activo();
                }
                notificar();
            });
        }

        // Conectar botón de agregar personaje.
        {
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            let notificar = Rc::clone(&al_cambiar);
            boton_agregar_personaje.connect_clicked(move |_| {
                let id = p_id.text().to_string();
                let sprite = p_sprite.text().to_string();
                let idioma = if p_idioma.selected() == 0 {
                    Idioma::Es
                } else {
                    Idioma::En
                };
                let tono = Some(p_tono.value());
                let res = {
                    ctrl.borrow_mut()
                        .agregar_o_actualizar_personaje(&id, idioma, &sprite, tono, None)
                };
                match res {
                    Ok(()) => {
                        v.etiqueta_estado.set_text("Personaje guardado.");
                        notificar();
                    }
                    Err(err) => v.etiqueta_estado.set_text(&format!("Error: {err}")),
                }
            });
        }

        // Conectar botón de agregar plano de cámara.
        {
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            let notificar = Rc::clone(&al_cambiar);
            boton_agregar_plano.connect_clicked(move |_| {
                let plano = PlanoDeCamara {
                    mira: pl_mira.text().trim().to_string(),
                    distancia_en_metros: Some(pl_dist.value()),
                    altura_en_metros: Some(pl_altura.value()),
                    giro_en_grados: Some(pl_giro.value()),
                };
                let res = {
                    ctrl.borrow_mut()
                        .agregar_o_actualizar_plano(&pl_nombre.text(), plano)
                };
                match res {
                    Ok(()) => {
                        v.etiqueta_estado.set_text("Plano de cámara guardado.");
                        notificar();
                    }
                    Err(err) => v.etiqueta_estado.set_text(&format!("Error: {err}")),
                }
            });
        }

        // Conectar botones del editor JSON.
        {
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            let notificar = Rc::clone(&al_cambiar);
            boton_aplicar_json.connect_clicked(move |_| {
                let buf = v.vista_json.buffer();
                let texto = buf.text(&buf.start_iter(), &buf.end_iter(), false);
                let res = { ctrl.borrow_mut().aplicar_contenido_desde_json(&texto) };
                match res {
                    Ok(()) => {
                        buf.set_modified(false);
                        v.etiqueta_estado.set_text("JSON aplicado y validado.");
                        notificar();
                    }
                    Err(err) => v.etiqueta_estado.set_text(&format!("Error JSON: {err}")),
                }
            });
        }
        {
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            boton_recargar_json.connect_clicked(move |_| {
                v.sincronizar_basico();
                v.vista_json.buffer().set_modified(false);
                {
                    let c = ctrl.borrow();
                    v.refrescar(&c);
                }
                v.etiqueta_estado
                    .set_text("JSON recargado desde el modelo.");
            });
        }

        vista
    }

    fn sincronizar_basico(&self) {
        self.basico_modificado.set(false);
        self.vista_json.set_editable(true);
        self.aplicar_json.set_sensitive(true);
    }

    fn aplicar_basico(&self, c: &mut ControladorDelIde) {
        if let Some(nivel) = c.nivel_activo_mut() {
            nivel.contenido.meta.titulo = self.entrada_titulo.text().to_string();
            let fondo = self.entrada_fondo.text().trim().to_string();
            if !fondo.is_empty() || nivel.contenido.mundo.is_some() {
                let mundo = nivel.contenido.mundo.get_or_insert_with(Default::default);
                mundo.fondo = if fondo.is_empty() { None } else { Some(fondo) };
            }

            let jug = self.entrada_jugador.text().trim().to_string();
            let acomp = self.entrada_acompanante.text().trim().to_string();
            if jug.is_empty() {
                nivel.contenido.jugador = None;
            } else {
                let actual = nivel.contenido.jugador.get_or_insert_with(|| {
                    crate::dominio::contenido::ConfiguracionDeJugador {
                        personaje: jug.clone(),
                        velocidad_en_metros_por_segundo: Some(2.4),
                        acompanante: None,
                        distancia_del_acompanante_en_metros: None,
                    }
                });
                actual.personaje = jug;
                actual.acompanante = if acomp.is_empty() { None } else { Some(acomp) };
            }
            nivel.modificado = true;
        }
        self.sincronizar_basico();
    }

    pub fn pendiente(&self) -> bool {
        self.basico_modificado.get() || self.vista_json.buffer().is_modified()
    }

    pub fn aplicar_pendiente(&self, ctrl: &mut ControladorDelIde) -> Result<(), String> {
        if self.basico_modificado.get() {
            self.aplicar_basico(ctrl);
        }
        let buf = self.vista_json.buffer();
        if buf.is_modified() {
            let texto = buf.text(&buf.start_iter(), &buf.end_iter(), false);
            ctrl.aplicar_contenido_desde_json(&texto)?;
            buf.set_modified(false);
        }
        Ok(())
    }

    pub fn refrescar(&self, controlador: &ControladorDelIde) {
        if self.pendiente() {
            return;
        }
        self.refrescando.set(true);
        let Some(nivel) = controlador.nivel_activo() else {
            self.entrada_titulo.set_text("");
            self.entrada_fondo.set_text("");
            self.entrada_jugador.set_text("");
            self.entrada_acompanante.set_text("");
            self.sincronizar_basico();
            self.vista_json.buffer().set_text("");
            self.vista_json.buffer().set_modified(false);
            self.refrescando.set(false);
            return;
        };

        self.entrada_titulo.set_text(&nivel.contenido.meta.titulo);
        self.entrada_fondo.set_text(
            nivel
                .contenido
                .mundo
                .as_ref()
                .and_then(|m| m.fondo.as_deref())
                .unwrap_or(""),
        );
        self.entrada_jugador.set_text(
            nivel
                .contenido
                .jugador
                .as_ref()
                .map(|j| j.personaje.as_str())
                .unwrap_or(""),
        );
        self.entrada_acompanante.set_text(
            nivel
                .contenido
                .jugador
                .as_ref()
                .and_then(|j| j.acompanante.as_deref())
                .unwrap_or(""),
        );

        self.sincronizar_basico();
        if let Ok(json) = controlador.contenido_activo_como_json() {
            let buf = self.vista_json.buffer();
            if buf.text(&buf.start_iter(), &buf.end_iter(), false).as_str() != json {
                buf.set_text(&json);
            }
            buf.set_modified(false);
        }
        self.refrescando.set(false);
    }
}

fn campo_texto(contenedor: &GtkBox, etiqueta: &str) -> Entry {
    let lbl = Label::new(Some(etiqueta));
    lbl.set_halign(gtk4::Align::Start);
    let entry = Entry::new();
    contenedor.append(&lbl);
    contenedor.append(&entry);
    entry
}
