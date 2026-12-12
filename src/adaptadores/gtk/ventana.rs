//! Ventana principal, navegación por pestañas y paneles redimensionables.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::gdk;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, CheckButton, DragSource, DropDown,
    Entry, EventControllerKey, FileDialog, Label, Orientation, Paned, ScrolledWindow, SpinButton,
    Stack, StringList, TextView, Window,
};

use crate::adaptadores::gtk::bienvenida::VistaDeBienvenida;
use crate::adaptadores::gtk::editor_contenido::VistaDeContenido;
use crate::adaptadores::gtk::editor_minijuegos::VistaDeMinijuegos;
use crate::adaptadores::gtk::estilos::{GestorDeTema, VarianteDeTemaCodely};
use crate::adaptadores::gtk::explorador_assets::DockExploradorDeAssets;
use crate::adaptadores::gtk::inspector::refrescar_inspector;
use crate::adaptadores::gtk::lienzo::{crear_lienzo_mapa, EstadoDelLienzo};
use crate::adaptadores::gtk::panel_assets::VistaDeAssetsYPublicacion;
use crate::adaptadores::gtk::svg_cairo::CacheDeEscenasSvg;
use crate::aplicacion::controlador::ControladorDelIde;
use crate::dominio::geometria::Punto2D;
use crate::dominio::mapa::PiezaDePaleta;

pub fn construir_y_mostrar_ventana(
    app: &Application,
    controlador: Rc<RefCell<ControladorDelIde>>,
) {
    let gestor_tema = Rc::new(RefCell::new(GestorDeTema::instalar(
        VarianteDeTemaCodely::Codely,
    )));

    let ventana = ApplicationWindow::builder()
        .application(app)
        .title("Escenario Editor — Pardalis 3.0")
        .default_width(1360)
        .default_height(840)
        .build();

    let raiz = GtkBox::new(Orientation::Vertical, 0);

    // -----------------------------------------------------------------
    // 1. Barra superior estilo IntelliJ IDEA New UI
    // -----------------------------------------------------------------
    let barra_superior = GtkBox::new(Orientation::Horizontal, 8);
    barra_superior.add_css_class("barra-superior");

    let marca = super::estilos::emblema(32);
    marca.set_tooltip_text(Some("Escenario Editor — IDE liviano para Pardalis 3.0"));

    // Grupo de proyecto y nivel.
    let grupo_proyecto = GtkBox::new(Orientation::Horizontal, 4);
    grupo_proyecto.add_css_class("grupo-toolbar");
    let btn_proyectos = Button::with_label("Proyectos");
    btn_proyectos.set_tooltip_text(Some(
        "Volver a la ventana de bienvenida y proyectos recientes",
    ));
    let btn_abrir = Button::with_label("Abrir");
    btn_abrir.set_tooltip_text(Some("Abrir carpeta de proyecto o ejemplo de escenario-engine"));
    let btn_nuevo = Button::with_label("Nuevo");
    btn_nuevo.set_tooltip_text(Some("Crear un proyecto nuevo"));
    let combo_niveles = DropDown::new(Some(StringList::new(&[])), None::<gtk4::Expression>);
    combo_niveles.set_width_request(145);
    let btn_nuevo_nivel = Button::with_label("+");
    btn_nuevo_nivel.set_tooltip_text(Some("Agregar nuevo nivel al proyecto"));
    grupo_proyecto.append(&btn_proyectos);
    grupo_proyecto.append(&btn_abrir);
    grupo_proyecto.append(&btn_nuevo);
    let nivel = Label::new(Some("Nivel"));
    nivel.add_css_class("texto-migas");
    nivel.set_margin_start(12);
    grupo_proyecto.append(&nivel);
    grupo_proyecto.append(&combo_niveles);
    grupo_proyecto.append(&btn_nuevo_nivel);

    // Espaciador central.
    let espaciador = GtkBox::new(Orientation::Horizontal, 0);
    espaciador.set_hexpand(true);

    // Grupo de edición rápida (Guardar / Deshacer / Rehacer).
    let grupo_edicion = GtkBox::new(Orientation::Horizontal, 4);
    grupo_edicion.add_css_class("grupo-toolbar");
    let btn_guardar = Button::with_label("Guardar");
    btn_guardar.set_tooltip_text(Some("Guardar todo (Ctrl+S)"));
    let btn_deshacer = Button::from_icon_name("edit-undo-symbolic");
    btn_deshacer.set_tooltip_text(Some("Deshacer en mapa (Ctrl+Z)"));
    let btn_rehacer = Button::from_icon_name("edit-redo-symbolic");
    btn_rehacer.set_tooltip_text(Some("Rehacer en mapa (Ctrl+Shift+Z)"));
    let btn_validar = Button::with_label("Validar");
    btn_validar.set_tooltip_text(Some("Validar nivel y minijuegos"));
    grupo_edicion.append(&btn_guardar);
    grupo_edicion.append(&btn_deshacer);
    grupo_edicion.append(&btn_rehacer);
    grupo_edicion.append(&btn_validar);

    // Run Widget estilo IntelliJ (▶  Probar / Depurar / ■ Detener).
    let run_widget = GtkBox::new(Orientation::Horizontal, 4);
    run_widget.add_css_class("run-widget");
    let btn_probar = Button::with_label("▶  Probar");
    btn_probar.add_css_class("accion-ejecutar");
    btn_probar.set_tooltip_text(Some("Iniciar servidor local y abrir el juego (F5)"));
    let btn_depurar = Button::with_label("Depurar");
    btn_depurar.add_css_class("accion-depurar");
    btn_depurar.set_tooltip_text(Some("Abrir con ?depurar y cámara libre (tecla C)"));
    let btn_detener = Button::with_label("■");
    btn_detener.add_css_class("accion-detener");
    btn_detener.set_tooltip_text(Some("Detener servidor de pruebas"));
    run_widget.append(&btn_probar);
    run_widget.append(&btn_depurar);
    run_widget.append(&btn_detener);

    barra_superior.append(&marca);
    barra_superior.append(&grupo_proyecto);
    barra_superior.append(&espaciador);
    barra_superior.append(&grupo_edicion);
    barra_superior.append(&run_widget);
    raiz.append(&barra_superior);

    // -----------------------------------------------------------------
    // 2. Estado compartido y callback central de refresco
    // -----------------------------------------------------------------
    let estado_lienzo = Rc::new(RefCell::new(EstadoDelLienzo::default()));
    let cache_svg = Rc::new(CacheDeEscenasSvg::nueva());
    let stack_raiz = Stack::new();
    stack_raiz.set_hhomogeneous(false);
    stack_raiz.set_vhomogeneous(false);
    stack_raiz.set_hexpand(true);
    stack_raiz.set_vexpand(true);
    let bienvenida_slot: Rc<RefCell<Option<Rc<VistaDeBienvenida>>>> = Rc::new(RefCell::new(None));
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
    // 3. Cuerpo principal y controles de paneles
    // -----------------------------------------------------------------
    let cuerpo = GtkBox::new(Orientation::Horizontal, 0);
    cuerpo.set_hexpand(true);
    cuerpo.set_vexpand(true);

    // Las vistas y los paneles comparten una barra para dejar más espacio al mapa.
    let btn_riel_paleta = crear_boton_riel("Paleta", "Mostrar u ocultar paleta y capas", true);
    let btn_riel_inspector = crear_boton_riel("Inspector", "Mostrar u ocultar propiedades", true);
    let btn_riel_problemas = crear_boton_riel("Consola", "Problemas y consola (Alt+6)", false);

    let zona_editor = GtkBox::new(Orientation::Vertical, 0);
    zona_editor.set_hexpand(true);
    zona_editor.set_vexpand(true);

    let barra_pestanas = GtkBox::new(Orientation::Horizontal, 2);
    barra_pestanas.add_css_class("barra-pestanas");
    let tab_mapa = crear_pestana_editor("Mapa", true);
    let tab_contenido = crear_pestana_editor("Contenido", false);
    let tab_minijuegos = crear_pestana_editor("Minijuegos", false);
    let tab_assets = crear_pestana_editor("Recursos y publicación", false);
    barra_pestanas.append(&tab_mapa);
    barra_pestanas.append(&tab_contenido);
    barra_pestanas.append(&tab_minijuegos);
    barra_pestanas.append(&tab_assets);
    let espacio = GtkBox::new(Orientation::Horizontal, 0);
    espacio.set_hexpand(true);
    barra_pestanas.append(&espacio);
    barra_pestanas.append(&btn_riel_paleta);
    barra_pestanas.append(&btn_riel_inspector);
    barra_pestanas.append(&btn_riel_problemas);
    zona_editor.append(&barra_pestanas);

    let stack_vistas = Stack::new();
    stack_vistas.set_hhomogeneous(false);
    stack_vistas.set_vhomogeneous(false);
    stack_vistas.set_hexpand(true);
    stack_vistas.set_vexpand(true);

    // --- Vista 1: Mapa Visual con Paned redimensionables ---
    let lienzo = crear_lienzo_mapa(
        Rc::clone(&controlador),
        Rc::clone(&estado_lienzo),
        Rc::clone(&cache_svg),
        Rc::clone(&disparar_refresco),
    );
    let obtener_centro_mapa: Rc<dyn Fn() -> Punto2D> = {
        let area = lienzo.clone();
        let est = Rc::clone(&estado_lienzo);
        Rc::new(move || est.borrow().pantalla_a_mapa(area.width() as f64 / 2.0, area.height() as f64 / 2.0))
    };

    // Tool Window izquierda: Paleta + Capas arriba y Assets estilo Godot abajo.
    let toolwindow_paleta = GtkBox::new(Orientation::Vertical, 0);
    toolwindow_paleta.add_css_class("panel-toolwindow");
    toolwindow_paleta.set_width_request(258);

    let (cab_paleta, btn_ocultar_paleta) = crear_cabecera_toolwindow("Paleta", "Arrastra al mapa");
    toolwindow_paleta.append(&cab_paleta);

    let contenido_paleta = GtkBox::new(Orientation::Vertical, 3);
    contenido_paleta.set_margin_top(6);
    contenido_paleta.set_margin_bottom(8);
    contenido_paleta.set_margin_start(8);
    contenido_paleta.set_margin_end(8);

    let lbl_piezas = Label::new(Some("PIEZAS DEL ESCENARIO"));
    lbl_piezas.add_css_class("titulo-seccion");
    lbl_piezas.set_halign(gtk4::Align::Start);
    contenido_paleta.append(&lbl_piezas);

    for &pieza in PiezaDePaleta::TODAS {
        let boton = Button::new();
        let fila = GtkBox::new(Orientation::Horizontal, 8);
        let nombre = Label::new(Some(pieza.etiqueta()));
        nombre.set_hexpand(true);
        nombre.set_xalign(0.0);
        let asa = Label::new(Some("⠿"));
        asa.add_css_class("texto-migas");
        fila.append(&nombre);
        fila.append(&asa);
        boton.set_child(Some(&fila));
        boton.add_css_class("pieza-paleta");
        boton.add_css_class(clase_css_pieza(pieza));

        let fuente_arrastre = DragSource::new();
        fuente_arrastre.set_actions(gdk::DragAction::COPY);
        let clave_drag = pieza.clave_drag().to_string();
        fuente_arrastre.connect_prepare(move |_src, _x, _y| {
            let valor = glib::Value::from(&clave_drag);
            Some(gdk::ContentProvider::for_value(&valor))
        });
        boton.add_controller(fuente_arrastre);

        let ctrl = Rc::clone(&controlador);
        let centro_actual = Rc::clone(&obtener_centro_mapa);
        let notificar = Rc::clone(&disparar_refresco);
        boton.connect_clicked(move |_| {
            let centro = centro_actual();
            let agregado = {
                ctrl.borrow_mut()
                    .soltar_pieza_en_mapa(pieza, centro)
                    .is_some()
            };
            if agregado {
                notificar();
            }
        });
        contenido_paleta.append(&boton);
    }

    let lbl_capas = Label::new(Some("CAPAS VISIBLES"));
    lbl_capas.add_css_class("titulo-seccion");
    lbl_capas.set_halign(gtk4::Align::Start);
    contenido_paleta.append(&lbl_capas);

    agregar_toggle_capa(&contenido_paleta, "piso (caminable)", Rc::clone(&controlador), Rc::clone(&disparar_refresco), |v, a| v.piso = a);
    agregar_toggle_capa(&contenido_paleta, "decorado", Rc::clone(&controlador), Rc::clone(&disparar_refresco), |v, a| v.decorado = a);
    agregar_toggle_capa(&contenido_paleta, "telones", Rc::clone(&controlador), Rc::clone(&disparar_refresco), |v, a| v.telones = a);
    agregar_toggle_capa(&contenido_paleta, "npcs", Rc::clone(&controlador), Rc::clone(&disparar_refresco), |v, a| v.npcs = a);
    agregar_toggle_capa(&contenido_paleta, "interaccion", Rc::clone(&controlador), Rc::clone(&disparar_refresco), |v, a| v.interaccion = a);

    let scroll_paleta = ScrolledWindow::new();
    scroll_paleta.set_vexpand(true);
    scroll_paleta.set_child(Some(&contenido_paleta));

    let dock_assets = DockExploradorDeAssets::nuevo(
        ventana.upcast_ref::<Window>(),
        Rc::clone(&controlador),
        Rc::clone(&obtener_centro_mapa),
        Rc::clone(&disparar_refresco),
    );
    let caja_dock_assets = GtkBox::new(Orientation::Vertical, 2);
    caja_dock_assets.set_vexpand(true);
    let lbl_dock_assets = Label::new(Some("RECURSOS DEL NIVEL"));
    lbl_dock_assets.add_css_class("titulo-seccion");
    lbl_dock_assets.set_halign(gtk4::Align::Start);
    lbl_dock_assets.set_margin_top(6);
    lbl_dock_assets.set_margin_start(8);
    caja_dock_assets.append(&lbl_dock_assets);
    caja_dock_assets.append(&dock_assets.contenedor);

    let paned_paleta = Paned::new(Orientation::Vertical);
    paned_paleta.set_start_child(Some(&scroll_paleta));
    paned_paleta.set_end_child(Some(&caja_dock_assets));
    paned_paleta.set_resize_start_child(false);
    paned_paleta.set_resize_end_child(true);
    paned_paleta.set_shrink_start_child(true);
    paned_paleta.set_shrink_end_child(false);
    paned_paleta.set_position(275);
    paned_paleta.set_vexpand(true);
    toolwindow_paleta.append(&paned_paleta);

    // Área central del mapa: barra de migas + controles de zoom + lienzo Cairo.
    let area_mapa = GtkBox::new(Orientation::Vertical, 0);
    area_mapa.set_hexpand(true);
    area_mapa.set_vexpand(true);

    let barra_migas = GtkBox::new(Orientation::Horizontal, 6);
    barra_migas.add_css_class("barra-migas");
    let lbl_migas = Label::new(Some("Sin proyecto › mapa.tmj"));
    lbl_migas.add_css_class("texto-migas");
    lbl_migas.set_hexpand(true);
    lbl_migas.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    lbl_migas.set_halign(gtk4::Align::Start);

    let btn_zoom_menos = Button::with_label("−");
    let btn_zoom_mas = Button::with_label("+");
    let btn_centrar = Button::with_label("Ajustar");
    let lbl_grid = Label::new(Some("Rejilla"));
    lbl_grid.add_css_class("texto-migas");
    let spin_grid = SpinButton::with_range(0.0, 128.0, 5.0);
    spin_grid.set_value(10.0);
    spin_grid.set_tooltip_text(Some("Paso de ajuste a cuadrícula en píxeles"));

    barra_migas.append(&lbl_migas);
    barra_migas.append(&btn_zoom_menos);
    barra_migas.append(&btn_zoom_mas);
    barra_migas.append(&btn_centrar);
    barra_migas.append(&lbl_grid);
    barra_migas.append(&spin_grid);

    {
        let est = Rc::clone(&estado_lienzo);
        let l = lienzo.clone();
        btn_zoom_mas.connect_clicked(move |_| {
            est.borrow_mut().ajustar_zoom(1.2, l.width(), l.height());
            l.queue_draw();
        });
    }
    {
        let est = Rc::clone(&estado_lienzo);
        let l = lienzo.clone();
        btn_zoom_menos.connect_clicked(move |_| {
            est.borrow_mut().ajustar_zoom(1.0 / 1.2, l.width(), l.height());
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

    area_mapa.append(&barra_migas);
    area_mapa.append(&lienzo);

    // Tool Window derecha: Inspector de Propiedades.
    let toolwindow_inspector = GtkBox::new(Orientation::Vertical, 0);
    toolwindow_inspector.add_css_class("panel-toolwindow");
    toolwindow_inspector.set_width_request(280);
    let (cab_inspector, btn_ocultar_inspector) = crear_cabecera_toolwindow("Inspector", "");
    toolwindow_inspector.append(&cab_inspector);

    let caja_inspector = GtkBox::new(Orientation::Vertical, 6);
    caja_inspector.add_css_class("inspector");
    let scroll_inspector = ScrolledWindow::new();
    scroll_inspector.set_vexpand(true);
    scroll_inspector.set_min_content_width(250);
    scroll_inspector.set_min_content_height(120);
    scroll_inspector.set_child(Some(&caja_inspector));
    toolwindow_inspector.append(&scroll_inspector);

    // Paned anidados: [Paleta | [Lienzo | Inspector]].
    let paned_centro_der = Paned::new(Orientation::Horizontal);
    paned_centro_der.set_start_child(Some(&area_mapa));
    paned_centro_der.set_end_child(Some(&toolwindow_inspector));
    paned_centro_der.set_resize_start_child(true);
    paned_centro_der.set_resize_end_child(false);
    paned_centro_der.set_shrink_start_child(true);
    paned_centro_der.set_shrink_end_child(false);

    let paned_mapa = Paned::new(Orientation::Horizontal);
    paned_mapa.set_start_child(Some(&toolwindow_paleta));
    paned_mapa.set_end_child(Some(&paned_centro_der));
    paned_mapa.set_resize_start_child(false);
    paned_mapa.set_resize_end_child(true);
    paned_mapa.set_shrink_start_child(false);
    paned_mapa.set_shrink_end_child(true);
    paned_mapa.set_position(265);

    // --- Vistas 2, 3 y 4 ---
    let vista_contenido = VistaDeContenido::nueva(
        Rc::clone(&controlador),
        Rc::clone(&disparar_refresco),
    );
    let vista_minijuegos = VistaDeMinijuegos::nueva(
        Rc::clone(&controlador),
        Rc::clone(&disparar_refresco),
    );
    let aplicar_borradores: Rc<dyn Fn() -> Result<(), String>> = {
        let ctrl = controlador.clone();
        let contenido = vista_contenido.clone();
        let minijuegos = vista_minijuegos.clone();
        Rc::new(move || {
            let mut c = ctrl.borrow_mut();
            contenido.aplicar_pendiente(&mut c)?;
            minijuegos.guardar_pendiente(&mut c)
        })
    };
    let vista_assets = VistaDeAssetsYPublicacion::nueva(
        aplicar_borradores.clone(),
        ventana.upcast_ref::<Window>(),
        Rc::clone(&controlador),
        Rc::clone(&disparar_refresco),
    );

    stack_vistas.add_named(&paned_mapa, Some("mapa"));
    stack_vistas.add_named(&vista_contenido.contenedor, Some("contenido"));
    stack_vistas.add_named(&vista_minijuegos.contenedor, Some("minijuegos"));
    stack_vistas.add_named(&vista_assets.contenedor, Some("assets"));
    stack_vistas.set_visible_child_name("mapa");
    zona_editor.append(&stack_vistas);

    // -----------------------------------------------------------------
    // 5. Panel inferior (Tool Window: Problemas y Consola) dentro de Paned vertical
    // -----------------------------------------------------------------
    let toolwindow_inferior = GtkBox::new(Orientation::Vertical, 0);
    toolwindow_inferior.add_css_class("panel-toolwindow");
    let (cab_inferior, btn_ocultar_inferior) =
        crear_cabecera_toolwindow("Problemas y Consola", "validación en tiempo real");
    toolwindow_inferior.append(&cab_inferior);

    let vista_consola = TextView::new();
    vista_consola.set_editable(false);
    vista_consola.set_monospace(true);
    vista_consola.set_wrap_mode(gtk4::WrapMode::WordChar);
    vista_consola.add_css_class("consola-texto");
    vista_consola.set_left_margin(10);
    vista_consola.set_right_margin(10);
    vista_consola.set_top_margin(6);
    vista_consola.set_bottom_margin(6);
    let scroll_consola = ScrolledWindow::new();
    scroll_consola.set_vexpand(true);
    scroll_consola.set_min_content_height(110);
    scroll_consola.set_child(Some(&vista_consola));
    toolwindow_inferior.append(&scroll_consola);

    let paned_vertical = Paned::new(Orientation::Vertical);
    paned_vertical.set_hexpand(true);
    paned_vertical.set_vexpand(true);
    paned_vertical.set_start_child(Some(&zona_editor));
    paned_vertical.set_end_child(Some(&toolwindow_inferior));
    paned_vertical.set_resize_start_child(true);
    paned_vertical.set_shrink_start_child(false);
    paned_vertical.set_resize_end_child(false);
    paned_vertical.set_position(610);

    cuerpo.append(&paned_vertical);
    toolwindow_inferior.set_visible(false);
    raiz.append(&cuerpo);

    // -----------------------------------------------------------------
    // 6. Barra de estado inferior estilo IntelliJ IDEA
    // -----------------------------------------------------------------
    let barra_estado = GtkBox::new(Orientation::Horizontal, 10);
    barra_estado.add_css_class("barra-estado");

    let lbl_estado_proyecto = Label::new(Some("Sin proyecto abierto"));
    lbl_estado_proyecto.add_css_class("texto-estado");
    lbl_estado_proyecto.set_hexpand(true);
    lbl_estado_proyecto.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    lbl_estado_proyecto.set_halign(gtk4::Align::Start);

    let btn_estado_problemas = Button::with_label("Sin problemas");
    btn_estado_problemas.add_css_class("boton-estado");
    btn_estado_problemas.set_tooltip_text(Some("Mostrar u ocultar panel de Problemas (Alt+6)"));

    let lbl_estado_servidor = Label::new(Some("Servidor inactivo"));
    lbl_estado_servidor.add_css_class("texto-estado");

    let btn_tema = Button::with_label("Tema: Codely");
    btn_tema.add_css_class("boton-estado");
    btn_tema.set_tooltip_text(Some("Cambiar variante de Codely Theme (Codely / Dark / Blue)"));

    let lbl_estado_ram = Label::new(Some("RAM —"));
    lbl_estado_ram.add_css_class("insignia-ram");
    lbl_estado_ram.set_tooltip_text(Some("Memoria residente (RSS) usada por este proceso"));

    barra_estado.append(&lbl_estado_proyecto);
    barra_estado.append(&btn_estado_problemas);
    barra_estado.append(&lbl_estado_servidor);
    barra_estado.append(&btn_tema);
    barra_estado.append(&lbl_estado_ram);
    raiz.append(&barra_estado);

    // -----------------------------------------------------------------
    // 7. Cambio de pestañas y toggles de Tool Windows (estilo IntelliJ)
    // -----------------------------------------------------------------
    let cambiar_vista: Rc<dyn Fn(&str)> = {
        let stack = stack_vistas.clone();
        let tabs = [
            ("mapa", tab_mapa.clone()),
            ("contenido", tab_contenido.clone()),
            ("minijuegos", tab_minijuegos.clone()),
            ("assets", tab_assets.clone()),
        ];
        let paleta = btn_riel_paleta.clone();
        let inspector = btn_riel_inspector.clone();
        Rc::new(move |nombre: &str| {
            stack.set_visible_child_name(nombre);
            paleta.set_visible(nombre == "mapa");
            inspector.set_visible(nombre == "mapa");
            for (clave, tab) in &tabs {
                if *clave == nombre {
                    tab.add_css_class("activa");
                } else {
                    tab.remove_css_class("activa");
                }
            }
        })
    };

    for (nombre, tab, atajo) in [
        ("mapa", &tab_mapa, "Alt+1"),
        ("contenido", &tab_contenido, "Alt+2"),
        ("minijuegos", &tab_minijuegos, "Alt+3"),
        ("assets", &tab_assets, "Alt+4"),
    ] {
        tab.set_tooltip_text(Some(atajo));
        let cambiar = Rc::clone(&cambiar_vista);
        tab.connect_clicked(move |_| cambiar(nombre));
    }

    // Toggles de Tool Windows (Paleta, Inspector, Problemas).
    conectar_toggle_panel(&btn_riel_paleta, &btn_ocultar_paleta, &toolwindow_paleta);
    conectar_toggle_panel(&btn_riel_inspector, &btn_ocultar_inspector, &toolwindow_inspector);
    conectar_toggle_panel(&btn_riel_problemas, &btn_ocultar_inferior, &toolwindow_inferior);
    {
        let panel_ref = toolwindow_inferior.clone();
        let riel_ref = btn_riel_problemas.clone();
        btn_estado_problemas.connect_clicked(move |_| {
            let nuevo = !panel_ref.is_visible();
            panel_ref.set_visible(nuevo);
            if nuevo {
                riel_ref.add_css_class("activo");
            } else {
                riel_ref.remove_css_class("activo");
            }
        });
    }

    // Alternador instantáneo de variantes de Codely Theme sincronizado entre editor y bienvenida.
    let alternar_tema: Rc<dyn Fn()> = {
        let tema_ref = Rc::clone(&gestor_tema);
        let est_lienzo = Rc::clone(&estado_lienzo);
        let lienzo_ref = lienzo.clone();
        let btn_ref = btn_tema.clone();
        let ctrl_ref = Rc::clone(&controlador);
        let b_slot = Rc::clone(&bienvenida_slot);
        Rc::new(move || {
            let siguiente = tema_ref.borrow().variante().siguiente();
            tema_ref.borrow_mut().cambiar_a(siguiente);
            est_lienzo.borrow_mut().tema = siguiente;
            btn_ref.set_label(&format!("Tema: {}", siguiente.etiqueta()));
            lienzo_ref.queue_draw();
            let ram = { ctrl_ref.borrow().ram_actual_en_mb() };
            if let Some(bienvenida) = b_slot.borrow().as_ref() {
                bienvenida.actualizar_tema_y_ram(siguiente.etiqueta(), ram);
            }
        })
    };
    {
        let cb_tema = Rc::clone(&alternar_tema);
        btn_tema.connect_clicked(move |_| cb_tema());
    }

    let al_entrar_al_editor: Rc<dyn Fn()> = {
        let stack_ref = stack_raiz.clone();
        let notificar = Rc::clone(&disparar_refresco);
        Rc::new(move || {
            stack_ref.set_visible_child_name("editor");
            notificar();
        })
    };

    let vista_bienvenida = VistaDeBienvenida::nueva(
        ventana.upcast_ref::<Window>(),
        Rc::clone(&controlador),
        Rc::clone(&al_entrar_al_editor),
        Rc::clone(&alternar_tema),
    );
    *bienvenida_slot.borrow_mut() = Some(Rc::clone(&vista_bienvenida));
    stack_raiz.add_named(&vista_bienvenida.contenedor, Some("bienvenida"));
    stack_raiz.add_named(&raiz, Some("editor"));

    // -----------------------------------------------------------------
    // 8. Función maestra de refresco de toda la ventana (sin colisión RefCell)
    // -----------------------------------------------------------------
    let bloqueando_combo = Rc::new(RefCell::new(false));
    let ids_en_combo: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let en_refresco = Rc::new(Cell::new(false));

    {
        let ctrl = Rc::clone(&controlador);
        let cache_ref = Rc::clone(&cache_svg);
        let lienzo_ref = lienzo.clone();
        let inspector_ref = caja_inspector.clone();
        let dock_ref = Rc::clone(&dock_assets);
        let centro_mapa_ref = Rc::clone(&obtener_centro_mapa);
        let v_cont = Rc::clone(&vista_contenido);
        let v_mini = Rc::clone(&vista_minijuegos);
        let v_assets = Rc::clone(&vista_assets);
        let consola_ref = vista_consola.clone();
        let lbl_proy = lbl_estado_proyecto.clone();
        let lbl_migas_ref = lbl_migas.clone();
        let btn_prob = btn_estado_problemas.clone();
        let lbl_srv = lbl_estado_servidor.clone();
        let lbl_ram = lbl_estado_ram.clone();
        let combo_ref = combo_niveles.clone();
        let bloq = Rc::clone(&bloqueando_combo);
        let ids_ref = Rc::clone(&ids_en_combo);
        let btn_desh = btn_deshacer.clone();
        let btn_reh = btn_rehacer.clone();
        let btn_det = btn_detener.clone();
        let notificar_interno = Rc::clone(&disparar_refresco);
        let vb_ref = Rc::clone(&vista_bienvenida);
        let tema_ref = Rc::clone(&gestor_tema);
        let entrar_ref = Rc::clone(&al_entrar_al_editor);
        let en_ref = Rc::clone(&en_refresco);

        *refresco_callback.borrow_mut() = Some(Rc::new(move || {
            if en_ref.get() {
                return;
            }
            en_ref.set(true);

            cache_ref.limpiar();
            lienzo_ref.queue_draw();
            refrescar_inspector(
                &inspector_ref,
                Rc::clone(&ctrl),
                Rc::clone(&notificar_interno),
            );
            dock_ref.refrescar(
                Rc::clone(&ctrl),
                Rc::clone(&centro_mapa_ref),
                Rc::clone(&notificar_interno),
            );

            // Recolectamos todos los datos de solo lectura antes de tocar widgets o listas.
            let (
                puede_desh,
                puede_reh,
                ids,
                indice_activo,
                lineas,
                errores,
                advertencias,
                texto_proy,
                texto_migas,
                url_servidor,
                ram_mb,
            ) = {
                let c = ctrl.borrow();
                v_cont.refrescar(&c);
                v_mini.refrescar(&c);
                v_assets.refrescar(&c);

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

                let mut lineas = Vec::new();
                let val = c.ultima_validacion();
                let errores = val.errores().count();
                let advertencias = val.advertencias().count();
                if val.problemas.is_empty() {
                    lineas.push("✓ Sin errores ni advertencias de validación.".to_string());
                } else {
                    for p in &val.problemas {
                        lineas.push(p.formatear());
                    }
                }
                if !c.mensajes_de_consola().is_empty() {
                    lineas.push("─── Registro del IDE ───".to_string());
                    for msg in c.mensajes_de_consola().iter().rev().take(8).rev() {
                        lineas.push(msg.clone());
                    }
                }

                let (texto_proy, texto_migas) = if let Some(proyecto) = c.proyecto() {
                    let nivel_txt = c.id_nivel_activo().unwrap_or("—");
                    let proy_str = format!(
                        "{} › {}  ({})",
                        proyecto.configuracion.titulo, nivel_txt, proyecto.raiz
                    );
                    let migas_str = if let Some(nivel) = c.nivel_activo() {
                        format!(
                            "{} › {} › {}",
                            proyecto.configuracion.titulo,
                            nivel.id,
                            nivel.ruta_mapa()
                        )
                    } else {
                        format!("{} › mapa.tmj", proyecto.configuracion.titulo)
                    };
                    (proy_str, migas_str)
                } else {
                    (
                        "Sin proyecto abierto".to_string(),
                        "Sin proyecto › mapa.tmj".to_string(),
                    )
                };

                (
                    c.puede_deshacer_mapa(),
                    c.puede_rehacer_mapa(),
                    ids,
                    indice_activo,
                    lineas,
                    errores,
                    advertencias,
                    texto_proy,
                    texto_migas,
                    c.estado_servidor().map(|srv| srv.url_base.clone()),
                    c.ram_actual_en_mb(),
                )
            };

            btn_desh.set_sensitive(puede_desh);
            btn_reh.set_sensitive(puede_reh);

            *bloq.borrow_mut() = true;
            if *ids_ref.borrow() != ids {
                let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
                combo_ref.set_model(Some(&StringList::new(&refs)));
                *ids_ref.borrow_mut() = ids;
            }
            if combo_ref.selected() != indice_activo && !ids_ref.borrow().is_empty() {
                combo_ref.set_selected(indice_activo);
            }
            *bloq.borrow_mut() = false;

            consola_ref.buffer().set_text(&lineas.join("\n"));
            lbl_proy.set_text(&texto_proy);
            lbl_migas_ref.set_text(&texto_migas);

            btn_prob.remove_css_class("insignia-ok");
            btn_prob.remove_css_class("insignia-error");
            btn_prob.remove_css_class("insignia-advertencia");
            if errores > 0 {
                btn_prob.set_label(&format!("{errores} errores   ·   {advertencias} avisos"));
                btn_prob.add_css_class("insignia-error");
            } else if advertencias > 0 {
                btn_prob.set_label(&format!("0 errores   ·   {advertencias} avisos"));
                btn_prob.add_css_class("insignia-advertencia");
            } else {
                btn_prob.set_label("Sin problemas");
                btn_prob.add_css_class("insignia-ok");
            }

            lbl_srv.remove_css_class("insignia-ok");
            if let Some(url) = url_servidor {
                lbl_srv.set_text(&format!("● {url}"));
                lbl_srv.add_css_class("insignia-ok");
                btn_det.set_sensitive(true);
            } else {
                lbl_srv.set_text("Servidor inactivo");
                btn_det.set_sensitive(false);
            }

            if let Some(mb) = ram_mb {
                lbl_ram.set_text(&format!("RAM {:.1} MB", mb));
            }
            let etiqueta_tema = tema_ref.borrow().variante().etiqueta();
            vb_ref.actualizar_tema_y_ram(etiqueta_tema, ram_mb);
            vb_ref.refrescar_lista(Rc::clone(&ctrl), Rc::clone(&entrar_ref));

            en_ref.set(false);
        }));
    }

    // -----------------------------------------------------------------
    // 9. Conectar acciones de barra superior y atajos de teclado IntelliJ
    // -----------------------------------------------------------------
    {
        let ctrl = Rc::clone(&controlador);
        let notificar = Rc::clone(&disparar_refresco);
        let bloq = Rc::clone(&bloqueando_combo);
        let ids_ref = Rc::clone(&ids_en_combo);
        let contenido = vista_contenido.clone();
        let padre = ventana.downgrade();
        combo_niveles.connect_selected_notify(move |combo| {
            if *bloq.borrow() {
                return;
            }
            let idx = combo.selected() as usize;
            let id = ids_ref.borrow().get(idx).cloned();
            if let Some(id) = id {
                if ctrl.borrow().id_nivel_activo() == Some(id.as_str()) {
                    return;
                }
                let aplicar = contenido.aplicar_pendiente(&mut ctrl.borrow_mut());
                if let Err(error) = aplicar {
                    notificar();
                    if let Some(ventana) = padre.upgrade() {
                        mostrar_error(&ventana, &error);
                    }
                    return;
                }
                let seleccionado = { ctrl.borrow_mut().seleccionar_nivel(&id).is_ok() };
                if seleccionado {
                    notificar();
                }
            }
        });
    }

    let cambios_pendientes: Rc<dyn Fn() -> bool> = {
        let ctrl = controlador.clone();
        let contenido = vista_contenido.clone();
        let mini = vista_minijuegos.clone();
        Rc::new(move || contenido.pendiente() || mini.pendiente() ||
            ctrl.borrow().proyecto().is_some_and(|p| p.niveles.values().any(|n| n.modificado)))
    };
    {
        let cambios = cambios_pendientes.clone();
        ventana.connect_close_request(move |win| {
            if !cambios() { return glib::Propagation::Proceed; }
            let dialogo = gtk4::AlertDialog::builder()
                .message("Hay cambios sin guardar")
                .buttons(["Volver al editor", "Descartar y cerrar"])
                .cancel_button(0).default_button(0).build();
            let padre = win.downgrade();
            dialogo.choose(Some(win), None::<&gio::Cancellable>, move |respuesta| {
                if let (Ok(1), Some(win)) = (respuesta, padre.upgrade()) { win.destroy(); }
            });
            glib::Propagation::Stop
        });
    }
    let puede_salir = {
        let padre = ventana.downgrade();
        move || {
            if !cambios_pendientes() { return true; }
            if let Some(win) = padre.upgrade() {
                mostrar_error(&win, "Guarda los cambios con Ctrl+S antes de cambiar de proyecto.");
            }
            false
        }
    };
    {
        let stack_ref = stack_raiz.clone();
        let vb = Rc::clone(&vista_bienvenida);
        let ctrl = Rc::clone(&controlador);
        let entrar = Rc::clone(&al_entrar_al_editor);
        let comprobar = puede_salir.clone();
        btn_proyectos.connect_clicked(move |_| {
            if !comprobar() { return; }
            vb.refrescar_lista(Rc::clone(&ctrl), Rc::clone(&entrar));
            vb.mostrar_pagina("recientes");
            stack_ref.set_visible_child_name("bienvenida");
        });
    }

    {
        let stack_ref = stack_raiz.clone();
        let vb = Rc::clone(&vista_bienvenida);
        let ctrl = Rc::clone(&controlador);
        let entrar = Rc::clone(&al_entrar_al_editor);
        let comprobar = puede_salir.clone();
        btn_nuevo.connect_clicked(move |_| {
            if !comprobar() { return; }
            vb.refrescar_lista(Rc::clone(&ctrl), Rc::clone(&entrar));
            vb.mostrar_pagina("nuevo");
            stack_ref.set_visible_child_name("bienvenida");
        });
    }

    {
        let ctrl = Rc::clone(&controlador);
        let notificar = Rc::clone(&disparar_refresco);
        let win_ref = ventana.clone();
        let stack_ref = stack_raiz.clone();
        let comprobar = puede_salir.clone();
        btn_abrir.connect_clicked(move |_| {
            if !comprobar() { return; }
            let dialogo = FileDialog::builder()
                .title("Abrir carpeta de proyecto o ejemplo de escenario-engine")
                .build();
            let ctrl_clon = Rc::clone(&ctrl);
            let notif_clon = Rc::clone(&notificar);
            let stack_clon = stack_ref.clone();
            dialogo.select_folder(Some(&win_ref), None::<&gio::Cancellable>, move |res| {
                if let Ok(archivo) = res {
                    if let Some(ruta) = archivo.path() {
                        let ruta_str = ruta.to_string_lossy().into_owned();
                        let res_abrir = { ctrl_clon.borrow_mut().abrir_proyecto(&ruta_str) };
                        match res_abrir {
                            Ok(()) => {
                                stack_clon.set_visible_child_name("editor");
                            }
                            Err(err) => {
                                ctrl_clon
                                    .borrow_mut()
                                    .registrar_mensaje(format!("Error al abrir proyecto: {err}"));
                            }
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
        let aplicar = aplicar_borradores.clone();
        let padre = ventana.downgrade();
        btn_guardar.connect_clicked(move |_| {
            let res = aplicar().and_then(|_| ctrl.borrow_mut().guardar_todo());
            if let Err(err) = res {
                ctrl.borrow_mut()
                    .registrar_mensaje(format!("Error al guardar: {err}"));
                if let Some(win) = padre.upgrade() { mostrar_error(&win, &err); }
            }
            notificar();
        });
    }

    {
        let ctrl = Rc::clone(&controlador);
        let notificar = Rc::clone(&disparar_refresco);
        let win_ref = ventana.clone();
        let contenido = vista_contenido.clone();
        btn_nuevo_nivel.connect_clicked(move |_| {
            if let Err(err) = contenido.aplicar_pendiente(&mut ctrl.borrow_mut()) {
                mostrar_error(&win_ref, &err);
                return;
            }
            mostrar_dialogo_nuevo_nivel(&win_ref, Rc::clone(&ctrl), Rc::clone(&notificar));
        });
    }

    {
        let ctrl = Rc::clone(&controlador);
        let notificar = Rc::clone(&disparar_refresco);
        btn_deshacer.connect_clicked(move |_| {
            let hecho = { ctrl.borrow_mut().deshacer_mapa() };
            if hecho {
                notificar();
            }
        });
    }
    {
        let ctrl = Rc::clone(&controlador);
        let notificar = Rc::clone(&disparar_refresco);
        btn_rehacer.connect_clicked(move |_| {
            let hecho = { ctrl.borrow_mut().rehacer_mapa() };
            if hecho {
                notificar();
            }
        });
    }
    {
        let ctrl = Rc::clone(&controlador);
        let notificar = Rc::clone(&disparar_refresco);
        let consola = toolwindow_inferior.clone();
        let mostrar = btn_riel_problemas.clone();
        btn_validar.connect_clicked(move |_| {
            if !consola.is_visible() {
                mostrar.emit_clicked();
            }
            let res = { ctrl.borrow_mut().validar_nivel_activo() };
            {
                ctrl.borrow_mut().registrar_mensaje(format!(
                    "Validación terminada: {} error(es), {} advertencia(s).",
                    res.errores().count(),
                    res.advertencias().count()
                ));
            }
            notificar();
        });
    }
    for (boton, depurar) in [(&btn_probar, false), (&btn_depurar, true)] {
        let ctrl = Rc::clone(&controlador);
        let notificar = Rc::clone(&disparar_refresco);
        let cambiar = Rc::clone(&cambiar_vista);
        let padre = ventana.downgrade();
        let aplicar = aplicar_borradores.clone();
        boton.connect_clicked(move |_| {
            let resultado = aplicar().and_then(|_| ctrl.borrow_mut().ejecutar_prueba(depurar));
            if let Err(error) = resultado {
                ctrl.borrow_mut().registrar_mensaje(format!("Error al iniciar prueba: {error}"));
                if ctrl.borrow().proyecto().is_some_and(|p| p.configuracion.ruta_motor_local.is_none()) {
                    cambiar("assets");
                }
                if let Some(ventana) = padre.upgrade() {
                    gtk4::AlertDialog::builder()
                        .message("No se pudo iniciar el juego")
                        .detail(error.chars().take(600).collect::<String>())
                        .build()
                        .show(Some(&ventana));
                }
            }
            notificar();
        });
    }
    {
        let ctrl = Rc::clone(&controlador);
        let notificar = Rc::clone(&disparar_refresco);
        btn_detener.connect_clicked(move |_| {
            let _ = { ctrl.borrow_mut().detener_prueba() };
            notificar();
        });
    }

    // Atajos de teclado rápidos (sin consumo extra de RAM).
    let control_teclas = EventControllerKey::new();
    {
        let ctrl = Rc::clone(&controlador);
        let notificar = Rc::clone(&disparar_refresco);
        let probar = btn_probar.clone();
        let guardar = btn_guardar.clone();
        let cambiar = Rc::clone(&cambiar_vista);
        let panel_inf = toolwindow_inferior.clone();
        let riel_inf = btn_riel_problemas.clone();
        let vistas = stack_vistas.clone();
        control_teclas.connect_key_pressed(move |_ec, tecla, _codigo, modifs| {
            let ctrl_pulsado = modifs.contains(gdk::ModifierType::CONTROL_MASK);
            let shift_pulsado = modifs.contains(gdk::ModifierType::SHIFT_MASK);
            let alt_pulsado = modifs.contains(gdk::ModifierType::ALT_MASK);

            if ctrl_pulsado && (tecla == gdk::Key::s || tecla == gdk::Key::S) {
                guardar.emit_clicked();
                return glib::Propagation::Stop;
            }
            if ctrl_pulsado && (tecla == gdk::Key::z || tecla == gdk::Key::Z)
                && vistas.visible_child_name().as_deref() != Some("mapa") {
                return glib::Propagation::Proceed;
            }
            if ctrl_pulsado && shift_pulsado && (tecla == gdk::Key::z || tecla == gdk::Key::Z) {
                let hecho = { ctrl.borrow_mut().rehacer_mapa() };
                if hecho {
                    notificar();
                }
                return glib::Propagation::Stop;
            }
            if ctrl_pulsado && tecla == gdk::Key::z {
                let hecho = { ctrl.borrow_mut().deshacer_mapa() };
                if hecho {
                    notificar();
                }
                return glib::Propagation::Stop;
            }
            if alt_pulsado {
                match tecla {
                    gdk::Key::_1 => {
                        cambiar("mapa");
                        return glib::Propagation::Stop;
                    }
                    gdk::Key::_2 => {
                        cambiar("contenido");
                        return glib::Propagation::Stop;
                    }
                    gdk::Key::_3 => {
                        cambiar("minijuegos");
                        return glib::Propagation::Stop;
                    }
                    gdk::Key::_4 => {
                        cambiar("assets");
                        return glib::Propagation::Stop;
                    }
                    gdk::Key::_6 => {
                        let visible = !panel_inf.is_visible();
                        panel_inf.set_visible(visible);
                        if visible {
                            riel_inf.add_css_class("activo");
                        } else {
                            riel_inf.remove_css_class("activo");
                        }
                        return glib::Propagation::Stop;
                    }
                    _ => {}
                }
            }
            if tecla == gdk::Key::F5 {
                probar.emit_clicked();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
    }
    ventana.add_controller(control_teclas);

    // Actualización liviana del indicador de RAM cada 3 segundos.
    {
        let ctrl = Rc::clone(&controlador);
        let lbl_ram = lbl_estado_ram.clone();
        let tema_ref = Rc::clone(&gestor_tema);
        let vb = Rc::clone(&vista_bienvenida);
        glib::timeout_add_seconds_local(3, move || {
            let mb = { ctrl.borrow().ram_actual_en_mb() };
            if let Some(valor) = mb {
                lbl_ram.set_text(&format!("RAM {:.1} MB", valor));
            }
            let etiqueta_tema = tema_ref.borrow().variante().etiqueta();
            vb.actualizar_tema_y_ram(etiqueta_tema, mb);
            glib::ControlFlow::Continue
        });
    }

    let hay_proyecto_inicial = { controlador.borrow().proyecto().is_some() };
    stack_raiz.set_visible_child_name(if hay_proyecto_inicial {
        "editor"
    } else {
        "bienvenida"
    });
    ventana.set_child(Some(&stack_raiz));
    disparar_refresco();
    ventana.present();
}

fn crear_boton_riel(simbolo: &str, tooltip: &str, activo: bool) -> Button {
    let btn = Button::with_label(simbolo);
    btn.add_css_class("boton-riel");
    if activo {
        btn.add_css_class("activo");
    }
    btn.set_tooltip_text(Some(tooltip));
    btn
}

fn crear_pestana_editor(titulo: &str, activa: bool) -> Button {
    let btn = Button::with_label(titulo);
    btn.add_css_class("pestana-editor");
    if activa {
        btn.add_css_class("activa");
    }
    btn
}

fn crear_cabecera_toolwindow(titulo: &str, subtitulo: &str) -> (GtkBox, Button) {
    let cab = GtkBox::new(Orientation::Horizontal, 8);
    cab.add_css_class("cabecera-toolwindow");
    let lbl_tit = Label::new(Some(titulo));
    lbl_tit.add_css_class("titulo-toolwindow");
    let lbl_sub = Label::new(Some(subtitulo));
    lbl_sub.add_css_class("subtitulo-toolwindow");
    lbl_sub.set_hexpand(true);
    lbl_sub.set_halign(gtk4::Align::Start);

    let btn_min = Button::with_label("—");
    btn_min.add_css_class("boton-estado");
    btn_min.set_tooltip_text(Some("Ocultar panel"));

    cab.append(&lbl_tit);
    cab.append(&lbl_sub);
    cab.append(&btn_min);
    (cab, btn_min)
}

fn conectar_toggle_panel(boton_riel: &Button, boton_ocultar: &Button, panel: &GtkBox) {
    let panel_ref = panel.clone();
    let riel_ref = boton_riel.clone();
    boton_riel.connect_clicked(move |_| {
        let visible = !panel_ref.is_visible();
        panel_ref.set_visible(visible);
        if visible {
            riel_ref.add_css_class("activo");
        } else {
            riel_ref.remove_css_class("activo");
        }
    });

    let panel_ref2 = panel.clone();
    let riel_ref2 = boton_riel.clone();
    boton_ocultar.connect_clicked(move |_| {
        panel_ref2.set_visible(false);
        riel_ref2.remove_css_class("activo");
    });
}

fn clase_css_pieza(pieza: PiezaDePaleta) -> &'static str {
    match pieza {
        PiezaDePaleta::DecoradoParado => "pieza-parado",
        PiezaDePaleta::DecoradoPlano => "pieza-plano",
        PiezaDePaleta::DecoradoColgado => "pieza-colgado",
        PiezaDePaleta::Npc => "pieza-npc",
        PiezaDePaleta::InicioJugador => "pieza-inicio",
        PiezaDePaleta::Punto => "pieza-punto",
        PiezaDePaleta::Zona => "pieza-zona",
        PiezaDePaleta::Salida => "pieza-salida",
        PiezaDePaleta::Telon => "pieza-telon",
        PiezaDePaleta::Piso => "pieza-piso",
    }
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

fn mostrar_dialogo_nuevo_nivel(
    padre: &ApplicationWindow,
    controlador: Rc<RefCell<ControladorDelIde>>,
    al_cambiar: Rc<dyn Fn()>,
) {
    let dialogo = Window::builder()
        .title("Agregar nivel nuevo")
        .transient_for(padre)
        .modal(true)
        .default_width(380)
        .build();

    let caja = GtkBox::new(Orientation::Vertical, 8);
    caja.set_margin_top(14);
    caja.set_margin_bottom(14);
    caja.set_margin_start(14);
    caja.set_margin_end(14);

    let entrada_id = Entry::new();
    entrada_id.set_placeholder_text(Some("ej. mercado"));
    let entrada_titulo = Entry::new();
    entrada_titulo.set_placeholder_text(Some("ej. El mercado"));

    caja.append(&Label::new(Some("ID del nivel:")));
    caja.append(&entrada_id);
    caja.append(&Label::new(Some("Título del nivel:")));
    caja.append(&entrada_titulo);

    let btn_crear = Button::with_label("Crear nivel");
    btn_crear.add_css_class("accion-ejecutar");
    caja.append(&btn_crear);

    let dlg_ref = dialogo.clone();
    btn_crear.connect_clicked(move |_| {
        let id = entrada_id.text().trim().to_string();
        let titulo = entrada_titulo.text().trim().to_string();
        if !id.is_empty() {
            let res = { controlador.borrow_mut().crear_nivel(&id, &titulo) };
            if let Err(err) = res {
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

fn mostrar_error(ventana: &ApplicationWindow, error: &str) {
    gtk4::AlertDialog::builder()
        .message("No se pudo completar la acción")
        .detail(error)
        .build()
        .show(Some(ventana));
}
