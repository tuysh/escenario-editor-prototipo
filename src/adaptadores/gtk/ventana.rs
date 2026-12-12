//! Ventana principal del IDE en GTK4 (Linux, Windows y macOS).
//!
//! Ensambla la barra superior, el cuaderno de 4 pestañas (Mapa visual, Contenido, Minijuegos,
//! Assets y Publicación), la consola de validación y la barra de estado con monitor de RAM.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::gdk;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, CheckButton, DragSource, DropDown,
    Entry, FileDialog, Label, Notebook, Orientation, ScrolledWindow, SpinButton, StringList,
    TextView, Window,
};

use crate::adaptadores::gtk::editor_contenido::VistaDeContenido;
use crate::adaptadores::gtk::editor_minijuegos::VistaDeMinijuegos;
use crate::adaptadores::gtk::estilos::aplicar_estilos_css;
use crate::adaptadores::gtk::inspector::refrescar_inspector;
use crate::adaptadores::gtk::lienzo::{crear_lienzo_mapa, EstadoDelLienzo};
use crate::adaptadores::gtk::panel_assets::VistaDeAssetsYPublicacion;
use crate::aplicacion::controlador::ControladorDelIde;
use crate::dominio::mapa::PiezaDePaleta;

pub fn construir_y_mostrar_ventana(
    app: &Application,
    controlador: Rc<RefCell<ControladorDelIde>>,
) {
    aplicar_estilos_css();

    let ventana = ApplicationWindow::builder()
        .application(app)
        .title("Escenario Editor — IDE liviano para Pardalis 3.0")
        .default_width(1280)
        .default_height(800)
        .build();

    let raiz = GtkBox::new(Orientation::Vertical, 0);

    // -----------------------------------------------------------------
    // Barra superior de acciones del IDE
    // -----------------------------------------------------------------
    let barra_superior = GtkBox::new(Orientation::Horizontal, 6);
    barra_superior.add_css_class("barra-superior");

    let btn_nuevo = Button::with_label("Nuevo proyecto");
    let btn_abrir = Button::with_label("Abrir carpeta");
    let btn_guardar = Button::with_label("Guardar");
    let btn_nuevo_nivel = Button::with_label("+ Nivel");
    let combo_niveles = DropDown::new(Some(StringList::new(&[])), None::<gtk4::Expression>);
    combo_niveles.set_width_request(140);

    let btn_deshacer = Button::with_label("↶ Deshacer");
    let btn_rehacer = Button::with_label("↷ Rehacer");
    let btn_validar = Button::with_label("Validar");
    let btn_probar = Button::with_label("▶ Probar");
    btn_probar.add_css_class("suggested-action");
    let btn_depurar = Button::with_label("🐞 Depurar");
    let btn_detener = Button::with_label("■ Detener");

    for widget in [
        btn_nuevo.upcast_ref::<gtk4::Widget>(),
        btn_abrir.upcast_ref(),
        btn_guardar.upcast_ref(),
        btn_nuevo_nivel.upcast_ref(),
        combo_niveles.upcast_ref(),
        btn_deshacer.upcast_ref(),
        btn_rehacer.upcast_ref(),
        btn_validar.upcast_ref(),
        btn_probar.upcast_ref(),
        btn_depurar.upcast_ref(),
        btn_detener.upcast_ref(),
    ] {
        barra_superior.append(widget);
    }
    raiz.append(&barra_superior);

    // -----------------------------------------------------------------
    // Estado compartido de UI y callback central de refresco
    // -----------------------------------------------------------------
    let estado_lienzo = Rc::new(RefCell::new(EstadoDelLienzo::default()));
    let refresco_callback: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));
    let disparar_refresco: Rc<dyn Fn()> = {
        let cb_slot = Rc::clone(&refresco_callback);
        Rc::new(move || {
            if let Some(cb) = cb_slot.borrow().as_ref() {
                cb();
            }
        })
    };

    // -----------------------------------------------------------------
    // Pestaña 1: Mapa Visual (Paleta + Lienzo 2D Cairo + Inspector)
    // -----------------------------------------------------------------
    let pestana_mapa = GtkBox::new(Orientation::Horizontal, 6);
    pestana_mapa.set_hexpand(true);
    pestana_mapa.set_vexpand(true);

    let lienzo = crear_lienzo_mapa(
        Rc::clone(&controlador),
        Rc::clone(&estado_lienzo),
        Rc::clone(&disparar_refresco),
    );

    // Panel izquierdo: Paleta arrastrable + visibilidad de capas.
    let panel_paleta = GtkBox::new(Orientation::Vertical, 4);
    panel_paleta.set_width_request(210);
    panel_paleta.add_css_class("panel-lateral");

    let lbl_paleta = Label::new(Some("Paleta (arrastra al mapa)"));
    lbl_paleta.add_css_class("titulo-seccion");
    lbl_paleta.set_halign(gtk4::Align::Start);
    panel_paleta.append(&lbl_paleta);

    for &pieza in PiezaDePaleta::TODAS {
        let boton = Button::with_label(pieza.etiqueta());
        boton.add_css_class("pieza-paleta");

        // DragSource nativo de GTK4: arrastra la clave `pieza:...` hacia el DrawingArea.
        let fuente_arrastre = DragSource::new();
        fuente_arrastre.set_actions(gdk::DragAction::COPY);
        let clave_drag = pieza.clave_drag().to_string();
        fuente_arrastre.connect_prepare(move |_src, _x, _y| {
            let valor = glib::Value::from(&clave_drag);
            Some(gdk::ContentProvider::for_value(&valor))
        });
        boton.add_controller(fuente_arrastre);

        // También permite insertar con un clic (útil con trackpad o teclado).
        let ctrl = Rc::clone(&controlador);
        let est = Rc::clone(&estado_lienzo);
        let notificar = Rc::clone(&disparar_refresco);
        boton.connect_clicked(move |_| {
            let centro = est.borrow().pantalla_a_mapa(360.0, 240.0);
            if ctrl.borrow_mut().soltar_pieza_en_mapa(pieza, centro).is_some() {
                notificar();
            }
        });
        panel_paleta.append(&boton);
    }

    let lbl_capas = Label::new(Some("Capas visibles"));
    lbl_capas.add_css_class("titulo-seccion");
    lbl_capas.set_halign(gtk4::Align::Start);
    panel_paleta.append(&lbl_capas);

    agregar_toggle_capa(&panel_paleta, "Piso caminable", Rc::clone(&controlador), Rc::clone(&disparar_refresco), |v, activo| v.piso = activo);
    agregar_toggle_capa(&panel_paleta, "Decorado", Rc::clone(&controlador), Rc::clone(&disparar_refresco), |v, activo| v.decorado = activo);
    agregar_toggle_capa(&panel_paleta, "Telones", Rc::clone(&controlador), Rc::clone(&disparar_refresco), |v, activo| v.telones = activo);
    agregar_toggle_capa(&panel_paleta, "NPCs", Rc::clone(&controlador), Rc::clone(&disparar_refresco), |v, activo| v.npcs = activo);
    agregar_toggle_capa(&panel_paleta, "Interacción", Rc::clone(&controlador), Rc::clone(&disparar_refresco), |v, activo| v.interaccion = activo);

    let scroll_paleta = ScrolledWindow::new();
    scroll_paleta.set_min_content_width(215);
    scroll_paleta.set_child(Some(&panel_paleta));

    // Columna central: barra de zoom/cuadrícula + lienzo Cairo.
    let panel_central = GtkBox::new(Orientation::Vertical, 4);
    panel_central.set_hexpand(true);
    panel_central.set_vexpand(true);

    let barra_lienzo = GtkBox::new(Orientation::Horizontal, 6);
    barra_lienzo.set_margin_top(4);
    let btn_zoom_mas = Button::with_label("Zoom +");
    let btn_zoom_menos = Button::with_label("Zoom -");
    let btn_centrar = Button::with_label("Centrar vista");
    let lbl_grid = Label::new(Some("Cuadrícula (px):"));
    let spin_grid = SpinButton::with_range(0.0, 128.0, 5.0);
    spin_grid.set_value(10.0);

    barra_lienzo.append(&btn_zoom_mas);
    barra_lienzo.append(&btn_zoom_menos);
    barra_lienzo.append(&btn_centrar);
    barra_lienzo.append(&lbl_grid);
    barra_lienzo.append(&spin_grid);

    {
        let est = Rc::clone(&estado_lienzo);
        let l = lienzo.clone();
        btn_zoom_mas.connect_clicked(move |_| {
            est.borrow_mut().ajustar_zoom(1.2);
            l.queue_draw();
        });
    }
    {
        let est = Rc::clone(&estado_lienzo);
        let l = lienzo.clone();
        btn_zoom_menos.connect_clicked(move |_| {
            est.borrow_mut().ajustar_zoom(0.83);
            l.queue_draw();
        });
    }
    {
        let est = Rc::clone(&estado_lienzo);
        let l = lienzo.clone();
        btn_centrar.connect_clicked(move |_| {
            est.borrow_mut().centrar();
            l.queue_draw();
        });
    }
    {
        let ctrl = Rc::clone(&controlador);
        let l = lienzo.clone();
        spin_grid.connect_value_changed(move |spin| {
            ctrl.borrow_mut().establecer_paso_cuadricula(spin.value());
            l.queue_draw();
        });
    }

    panel_central.append(&barra_lienzo);
    panel_central.append(&lienzo);

    // Panel derecho: Inspector de propiedades.
    let caja_inspector = GtkBox::new(Orientation::Vertical, 6);
    caja_inspector.set_width_request(280);
    caja_inspector.add_css_class("panel-lateral");
    let scroll_inspector = ScrolledWindow::new();
    scroll_inspector.set_min_content_width(290);
    scroll_inspector.set_child(Some(&caja_inspector));

    pestana_mapa.append(&scroll_paleta);
    pestana_mapa.append(&panel_central);
    pestana_mapa.append(&scroll_inspector);

    // -----------------------------------------------------------------
    // Pestañas 2, 3 y 4
    // -----------------------------------------------------------------
    let vista_contenido = VistaDeContenido::nueva(
        Rc::clone(&controlador),
        Rc::clone(&disparar_refresco),
    );
    let vista_minijuegos = VistaDeMinijuegos::nueva(
        Rc::clone(&controlador),
        Rc::clone(&disparar_refresco),
    );
    let vista_assets = VistaDeAssetsYPublicacion::nueva(
        Rc::clone(&controlador),
        Rc::clone(&disparar_refresco),
    );

    let cuaderno = Notebook::new();
    cuaderno.set_hexpand(true);
    cuaderno.set_vexpand(true);
    cuaderno.append_page(&pestana_mapa, Some(&Label::new(Some("Mapa visual"))));
    cuaderno.append_page(
        &vista_contenido.contenedor,
        Some(&Label::new(Some("Contenido y Mundo"))),
    );
    cuaderno.append_page(
        &vista_minijuegos.contenedor,
        Some(&Label::new(Some("Minijuegos"))),
    );
    cuaderno.append_page(
        &vista_assets.contenedor,
        Some(&Label::new(Some("Assets y Publicación"))),
    );
    raiz.append(&cuaderno);

    // -----------------------------------------------------------------
    // Panel inferior: Consola y resultados de validación
    // -----------------------------------------------------------------
    let vista_consola = TextView::new();
    vista_consola.set_editable(false);
    vista_consola.set_monospace(true);
    vista_consola.set_wrap_mode(gtk4::WrapMode::WordChar);
    let scroll_consola = ScrolledWindow::new();
    scroll_consola.set_min_content_height(115);
    scroll_consola.set_max_content_height(150);
    scroll_consola.set_child(Some(&vista_consola));
    raiz.append(&scroll_consola);

    // -----------------------------------------------------------------
    // Barra de estado con servidor y telemetría liviana de RAM
    // -----------------------------------------------------------------
    let barra_estado = GtkBox::new(Orientation::Horizontal, 16);
    barra_estado.add_css_class("barra-estado");
    let lbl_estado_proyecto = Label::new(Some("Sin proyecto abierto"));
    lbl_estado_proyecto.set_hexpand(true);
    lbl_estado_proyecto.set_halign(gtk4::Align::Start);
    let lbl_estado_validacion = Label::new(Some("Validación: —"));
    let lbl_estado_servidor = Label::new(Some("Servidor: detenido"));
    let lbl_estado_ram = Label::new(Some("RAM: —"));

    barra_estado.append(&lbl_estado_proyecto);
    barra_estado.append(&lbl_estado_validacion);
    barra_estado.append(&lbl_estado_servidor);
    barra_estado.append(&lbl_estado_ram);
    raiz.append(&barra_estado);

    // -----------------------------------------------------------------
    // Función maestra de refresco de toda la ventana
    // -----------------------------------------------------------------
    let bloqueando_combo = Rc::new(RefCell::new(false));
    let ids_en_combo: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));

    {
        let ctrl = Rc::clone(&controlador);
        let lienzo_ref = lienzo.clone();
        let inspector_ref = caja_inspector.clone();
        let v_cont = Rc::clone(&vista_contenido);
        let v_mini = Rc::clone(&vista_minijuegos);
        let v_assets = Rc::clone(&vista_assets);
        let consola_ref = vista_consola.clone();
        let lbl_proy = lbl_estado_proyecto.clone();
        let lbl_val = lbl_estado_validacion.clone();
        let lbl_srv = lbl_estado_servidor.clone();
        let lbl_ram = lbl_estado_ram.clone();
        let combo_ref = combo_niveles.clone();
        let bloq = Rc::clone(&bloqueando_combo);
        let ids_ref = Rc::clone(&ids_en_combo);
        let btn_desh = btn_deshacer.clone();
        let btn_reh = btn_rehacer.clone();
        let notificar_interno = Rc::clone(&disparar_refresco);

        *refresco_callback.borrow_mut() = Some(Rc::new(move || {
            lienzo_ref.queue_draw();
            refrescar_inspector(
                &inspector_ref,
                Rc::clone(&ctrl),
                Rc::clone(&notificar_interno),
            );

            let c = ctrl.borrow();
            v_cont.refrescar(&c);
            v_mini.refrescar(&c);
            v_assets.refrescar(&c);

            btn_desh.set_sensitive(c.puede_deshacer_mapa());
            btn_reh.set_sensitive(c.puede_rehacer_mapa());

            // Actualizar selector de niveles.
            *bloq.borrow_mut() = true;
            let mut ids = Vec::new();
            let mut indice_activo = 0u32;
            if let Some(proyecto) = c.proyecto() {
                for (i, id) in proyecto.niveles.keys().enumerate() {
                    if c.id_nivel_activo() == Some(id.as_str()) {
                        indice_activo = i as u32;
                    }
                    ids.push(id.clone());
                }
            }
            let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
            combo_ref.set_model(Some(&StringList::new(&refs)));
            if !ids.is_empty() {
                combo_ref.set_selected(indice_activo);
            }
            *ids_ref.borrow_mut() = ids;
            *bloq.borrow_mut() = false;

            // Actualizar consola con validación + últimos mensajes.
            let mut lineas = Vec::new();
            let val = c.ultima_validacion();
            let errores = val.errores().count();
            let advertencias = val.advertencias().count();
            if val.problemas.is_empty() {
                lineas.push("✓ Nivel sin problemas de validación.".to_string());
            } else {
                for p in &val.problemas {
                    lineas.push(p.formatear());
                }
            }
            if !c.mensajes_de_consola().is_empty() {
                lineas.push("--- Registro ---".to_string());
                for msg in c.mensajes_de_consola().iter().rev().take(6).rev() {
                    lineas.push(msg.clone());
                }
            }
            consola_ref.buffer().set_text(&lineas.join("\n"));

            // Barra de estado.
            if let Some(proyecto) = c.proyecto() {
                let nivel_txt = c.id_nivel_activo().unwrap_or("—");
                lbl_proy.set_text(&format!(
                    "Proyecto: {} | Nivel: {} ({})",
                    proyecto.configuracion.titulo, nivel_txt, proyecto.raiz
                ));
            } else {
                lbl_proy.set_text("Sin proyecto abierto");
            }
            lbl_val.set_text(&format!(
                "Errores: {errores} | Advertencias: {advertencias}"
            ));
            if let Some(srv) = c.estado_servidor() {
                lbl_srv.set_text(&format!("Servidor: {}", srv.url_base));
            } else {
                lbl_srv.set_text("Servidor: detenido");
            }
            if let Some(mb) = c.ram_actual_en_mb() {
                lbl_ram.set_text(&format!("RAM: {:.1} MB", mb));
            }
        }));
    }

    // -----------------------------------------------------------------
    // Conectar acciones de la barra superior
    // -----------------------------------------------------------------
    {
        let ctrl = Rc::clone(&controlador);
        let notificar = Rc::clone(&disparar_refresco);
        let bloq = Rc::clone(&bloqueando_combo);
        let ids_ref = Rc::clone(&ids_en_combo);
        combo_niveles.connect_selected_notify(move |combo| {
            if *bloq.borrow() {
                return;
            }
            let idx = combo.selected() as usize;
            if let Some(id) = ids_ref.borrow().get(idx).cloned() {
                if ctrl.borrow_mut().seleccionar_nivel(&id).is_ok() {
                    notificar();
                }
            }
        });
    }

    {
        let ctrl = Rc::clone(&controlador);
        let notificar = Rc::clone(&disparar_refresco);
        let win_ref = ventana.clone();
        btn_nuevo.connect_clicked(move |_| {
            mostrar_dialogo_nuevo_proyecto(&win_ref, Rc::clone(&ctrl), Rc::clone(&notificar));
        });
    }

    {
        let ctrl = Rc::clone(&controlador);
        let notificar = Rc::clone(&disparar_refresco);
        let win_ref = ventana.clone();
        btn_abrir.connect_clicked(move |_| {
            let dialogo = FileDialog::builder()
                .title("Seleccionar carpeta de proyecto o de ejemplo de escenario-engine")
                .build();
            let ctrl_clon = Rc::clone(&ctrl);
            let notif_clon = Rc::clone(&notificar);
            dialogo.select_folder(Some(&win_ref), None::<&gio::Cancellable>, move |res| {
                if let Ok(archivo) = res {
                    if let Some(ruta) = archivo.path() {
                        let ruta_str = ruta.to_string_lossy().into_owned();
                        let resultado = ctrl_clon.borrow_mut().abrir_proyecto(&ruta_str);
                        if let Err(err) = resultado {
                            ctrl_clon
                                .borrow_mut()
                                .registrar_mensaje(format!("Error al abrir proyecto: {err}"));
                        }
                        notif_clon();
                    }
                }
            });
        });
    }

    {
        let ctrl = Rc::clone(&controlador);
        let notificar = Rc::clone(&disparar_refresco);
        btn_guardar.connect_clicked(move |_| {
            if let Err(err) = ctrl.borrow_mut().guardar_todo() {
                ctrl.borrow_mut()
                    .registrar_mensaje(format!("Error al guardar: {err}"));
            }
            notificar();
        });
    }

    {
        let ctrl = Rc::clone(&controlador);
        let notificar = Rc::clone(&disparar_refresco);
        let win_ref = ventana.clone();
        btn_nuevo_nivel.connect_clicked(move |_| {
            mostrar_dialogo_nuevo_nivel(&win_ref, Rc::clone(&ctrl), Rc::clone(&notificar));
        });
    }

    {
        let ctrl = Rc::clone(&controlador);
        let notificar = Rc::clone(&disparar_refresco);
        btn_deshacer.connect_clicked(move |_| {
            if ctrl.borrow_mut().deshacer_mapa() {
                notificar();
            }
        });
    }
    {
        let ctrl = Rc::clone(&controlador);
        let notificar = Rc::clone(&disparar_refresco);
        btn_rehacer.connect_clicked(move |_| {
            if ctrl.borrow_mut().rehacer_mapa() {
                notificar();
            }
        });
    }
    {
        let ctrl = Rc::clone(&controlador);
        let notificar = Rc::clone(&disparar_refresco);
        btn_validar.connect_clicked(move |_| {
            let res = ctrl.borrow_mut().validar_nivel_activo();
            ctrl.borrow_mut().registrar_mensaje(format!(
                "Validación terminada: {} error(es), {} advertencia(s).",
                res.errores().count(),
                res.advertencias().count()
            ));
            notificar();
        });
    }
    {
        let ctrl = Rc::clone(&controlador);
        let notificar = Rc::clone(&disparar_refresco);
        btn_probar.connect_clicked(move |_| {
            if let Err(err) = ctrl.borrow_mut().ejecutar_prueba(false) {
                ctrl.borrow_mut()
                    .registrar_mensaje(format!("Error al iniciar prueba: {err}"));
            }
            notificar();
        });
    }
    {
        let ctrl = Rc::clone(&controlador);
        let notificar = Rc::clone(&disparar_refresco);
        btn_depurar.connect_clicked(move |_| {
            if let Err(err) = ctrl.borrow_mut().ejecutar_prueba(true) {
                ctrl.borrow_mut()
                    .registrar_mensaje(format!("Error al iniciar modo depuración: {err}"));
            }
            notificar();
        });
    }
    {
        let ctrl = Rc::clone(&controlador);
        let notificar = Rc::clone(&disparar_refresco);
        btn_detener.connect_clicked(move |_| {
            let _ = ctrl.borrow_mut().detener_prueba();
            notificar();
        });
    }

    // Actualización periódica muy liviana del indicador de RAM (cada 3 segundos).
    {
        let ctrl = Rc::clone(&controlador);
        let lbl_ram = lbl_estado_ram.clone();
        glib::timeout_add_seconds_local(3, move || {
            if let Some(mb) = ctrl.borrow().ram_actual_en_mb() {
                lbl_ram.set_text(&format!("RAM: {:.1} MB", mb));
            }
            glib::ControlFlow::Continue
        });
    }

    ventana.set_child(Some(&raiz));
    disparar_refresco();
    ventana.present();
}

fn agregar_toggle_capa<F>(
    contenedor: &GtkBox,
    etiqueta: &str,
    controlador: Rc<RefCell<ControladorDelIde>>,
    al_cambiar: Rc<dyn Fn()>,
    mutador: F,
) where
    F: Fn(&mut crate::dominio::mapa::VisibilidadDeCapas, bool) + 'static,
{
    let check = CheckButton::with_label(etiqueta);
    check.set_active(true);
    check.connect_toggled(move |btn| {
        let mut vis = controlador.borrow().visibilidad_capas();
        mutador(&mut vis, btn.is_active());
        controlador.borrow_mut().establecer_visibilidad_capas(vis);
        al_cambiar();
    });
    contenedor.append(&check);
}

fn mostrar_dialogo_nuevo_proyecto(
    padre: &ApplicationWindow,
    controlador: Rc<RefCell<ControladorDelIde>>,
    al_cambiar: Rc<dyn Fn()>,
) {
    let dialogo = Window::builder()
        .title("Crear proyecto nuevo")
        .transient_for(padre)
        .modal(true)
        .default_width(420)
        .build();

    let caja = GtkBox::new(Orientation::Vertical, 8);
    caja.set_margin_top(12);
    caja.set_margin_bottom(12);
    caja.set_margin_start(12);
    caja.set_margin_end(12);

    let entrada_carpeta = Entry::new();
    entrada_carpeta.set_text("./mi-aventura-pardalis");
    let entrada_titulo = Entry::new();
    entrada_titulo.set_text("Mi aventura en Pardalis");
    let entrada_nivel = Entry::new();
    entrada_nivel.set_text("barrio");
    let entrada_motor = Entry::new();
    entrada_motor.set_placeholder_text(Some("Ruta local opcional a escenario-engine"));

    caja.append(&Label::new(Some("Carpeta destino:")));
    caja.append(&entrada_carpeta);
    caja.append(&Label::new(Some("Título del proyecto:")));
    caja.append(&entrada_titulo);
    caja.append(&Label::new(Some("ID del primer nivel:")));
    caja.append(&entrada_nivel);
    caja.append(&Label::new(Some("Ruta local de escenario-engine (opcional):")));
    caja.append(&entrada_motor);

    let btn_crear = Button::with_label("Crear proyecto");
    btn_crear.add_css_class("suggested-action");
    caja.append(&btn_crear);

    let dlg_ref = dialogo.clone();
    btn_crear.connect_clicked(move |_| {
        let carpeta = entrada_carpeta.text().trim().to_string();
        let titulo = entrada_titulo.text().trim().to_string();
        let nivel = entrada_nivel.text().trim().to_string();
        let motor_txt = entrada_motor.text().trim().to_string();
        let motor = if motor_txt.is_empty() {
            None
        } else {
            Some(motor_txt)
        };
        if let Err(err) = controlador
            .borrow_mut()
            .crear_proyecto_nuevo(&carpeta, &titulo, &nivel, motor)
        {
            controlador
                .borrow_mut()
                .registrar_mensaje(format!("Error al crear proyecto: {err}"));
        }
        al_cambiar();
        dlg_ref.close();
    });

    dialogo.set_child(Some(&caja));
    dialogo.present();
}

fn mostrar_dialogo_nuevo_nivel(
    padre: &ApplicationWindow,
    controlador: Rc<RefCell<ControladorDelIde>>,
    al_cambiar: Rc<dyn Fn()>,
) {
    let dialogo = Window::builder()
        .title("Agregar nivel nuevo")
        .transient_for(padre)
        .modal(true)
        .default_width(360)
        .build();

    let caja = GtkBox::new(Orientation::Vertical, 8);
    caja.set_margin_top(12);
    caja.set_margin_bottom(12);
    caja.set_margin_start(12);
    caja.set_margin_end(12);

    let entrada_id = Entry::new();
    entrada_id.set_placeholder_text(Some("ej. mercado"));
    let entrada_titulo = Entry::new();
    entrada_titulo.set_placeholder_text(Some("ej. El mercado"));

    caja.append(&Label::new(Some("ID del nivel:")));
    caja.append(&entrada_id);
    caja.append(&Label::new(Some("Título del nivel:")));
    caja.append(&entrada_titulo);

    let btn_crear = Button::with_label("Crear nivel");
    btn_crear.add_css_class("suggested-action");
    caja.append(&btn_crear);

    let dlg_ref = dialogo.clone();
    btn_crear.connect_clicked(move |_| {
        let id = entrada_id.text().trim().to_string();
        let titulo = entrada_titulo.text().trim().to_string();
        if !id.is_empty() {
            if let Err(err) = controlador.borrow_mut().crear_nivel(&id, &titulo) {
                controlador
                    .borrow_mut()
                    .registrar_mensaje(format!("Error al crear nivel: {err}"));
            }
            al_cambiar();
        }
        dlg_ref.close();
    });

    dialogo.set_child(Some(&caja));
    dialogo.present();
}
