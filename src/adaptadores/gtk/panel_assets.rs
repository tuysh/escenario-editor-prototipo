//! Estudio visual de "Assets y Publicación" estilo Godot + IntelliJ:
//! - Cuadrícula visual `FlowBox` con miniaturas SVG, filtros por categoría y buscador.
//! - Importación por selector múltiple o arrastrar y soltar archivos externos (`gdk::FileList`).
//! - Creación rápida de SVGs desde plantilla, ajuste de FPS con reproducción animada en vivo,
//!   colocación en mapa, asignación a selección y eliminación segura.
//! - Regeneración de `assets.json` sin colisión de préstamos `RefCell`.
//! - Selectores nativos de carpeta tanto para `Motor local` como para `Carpeta de salida`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Box as GtkBox, Button, CheckButton, DrawingArea, DropTarget, Entry, FlowBox, Label,
    Orientation, Paned, ScrolledWindow, SearchEntry, SelectionMode, SpinButton, TextView, Window,
};

use crate::adaptadores::gtk::explorador_assets::mostrar_dialogo_crear_svg_rapido;
use crate::adaptadores::gtk::selectores::{
    abrir_dialogo_importar_assets, crear_selector_de_carpeta,
};
use crate::adaptadores::gtk::svg_cairo::{crear_miniatura_asset, dibujar_escena_svg};
use crate::aplicacion::controlador::ControladorDelIde;
use crate::aplicacion::empaquetar::OpcionesDeEmpaquetado;
use crate::dominio::assets::{CategoriaDeAsset, EntradaDeAsset};
use crate::dominio::geometria::Punto2D;
use crate::dominio::mapa::ModoDeColocacionDeAsset;
use crate::dominio::svg_mini::{analizar_svg, EscenaSvg};

pub struct VistaDeAssetsYPublicacion {
    pub contenedor: GtkBox,
    flow_assets: FlowBox,
    paginas: Rc<super::paginador::Paginador>,
    buscador: SearchEntry,
    categoria_activa: Rc<Cell<CategoriaDeAsset>>,
    botones_categoria: Vec<(CategoriaDeAsset, Button)>,
    clave_seleccionada: Rc<RefCell<Option<String>>>,
    preview_grande: DrawingArea,
    escenas_preview: Rc<RefCell<Vec<EscenaSvg>>>,
    cuadro_preview: Rc<Cell<usize>>,
    lbl_detalle_titulo: Label,
    lbl_detalle_meta: Label,
    spin_fps: SpinButton,
    btn_guardar_fps: Button,
    btn_colocar_mapa: Button,
    btn_asignar_sel: Button,
    btn_eliminar_asset: Button,
    entrada_motor: Entry,
    ultimo_motor: RefCell<Option<(String, Option<String>)>>,
    entrada_salida: Entry,
    vista_reporte: TextView,
    ctrl_ref: Rc<RefCell<ControladorDelIde>>,
}

impl VistaDeAssetsYPublicacion {
    pub fn nueva(
        aplicar_borradores: Rc<dyn Fn() -> Result<(), String>>,
        ventana: &Window,
        controlador: Rc<RefCell<ControladorDelIde>>,
        al_cambiar: Rc<dyn Fn()>,
    ) -> Rc<Self> {
        let contenedor = GtkBox::new(Orientation::Vertical, 0);
        contenedor.set_hexpand(true);
        contenedor.set_vexpand(true);

        // -----------------------------------------------------------------
        // Columna izquierda/centro: Estudio Visual de Assets estilo Godot
        // -----------------------------------------------------------------
        let panel_assets = GtkBox::new(Orientation::Vertical, 0);
        panel_assets.set_hexpand(true);
        panel_assets.set_vexpand(true);

        let barra_acciones = GtkBox::new(Orientation::Horizontal, 6);
        barra_acciones.add_css_class("barra-migas");

        let btn_importar = Button::with_label("+ Importar archivos…");
        btn_importar.add_css_class("accion-ejecutar");
        let btn_nuevo_svg = Button::with_label("+ SVG");
        btn_nuevo_svg.add_css_class("accion-primaria");
        let check_comun = CheckButton::with_label("En comun/");
        check_comun.set_tooltip_text(Some(
            "Si está marcado, importa los nuevos assets a niveles/comun para compartirlos",
        ));

        let buscador = SearchEntry::new();
        buscador.set_placeholder_text(Some("Buscar recurso…"));
        buscador.set_hexpand(true);

        let boton_regenerar = Button::with_label("Regenerar assets.json");
        boton_regenerar.add_css_class("accion-primaria");

        barra_acciones.append(&btn_importar);
        barra_acciones.append(&btn_nuevo_svg);
        barra_acciones.append(&check_comun);

        barra_acciones.append(&boton_regenerar);
        panel_assets.append(&barra_acciones);

        // Barra de píldoras de filtro por categoría.
        let barra_filtros = GtkBox::new(Orientation::Horizontal, 6);
        barra_filtros.add_css_class("barra-migas");
        let mut botones_categoria = Vec::new();
        for &cat in CategoriaDeAsset::TODAS {
            let btn = Button::with_label(cat.etiqueta());
            btn.add_css_class("pildora-filtro");
            if cat == CategoriaDeAsset::Todos {
                btn.add_css_class("activa");
            }
            barra_filtros.append(&btn);
            botones_categoria.push((cat, btn));
        }
        barra_filtros.append(&buscador);
        panel_assets.append(&barra_filtros);

        // Cuadrícula de tarjetas visuales.
        let flow_assets = FlowBox::new();
        flow_assets.set_valign(gtk4::Align::Start);
        flow_assets.set_max_children_per_line(8);
        flow_assets.set_min_children_per_line(3);
        flow_assets.set_column_spacing(8);
        flow_assets.set_row_spacing(8);
        flow_assets.set_margin_top(10);
        flow_assets.set_margin_bottom(10);
        flow_assets.set_margin_start(10);
        flow_assets.set_margin_end(10);
        flow_assets.set_selection_mode(SelectionMode::None);

        let scroll_assets = ScrolledWindow::new();
        scroll_assets.set_hexpand(true);
        scroll_assets.set_vexpand(true);
        scroll_assets.set_child(Some(&flow_assets));
        panel_assets.append(&scroll_assets);
        let pie = GtkBox::new(Orientation::Vertical, 0);
        pie.add_css_class("barra-migas");
        let paginas = super::paginador::Paginador::nuevo(&pie, 24);
        panel_assets.append(&pie);

        // Panel inferior de detalle y vista previa grande (140x140).
        let panel_detalle = GtkBox::new(Orientation::Horizontal, 12);
        panel_detalle.add_css_class("panel-detalle-asset");

        let preview_grande = DrawingArea::new();
        preview_grande.set_content_width(132);
        preview_grande.set_content_height(132);

        let col_detalle_info = GtkBox::new(Orientation::Vertical, 6);
        col_detalle_info.set_hexpand(true);

        let lbl_detalle_titulo = Label::new(Some("Ningún asset seleccionado"));
        lbl_detalle_titulo.add_css_class("titulo-proyecto-tarjeta");
        lbl_detalle_titulo.set_halign(gtk4::Align::Start);

        let lbl_detalle_meta = Label::new(Some(
            "Haz clic en un asset para ver sus medidas, reproducir animación o colocarlo en el mapa.",
        ));
        lbl_detalle_meta.add_css_class("subtitulo-bienvenida");
        lbl_detalle_meta.set_halign(gtk4::Align::Start);
        lbl_detalle_meta.set_wrap(true);

        let fila_fps = GtkBox::new(Orientation::Horizontal, 6);
        let lbl_fps = Label::new(Some("FPS animación:"));
        let spin_fps = SpinButton::with_range(1.0, 60.0, 1.0);
        spin_fps.set_value(8.0);
        let btn_guardar_fps = Button::with_label("Guardar FPS");
        btn_guardar_fps.add_css_class("accion-primaria");
        fila_fps.append(&lbl_fps);
        fila_fps.append(&spin_fps);
        fila_fps.append(&btn_guardar_fps);

        let fila_acciones_asset = GtkBox::new(Orientation::Horizontal, 6);
        let btn_colocar_mapa = Button::with_label("＋ Colocar en el mapa");
        btn_colocar_mapa.add_css_class("accion-ejecutar");
        let btn_asignar_sel = Button::with_label("⇄ Asignar a selección");
        btn_asignar_sel.add_css_class("accion-primaria");
        let btn_eliminar_asset = Button::with_label("🗑 Eliminar");
        btn_eliminar_asset.add_css_class("destructive-action");
        fila_acciones_asset.append(&btn_colocar_mapa);
        fila_acciones_asset.append(&btn_asignar_sel);
        fila_acciones_asset.append(&btn_eliminar_asset);

        col_detalle_info.append(&lbl_detalle_titulo);
        col_detalle_info.append(&lbl_detalle_meta);
        col_detalle_info.append(&fila_fps);
        col_detalle_info.append(&fila_acciones_asset);

        panel_detalle.append(&preview_grande);
        panel_detalle.append(&col_detalle_info);
        panel_assets.append(&panel_detalle);

        // -----------------------------------------------------------------
        // Columna derecha: Motor local y Empaquetado con selectores de carpeta
        // -----------------------------------------------------------------
        let panel_pub = GtkBox::new(Orientation::Vertical, 8);
        panel_pub.set_width_request(365);
        panel_pub.add_css_class("panel-toolwindow");
        panel_pub.set_margin_top(8);
        panel_pub.set_margin_bottom(8);
        panel_pub.set_margin_start(10);
        panel_pub.set_margin_end(10);

        let tit_motor = Label::new(Some("MOTOR LOCAL (escenario-engine)"));
        tit_motor.add_css_class("titulo-seccion");
        tit_motor.set_halign(gtk4::Align::Start);
        panel_pub.append(&tit_motor);

        let boton_guardar_motor = Button::with_label("Guardar ruta del motor");
        let (selector_motor, entrada_motor) = super::selectores::selector_motor(ventana, &boton_guardar_motor);
        panel_pub.append(&selector_motor);
        boton_guardar_motor.add_css_class("accion-primaria");
        panel_pub.append(&boton_guardar_motor);

        let tit_emp = Label::new(Some("EMPAQUETAR PARA PUBLICAR"));
        tit_emp.add_css_class("titulo-seccion");
        tit_emp.set_halign(gtk4::Align::Start);
        panel_pub.append(&tit_emp);

        let lbl_salida = Label::new(Some("Carpeta de destino del paquete web"));
        lbl_salida.set_halign(gtk4::Align::Start);
        panel_pub.append(&lbl_salida);

        let (selector_salida, entrada_salida) = crear_selector_de_carpeta(
            ventana,
            "./publicacion",
            "Elige la carpeta donde guardar el juego empaquetado",
            "Seleccionar carpeta de publicación",
        );
        panel_pub.append(&selector_salida);

        let check_bundle = CheckButton::with_label(
            "Compilar dist/juego.js con Bun",
        );
        check_bundle.set_active(true);
        panel_pub.append(&check_bundle);

        let check_forzar = CheckButton::with_label(
            "Permitir exportar con errores de validación",
        );
        panel_pub.append(&check_forzar);

        let boton_empaquetar = Button::with_label("Empaquetar proyecto");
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

        let paned = Paned::new(Orientation::Horizontal);
        paned.set_hexpand(true);
        paned.set_vexpand(true);
        paned.set_start_child(Some(&panel_assets));
        let scroll_publicacion = ScrolledWindow::new();
        scroll_publicacion.set_min_content_width(396);
        scroll_publicacion.set_hscrollbar_policy(gtk4::PolicyType::Never);
        scroll_publicacion.set_child(Some(&panel_pub));
        paned.set_end_child(Some(&scroll_publicacion));
        paned.set_resize_start_child(true);
        paned.set_resize_end_child(false);
        paned.set_shrink_start_child(true);
        paned.set_shrink_end_child(false);
        contenedor.append(&paned);

        let categoria_activa = Rc::new(Cell::new(CategoriaDeAsset::Todos));
        let clave_seleccionada = Rc::new(RefCell::new(None));
        let escenas_preview = Rc::new(RefCell::new(Vec::new()));
        let cuadro_preview = Rc::new(Cell::new(0));

        // Dibujar vista previa grande (con soporte de múltiples cuadros animados).
        {
            let escenas = Rc::clone(&escenas_preview);
            let cuadro = Rc::clone(&cuadro_preview);
            preview_grande.set_draw_func(move |_area, cr, ancho, alto| {
                let w = ancho as f64;
                let h = alto as f64;
                cr.set_source_rgb(0.10, 0.11, 0.13);
                cr.rectangle(0.0, 0.0, w, h);
                let _ = cr.fill();
                cr.set_source_rgb(0.22, 0.24, 0.29);
                cr.rectangle(0.5, 0.5, w - 1.0, h - 1.0);
                let _ = cr.stroke();

                let lista = escenas.borrow();
                if lista.is_empty() {
                    cr.set_source_rgb(0.659, 0.600, 0.518);
                    cr.set_font_size(11.5);
                    cr.move_to(16.0, h * 0.5);
                    let _ = cr.show_text("Vista previa");
                } else {
                    let idx = cuadro.get() % lista.len();
                    dibujar_escena_svg(cr, &lista[idx], 10.0, 10.0, w - 20.0, h - 20.0, false);
                }
            });
        }

        // Animar cuadros en vista previa grande a ~4 Hz (muy liviano).
        {
            let preview_ref = preview_grande.clone();
            let escenas = Rc::clone(&escenas_preview);
            let cuadro = Rc::clone(&cuadro_preview);
            glib::timeout_add_local(std::time::Duration::from_millis(240), move || {
                if escenas.borrow().len() > 1 && preview_ref.is_mapped() {
                    cuadro.set(cuadro.get().wrapping_add(1));
                    preview_ref.queue_draw();
                }
                glib::ControlFlow::Continue
            });
        }

        let vista = Rc::new(Self {
            contenedor,
            flow_assets,
            paginas,
            buscador,
            categoria_activa,
            botones_categoria,
            clave_seleccionada,
            preview_grande,
            escenas_preview,
            cuadro_preview,
            lbl_detalle_titulo,
            lbl_detalle_meta,
            spin_fps,
            btn_guardar_fps,
            btn_colocar_mapa,
            btn_asignar_sel,
            btn_eliminar_asset,
            entrada_motor,
            ultimo_motor: RefCell::new(None),
            entrada_salida,
            vista_reporte,
            ctrl_ref: Rc::clone(&controlador),
        });

        // Soltar archivos externos directamente sobre la cuadrícula de assets.
        let drop_externo = DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
        {
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            let notificar = Rc::clone(&al_cambiar);
            let chk = check_comun.clone();
            drop_externo.connect_drop(move |_target, valor, _x, _y| {
                let Ok(lista) = valor.get::<gdk::FileList>() else {
                    return false;
                };
                let en_comun = chk.is_active();
                let mut mensajes = Vec::new();
                let mut importados = 0usize;
                for archivo in lista.files() {
                    if let Some(ruta) = archivo.path() {
                        let ruta_str = ruta.to_string_lossy().into_owned();
                        let res = {
                            ctrl.borrow_mut()
                                .importar_archivo_de_asset(&ruta_str, en_comun)
                        };
                        match res {
                            Ok(clave) => {
                                importados += 1;
                                mensajes.push(format!("✓ Importado: {clave}"));
                            }
                            Err(err) => mensajes.push(format!("✗ {err}")),
                        }
                    }
                }
                v.vista_reporte.buffer().set_text(&mensajes.join("\n"));
                notificar();
                importados > 0
            });
        }
        scroll_assets.add_controller(drop_externo);

        // Botón + Importar archivos.
        {
            let win_ref = ventana.clone();
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            let notificar = Rc::clone(&al_cambiar);
            let chk = check_comun.clone();
            btn_importar.connect_clicked(move |_| {
                let ctrl_clon = Rc::clone(&ctrl);
                let v_clon = Rc::clone(&v);
                let notif_clon = Rc::clone(&notificar);
                let en_comun = chk.is_active();
                abrir_dialogo_importar_assets(&win_ref, move |rutas| {
                    let mut mensajes = Vec::new();
                    for ruta in rutas {
                        let res = {
                            ctrl_clon
                                .borrow_mut()
                                .importar_archivo_de_asset(&ruta, en_comun)
                        };
                        match res {
                            Ok(clave) => mensajes.push(format!("✓ Importado: {clave}")),
                            Err(err) => mensajes.push(format!("✗ {err}")),
                        }
                    }
                    v_clon.vista_reporte.buffer().set_text(&mensajes.join("\n"));
                    notif_clon();
                });
            });
        }

        // Botón + SVG.
        {
            let win_ref = ventana.clone();
            let ctrl = Rc::clone(&controlador);
            let notificar = Rc::clone(&al_cambiar);
            btn_nuevo_svg.connect_clicked(move |_| {
                mostrar_dialogo_crear_svg_rapido(&win_ref, Rc::clone(&ctrl), Rc::clone(&notificar));
            });
        }

        let debil = Rc::downgrade(&vista);
        vista.paginas.conectar(Rc::new(move || {
            if let Some(v) = debil.upgrade() {
                scroll_assets.vadjustment().set_value(0.0);
                v.refrescar(&v.ctrl_ref.borrow());
            }
        }));

        // Filtros por categoría.
        for (cat, btn) in &vista.botones_categoria {
            let v = Rc::clone(&vista);
            let ctrl = Rc::clone(&controlador);
            let categoria = *cat;
            btn.connect_clicked(move |_| {
                v.paginas.reiniciar();
                v.categoria_activa.set(categoria);
                for (otra_cat, otro_btn) in &v.botones_categoria {
                    if *otra_cat == categoria {
                        otro_btn.add_css_class("activa");
                    } else {
                        otro_btn.remove_css_class("activa");
                    }
                }
                let c = ctrl.borrow();
                v.refrescar(&c);
            });
        }

        // Buscador en vivo.
        {
            let v = Rc::clone(&vista);
            let ctrl = Rc::clone(&controlador);
            vista.buscador.connect_search_changed(move |_| {
                v.paginas.reiniciar();
                let c = ctrl.borrow();
                v.refrescar(&c);
            });
        }

        // Botón Guardar FPS de animación.
        {
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            let notificar = Rc::clone(&al_cambiar);
            vista.btn_guardar_fps.connect_clicked(move |_| {
                let Some(clave) = v.clave_seleccionada.borrow().clone() else {
                    return;
                };
                let fps = v.spin_fps.value();
                let res = { ctrl.borrow_mut().actualizar_fps_de_animacion(&clave, fps) };
                match res {
                    Ok(()) => {
                        v.vista_reporte
                            .buffer()
                            .set_text(&format!("✓ FPS de \"{clave}\" actualizado a {fps}."));
                        notificar();
                    }
                    Err(err) => v.vista_reporte.buffer().set_text(&format!("✗ {err}")),
                }
            });
        }

        // Botón Colocar en el mapa.
        {
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            let notificar = Rc::clone(&al_cambiar);
            vista.btn_colocar_mapa.connect_clicked(move |_| {
                let Some(clave) = v.clave_seleccionada.borrow().clone() else {
                    return;
                };
                let res = {
                    ctrl.borrow_mut().colocar_asset_en_mapa(
                        &clave,
                        Punto2D::nuevo(480.0, 360.0),
                        ModoDeColocacionDeAsset::Automatico,
                    )
                };
                match res {
                    Ok(_) => {
                        v.vista_reporte
                            .buffer()
                            .set_text(&format!("✓ \"{clave}\" colocado en mapa.tmj."));
                        notificar();
                    }
                    Err(err) => v.vista_reporte.buffer().set_text(&format!("✗ {err}")),
                }
            });
        }

        // Botón Asignar a selección.
        {
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            let notificar = Rc::clone(&al_cambiar);
            vista.btn_asignar_sel.connect_clicked(move |_| {
                let Some(clave) = v.clave_seleccionada.borrow().clone() else {
                    return;
                };
                let res = { ctrl.borrow_mut().asignar_asset_a_seleccion(&clave) };
                match res {
                    Ok(()) => {
                        v.vista_reporte
                            .buffer()
                            .set_text(&format!("✓ \"{clave}\" asignado a la selección."));
                        notificar();
                    }
                    Err(err) => v.vista_reporte.buffer().set_text(&format!("✗ {err}")),
                }
            });
        }

        // Botón Eliminar asset.
        {
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            let notificar = Rc::clone(&al_cambiar);
            vista.btn_eliminar_asset.connect_clicked(move |_| {
                let Some(clave) = v.clave_seleccionada.borrow().clone() else {
                    return;
                };
                let res = { ctrl.borrow_mut().eliminar_asset_del_nivel(&clave) };
                match res {
                    Ok(()) => {
                        *v.clave_seleccionada.borrow_mut() = None;
                        v.vista_reporte
                            .buffer()
                            .set_text(&format!("✓ Asset \"{clave}\" eliminado."));
                        notificar();
                    }
                    Err(err) => v.vista_reporte.buffer().set_text(&format!("✗ {err}")),
                }
            });
        }

        // Regenerar manifiestos assets.json (SEGURO: libera el borrow_mut antes de refrescar).
        {
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            let notificar = Rc::clone(&al_cambiar);
            boton_regenerar.connect_clicked(move |_| {
                let resultado = { ctrl.borrow_mut().regenerar_assets_nivel_activo() };
                match resultado {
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
                let resultado = super::selectores::leer_motor(&v.entrada_motor).and_then(|ruta| {
                    let mut c = ctrl.borrow_mut();
                    c.establecer_ruta_motor_local(ruta);
                    c.guardar_todo()
                });
                v.vista_reporte.buffer().set_text(match &resultado {
                    Ok(()) => "Ruta guardada en proyecto.escenario.json.",
                    Err(error) => error,
                });
            });
        }

        // Empaquetar para publicar (SEGURO: libera el borrow_mut antes de notificar).
        {
            let ctrl = Rc::clone(&controlador);
            let v = Rc::clone(&vista);
            let notificar = Rc::clone(&al_cambiar);
            boton_empaquetar.connect_clicked(move |_| {
                let carpeta = v.entrada_salida.text().trim().to_string();
                if carpeta.is_empty() {
                    v.vista_reporte
                        .buffer()
                        .set_text("Indica una carpeta de destino para el paquete.");
                    return;
                }
                let opciones = OpcionesDeEmpaquetado {
                    carpeta_salida: carpeta,
                    intentar_compilar_bundle_estatico: check_bundle.is_active(),
                    ignorar_errores_de_validacion: check_forzar.is_active(),
                };
                let resultado = aplicar_borradores().and_then(|_| ctrl.borrow_mut().empaquetar_proyecto(&opciones));
                match resultado {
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

        let debil = Rc::downgrade(&vista);
        vista.contenedor.connect_map(move |_| {
            if let Some(v) = debil.upgrade() {
                v.refrescar(&v.ctrl_ref.borrow());
            }
        });
        let debil = Rc::downgrade(&vista);
        vista.contenedor.connect_unmap(move |_| {
            if let Some(v) = debil.upgrade() {
                v.liberar_miniaturas();
                v.escenas_preview.borrow_mut().clear();
            }
        });
        vista
    }

    fn liberar_miniaturas(&self) {
        while let Some(hijo) = self.flow_assets.first_child() {
            self.flow_assets.remove(&hijo);
        }
    }

    pub fn refrescar(self: &Rc<Self>, controlador: &ControladorDelIde) {
        if let Some(proyecto) = controlador.proyecto() {
            let clave = (proyecto.raiz.clone(), proyecto.configuracion.ruta_motor_local.clone());
            let cambio_proyecto = self.ultimo_motor.borrow().as_ref().map(|valor| &valor.0) != Some(&clave.0);
            if self.ultimo_motor.borrow().as_ref() != Some(&clave) {
                self.entrada_motor.set_text(clave.1.as_deref().unwrap_or(""));
                self.ultimo_motor.replace(Some(clave));
            }
            let salida_actual = self.entrada_salida.text();
            if cambio_proyecto || salida_actual.trim().is_empty() || salida_actual == "./publicacion" {
                self.entrada_salida
                    .set_text(&format!("{}/publicacion", proyecto.raiz.trim_end_matches('/')));
            }
        }

        self.liberar_miniaturas();
        if !self.contenedor.is_mapped() { return; }

        let Some(nivel) = controlador.nivel_activo() else {
            self.actualizar_panel_detalle(controlador, None);
            return;
        };

        let cat_activa = self.categoria_activa.get();
        let consulta = self.buscador.text().trim().to_ascii_lowercase();
        let sel_actual = self.clave_seleccionada.borrow().clone();

        let resultados: Vec<_> = nivel.assets_combinados.entradas.iter()
            .filter(|(clave, entrada)| cat_activa.incluye(entrada)
                && (consulta.is_empty() || clave.to_ascii_lowercase().contains(&consulta)))
            .collect();
        for &(clave, entrada) in &resultados[self.paginas.rango(resultados.len())] {
            let svg = if entrada.es_visual() {
                controlador.leer_svg_de_asset(clave, 0)
            } else {
                None
            };

            let tarjeta = GtkBox::new(Orientation::Vertical, 4);
            if sel_actual.as_deref() == Some(clave.as_str()) {
                tarjeta.add_css_class("tarjeta-asset-activa");
            } else {
                tarjeta.add_css_class("tarjeta-asset");
            }
            tarjeta.set_size_request(96, 110);

            let mini = crear_miniatura_asset(entrada.clone(), svg, 72);
            let lbl_clave = Label::new(Some(clave));
            lbl_clave.add_css_class("etiqueta-clave-asset");
            lbl_clave.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            lbl_clave.set_max_width_chars(12);

            let subtexto = match entrada {
                EntradaDeAsset::Imagen { ancho, alto, .. } => format!("{ancho:.0}×{alto:.0}"),
                EntradaDeAsset::Animacion { cuadros, fps, .. } => {
                    format!("{}c · {fps:.0}fps", cuadros.len())
                }
                EntradaDeAsset::Audio { .. } => "audio".to_string(),
                EntradaDeAsset::Video { .. } => "video".to_string(),
            };
            let lbl_tipo = Label::new(Some(&subtexto));
            lbl_tipo.add_css_class("insignia-tipo-asset");

            tarjeta.append(&mini);
            tarjeta.append(&lbl_clave);
            tarjeta.append(&lbl_tipo);

            // Clic para seleccionar en el estudio visual.
            let gesto = gtk4::GestureClick::new();
            let v = Rc::clone(self);
            let clave_clon = clave.clone();
            gesto.connect_pressed(move |_g, _n, _x, _y| {
                *v.clave_seleccionada.borrow_mut() = Some(clave_clon.clone());
                let c = v.ctrl_ref.borrow();
                v.refrescar(&c);
            });
            tarjeta.add_controller(gesto);

            self.flow_assets.insert(&tarjeta, -1);
        }

        self.actualizar_panel_detalle(controlador, sel_actual.as_deref());
    }

    fn actualizar_panel_detalle(&self, controlador: &ControladorDelIde, clave_opt: Option<&str>) {
        self.escenas_preview.borrow_mut().clear();
        self.cuadro_preview.set(0);

        let Some(clave) = clave_opt else {
            self.lbl_detalle_titulo.set_text("Ningún asset seleccionado");
            self.lbl_detalle_meta.set_text(
                "Haz clic en un asset o suelta archivos .svg, .mp3, .ogg, .wav, .m4a o .mp4 desde tu computadora.",
            );
            self.spin_fps.set_sensitive(false);
            self.btn_guardar_fps.set_sensitive(false);
            self.btn_colocar_mapa.set_sensitive(false);
            self.btn_asignar_sel.set_sensitive(false);
            self.btn_eliminar_asset.set_sensitive(false);
            self.preview_grande.queue_draw();
            return;
        };

        let Some(nivel) = controlador.nivel_activo() else {
            return;
        };
        let Some(entrada) = nivel.assets_combinados.entradas.get(clave) else {
            return;
        };

        self.lbl_detalle_titulo.set_text(clave);
        self.btn_eliminar_asset.set_sensitive(true);

        match entrada {
            EntradaDeAsset::Imagen {
                archivo,
                ancho,
                alto,
            } => {
                self.lbl_detalle_meta
                    .set_text(&format!("Imagen SVG • {archivo} • {ancho:.0}×{alto:.0} px"));
                if let Some(svg) = controlador.leer_svg_de_asset(clave, 0) {
                    if let Some(escena) = analizar_svg(&svg) {
                        self.escenas_preview.borrow_mut().push(escena);
                    }
                }
                self.spin_fps.set_sensitive(false);
                self.btn_guardar_fps.set_sensitive(false);
                self.btn_colocar_mapa.set_sensitive(true);
                self.btn_asignar_sel
                    .set_sensitive(controlador.elemento_seleccionado().is_some());
            }
            EntradaDeAsset::Animacion {
                cuadros,
                fps,
                ancho,
                alto,
            } => {
                self.lbl_detalle_meta.set_text(&format!(
                    "Animación SVG • {} cuadros • {fps} fps • {ancho:.0}×{alto:.0} px",
                    cuadros.len()
                ));
                let mut escenas = Vec::new();
                for idx in 0..cuadros.len() {
                    if let Some(svg) = controlador.leer_svg_de_asset(clave, idx) {
                        if let Some(escena) = analizar_svg(&svg) {
                            escenas.push(escena);
                        }
                    }
                }
                *self.escenas_preview.borrow_mut() = escenas;
                self.spin_fps.set_value(*fps);
                self.spin_fps.set_sensitive(true);
                self.btn_guardar_fps.set_sensitive(true);
                self.btn_colocar_mapa.set_sensitive(true);
                self.btn_asignar_sel
                    .set_sensitive(controlador.elemento_seleccionado().is_some());
            }
            EntradaDeAsset::Audio { archivo } => {
                self.lbl_detalle_meta
                    .set_text(&format!("Audio • {archivo} • Úsalo en `audio` o `mundo.sonidos.musica`"));
                self.spin_fps.set_sensitive(false);
                self.btn_guardar_fps.set_sensitive(false);
                self.btn_colocar_mapa.set_sensitive(false);
                self.btn_asignar_sel.set_sensitive(false);
            }
            EntradaDeAsset::Video { archivo } => {
                self.lbl_detalle_meta
                    .set_text(&format!("Video MP4 • {archivo} • Úsalo en pasos `{{ \"video\": \"{clave}\" }}`"));
                self.spin_fps.set_sensitive(false);
                self.btn_guardar_fps.set_sensitive(false);
                self.btn_colocar_mapa.set_sensitive(false);
                self.btn_asignar_sel.set_sensitive(false);
            }
        }

        self.preview_grande.queue_draw();
    }
}
