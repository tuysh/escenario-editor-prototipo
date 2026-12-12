//! Dock visual de Assets estilo Godot para el panel izquierdo del editor de mapas (`mapa.tmj`).
//!
//! Permite:
//! - Ver miniaturas vectoriales de los assets del nivel actual y de `comun/`.
//! - Arrastrar cualquier asset visual directamente al lienzo 2D (`asset:<clave>:<modo>`).
//! - Importar archivos desde botón (`+ Importar…`) o arrastrándolos desde el escritorio.
//! - Crear SVGs rápidos desde plantillas (`+ SVG`) y colocar/asignar con un clic.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Box as GtkBox, Button, CheckButton, DropDown, DropTarget, DragSource, Entry, FlowBox, Label,
    Orientation, ScrolledWindow, SearchEntry, SelectionMode, StringList, Window,
};

use crate::adaptadores::gtk::selectores::abrir_dialogo_importar_assets;
use crate::adaptadores::gtk::svg_cairo::crear_miniatura_asset;
use crate::aplicacion::controlador::ControladorDelIde;
use crate::dominio::assets::{EntradaDeAsset, PlantillaSvgVisual};
use crate::dominio::geometria::Punto2D;
use crate::dominio::mapa::ModoDeColocacionDeAsset;

pub struct DockExploradorDeAssets {
    pub contenedor: GtkBox,
    flow_assets: FlowBox,
    paginas: Rc<super::paginador::Paginador>,
    buscador: SearchEntry,
    combo_modo: DropDown,
    etiqueta_info: Label,
}

impl DockExploradorDeAssets {
    pub fn nuevo(
        ventana: &Window,
        controlador: Rc<RefCell<ControladorDelIde>>,
        obtener_centro_mapa: Rc<dyn Fn() -> Punto2D>,
        al_cambiar: Rc<dyn Fn()>,
    ) -> Rc<Self> {
        let contenedor = GtkBox::new(Orientation::Vertical, 4);
        contenedor.set_margin_top(4);
        contenedor.set_margin_bottom(6);
        contenedor.set_margin_start(6);
        contenedor.set_margin_end(6);
        contenedor.set_vexpand(true);

        // Barra superior compacta estilo Godot FileSystem.
        let barra_top = GtkBox::new(Orientation::Horizontal, 4);
        let btn_importar = Button::with_label("+ Importar");
        btn_importar.add_css_class("accion-primaria");
        btn_importar.set_hexpand(true);
        btn_importar.set_tooltip_text(Some("Importar archivos .svg, audio o .mp4 al proyecto"));

        let btn_nuevo_svg = Button::with_label("+ SVG");
        btn_nuevo_svg.add_css_class("accion-primaria");
        btn_nuevo_svg.set_tooltip_text(Some("Crear un SVG vectorial rápido desde plantilla"));

        let btn_regenerar = Button::with_label("↻");
        btn_regenerar.set_tooltip_text(Some("Regenerar manifiestos assets.json"));

        barra_top.append(&btn_importar);
        barra_top.append(&btn_nuevo_svg);
        barra_top.append(&btn_regenerar);
        contenedor.append(&barra_top);

        let buscador = SearchEntry::new();
        buscador.set_placeholder_text(Some("Filtrar recursos…"));
        contenedor.append(&buscador);

        let modos: Vec<&str> = ModoDeColocacionDeAsset::TODOS
            .iter()
            .map(|m| m.etiqueta())
            .collect();
        let combo_modo = DropDown::new(Some(StringList::new(&modos)), None::<gtk4::Expression>);
        combo_modo.set_tooltip_text(Some("Tipo al arrastrar o colocar este asset en el mapa"));
        contenedor.append(&combo_modo);

        let flow_assets = FlowBox::new();
        flow_assets.set_valign(gtk4::Align::Start);
        flow_assets.set_max_children_per_line(3);
        flow_assets.set_min_children_per_line(2);
        flow_assets.set_column_spacing(4);
        flow_assets.set_row_spacing(4);
        flow_assets.set_selection_mode(SelectionMode::Single);

        let scroll = ScrolledWindow::new();
        scroll.set_vexpand(true);
        scroll.set_min_content_height(120);
        scroll.set_child(Some(&flow_assets));
        contenedor.append(&scroll);

        let paginas = super::paginador::Paginador::nuevo(&contenedor, 12);
        let etiqueta_info = Label::new(None);
        etiqueta_info.set_visible(false);
        etiqueta_info.connect_label_notify(|l| l.set_visible(!l.label().is_empty()));
        etiqueta_info.add_css_class("subtitulo-bienvenida");
        etiqueta_info.set_wrap(true);
        etiqueta_info.set_halign(gtk4::Align::Start);
        contenedor.append(&etiqueta_info);

        let dock = Rc::new(Self {
            contenedor,
            flow_assets,
            paginas,
            buscador,
            combo_modo,
            etiqueta_info,
        });

        // Permitir arrastrar archivos externos desde el explorador del sistema operativo hacia el dock.
        let drop_archivos = DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
        {
            let ctrl = Rc::clone(&controlador);
            let notificar = Rc::clone(&al_cambiar);
            let info = dock.etiqueta_info.clone();
            drop_archivos.connect_drop(move |_target, valor, _x, _y| {
                let Ok(lista) = valor.get::<gdk::FileList>() else {
                    return false;
                };
                let mut importados = 0usize;
                let mut errores = Vec::new();
                for archivo in lista.files() {
                    if let Some(ruta) = archivo.path() {
                        let ruta_str = ruta.to_string_lossy().into_owned();
                        let res = {
                            ctrl.borrow_mut()
                                .importar_archivo_de_asset(&ruta_str, false)
                        };
                        match res {
                            Ok(_) => importados += 1,
                            Err(err) => errores.push(err),
                        }
                    }
                }
                if !errores.is_empty() {
                    info.set_text(&errores.join(" | "));
                } else if importados > 0 {
                    info.set_text(&format!("✓ {importados} asset(s) importado(s)."));
                }
                notificar();
                importados > 0
            });
        }
        scroll.add_controller(drop_archivos);

        // Botón + Importar archivos.
        {
            let win_ref = ventana.clone();
            let ctrl = Rc::clone(&controlador);
            let notificar = Rc::clone(&al_cambiar);
            let info = dock.etiqueta_info.clone();
            btn_importar.connect_clicked(move |_| {
                let ctrl_clon = Rc::clone(&ctrl);
                let notif_clon = Rc::clone(&notificar);
                let info_clon = info.clone();
                abrir_dialogo_importar_assets(&win_ref, move |rutas| {
                    let mut ok_count = 0usize;
                    let mut errores = Vec::new();
                    for ruta in rutas {
                        let res = { ctrl_clon.borrow_mut().importar_archivo_de_asset(&ruta, false) };
                        match res {
                            Ok(_) => ok_count += 1,
                            Err(err) => errores.push(err),
                        }
                    }
                    if !errores.is_empty() {
                        info_clon.set_text(&errores.join(" | "));
                    } else if ok_count > 0 {
                        info_clon.set_text(&format!("✓ {ok_count} asset(s) importado(s)."));
                    }
                    notif_clon();
                });
            });
        }

        // Botón + SVG rápido desde plantilla.
        {
            let win_ref = ventana.clone();
            let ctrl = Rc::clone(&controlador);
            let notificar = Rc::clone(&al_cambiar);
            btn_nuevo_svg.connect_clicked(move |_| {
                mostrar_dialogo_crear_svg_rapido(&win_ref, Rc::clone(&ctrl), Rc::clone(&notificar));
            });
        }

        // Botón Regenerar manifiestos (libre de panic RefCell).
        {
            let ctrl = Rc::clone(&controlador);
            let notificar = Rc::clone(&al_cambiar);
            let info = dock.etiqueta_info.clone();
            btn_regenerar.connect_clicked(move |_| {
                let resultado = { ctrl.borrow_mut().regenerar_assets_nivel_activo() };
                match resultado {
                    Ok(res) => {
                        info.set_text(&format!(
                            "✓ Manifiesto actualizado ({} claves).",
                            res.manifiesto.entradas.len()
                        ));
                    }
                    Err(err) => info.set_text(&format!("Error: {err}")),
                }
                notificar();
            });
        }

        // Filtrado al escribir.
        {
            let ctrl = Rc::clone(&controlador);
            let d = Rc::downgrade(&dock);
            let centro = Rc::clone(&obtener_centro_mapa);
            let notificar = Rc::clone(&al_cambiar);
            let actualizar = Rc::new(move || {
                if let Some(d) = d.upgrade() {
                    scroll.vadjustment().set_value(0.0);
                    d.refrescar(Rc::clone(&ctrl), Rc::clone(&centro), Rc::clone(&notificar));
                }
            });
            dock.paginas.conectar(actualizar.clone());
            let paginas = dock.paginas.clone();
            dock.buscador.connect_search_changed(move |_| {
                paginas.reiniciar();
                actualizar();
            });
        }

        dock
    }

    pub fn refrescar(
        &self,
        controlador: Rc<RefCell<ControladorDelIde>>,
        obtener_centro_mapa: Rc<dyn Fn() -> Punto2D>,
        al_cambiar: Rc<dyn Fn()>,
    ) {
        while let Some(hijo) = self.flow_assets.first_child() {
            self.flow_assets.remove(&hijo);
        }

        let filtro = self.buscador.text().trim().to_ascii_lowercase();
        let modo_actual = self.modo_seleccionado();

        let tarjetas: Vec<(String, EntradaDeAsset, Option<String>)> = {
            let c = controlador.borrow();
            let Some(nivel) = c.nivel_activo() else {
                return;
            };
            let resultados: Vec<_> = nivel
                .assets_combinados
                .entradas
                .iter()
                .filter(|(clave, _)| {
                    filtro.is_empty() || clave.to_ascii_lowercase().contains(&filtro)
                })
                .collect();
            resultados[self.paginas.rango(resultados.len())].iter().copied()
                .map(|(clave, entrada)| {
                    let svg = if entrada.es_visual() {
                        c.leer_svg_de_asset(clave, 0)
                    } else {
                        None
                    };
                    (clave.clone(), entrada.clone(), svg)
                })
                .collect()
        };

        for (clave, entrada, svg) in tarjetas {
            let es_visual = entrada.es_visual();
            let tarjeta = GtkBox::new(Orientation::Vertical, 3);
            tarjeta.add_css_class("tarjeta-asset");
            tarjeta.set_size_request(78, 86);

            let mini = crear_miniatura_asset(entrada, svg, 54);
            let lbl = Label::new(Some(&clave));
            lbl.add_css_class("etiqueta-clave-asset");
            lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            lbl.set_max_width_chars(10);

            tarjeta.append(&mini);
            tarjeta.append(&lbl);

            if es_visual {
                tarjeta.set_tooltip_text(Some(&format!(
                    "{clave} — Arrastra al mapa o doble clic para colocar"
                )));
                // DragSource para soltar en el lienzo 2D: payload `asset:<clave>:<modo>`.
                let drag = DragSource::new();
                drag.set_actions(gdk::DragAction::COPY);
                let payload = format!("asset:{}:{}", clave, modo_actual.como_clave());
                drag.connect_prepare(move |_src, _x, _y| {
                    let valor = glib::Value::from(&payload);
                    Some(gdk::ContentProvider::for_value(&valor))
                });
                tarjeta.add_controller(drag);

                // Doble clic coloca el asset en el centro de la vista del mapa.
                let gesto = gtk4::GestureClick::new();
                let ctrl = Rc::clone(&controlador);
                let centro_fn = Rc::clone(&obtener_centro_mapa);
                let notificar = Rc::clone(&al_cambiar);
                let clave_clon = clave.clone();
                let combo_ref = self.combo_modo.clone();
                let info_ref = self.etiqueta_info.clone();
                gesto.connect_pressed(move |_g, n_press, _x, _y| {
                    if n_press == 2 {
                        let modo = ModoDeColocacionDeAsset::TODOS
                            .get(combo_ref.selected() as usize)
                            .copied()
                            .unwrap_or(ModoDeColocacionDeAsset::Automatico);
                        let punto = centro_fn();
                        let res = {
                            ctrl.borrow_mut()
                                .colocar_asset_en_mapa(&clave_clon, punto, modo)
                        };
                        match res {
                            Ok(_) => {
                                info_ref.set_text(&format!("✓ \"{clave_clon}\" colocado en el mapa."));
                                notificar();
                            }
                            Err(err) => info_ref.set_text(&format!("Error: {err}")),
                        }
                    }
                });
                tarjeta.add_controller(gesto);
            } else {
                tarjeta.set_tooltip_text(Some(&format!("{clave} (audio/video)")));
            }

            self.flow_assets.insert(&tarjeta, -1);
        }
    }

    pub fn modo_seleccionado(&self) -> ModoDeColocacionDeAsset {
        ModoDeColocacionDeAsset::TODOS
            .get(self.combo_modo.selected() as usize)
            .copied()
            .unwrap_or(ModoDeColocacionDeAsset::Automatico)
    }
}

/// Diálogo compacto compartido para crear un `.svg` rápido desde plantillas visuales.
pub fn mostrar_dialogo_crear_svg_rapido(
    padre: &Window,
    controlador: Rc<RefCell<ControladorDelIde>>,
    al_cambiar: Rc<dyn Fn()>,
) {
    let dialogo = Window::builder()
        .title("Crear SVG rápido desde plantilla")
        .transient_for(padre)
        .modal(true)
        .default_width(380)
        .build();

    let caja = GtkBox::new(Orientation::Vertical, 8);
    caja.set_margin_top(14);
    caja.set_margin_bottom(14);
    caja.set_margin_start(14);
    caja.set_margin_end(14);

    let etiquetas: Vec<&str> = PlantillaSvgVisual::TODAS
        .iter()
        .map(|p| p.etiqueta())
        .collect();
    let combo_plantilla =
        DropDown::new(Some(StringList::new(&etiquetas)), None::<gtk4::Expression>);

    let entrada_clave = Entry::new();
    entrada_clave.set_text(PlantillaSvgVisual::Personaje.prefijo_sugerido());

    let colores = [
        ("Verde menta Codely (#3cff64)", "#3cff64"),
        ("Azul petróleo (#458588)", "#458588"),
        ("Amarillo cálido (#fabd2f)", "#fabd2f"),
        ("Naranja (#fe8019)", "#fe8019"),
        ("Coral (#fb4934)", "#fb4934"),
        ("Morado (#a96bc0)", "#a96bc0"),
        ("Tierra suave (#d8b888)", "#d8b888"),
    ];
    let etiquetas_colores: Vec<&str> = colores.iter().map(|(e, _)| *e).collect();
    let combo_color = DropDown::new(
        Some(StringList::new(&etiquetas_colores)),
        None::<gtk4::Expression>,
    );

    let check_comun = CheckButton::with_label("Guardar en carpeta compartida (niveles/comun)");
    let lbl_error = Label::new(None);
    lbl_error.add_css_class("banner-error");
    lbl_error.set_visible(false);

    {
        let e_clave = entrada_clave.clone();
        combo_plantilla.connect_selected_notify(move |cb| {
            let plantilla = PlantillaSvgVisual::TODAS
                .get(cb.selected() as usize)
                .copied()
                .unwrap_or(PlantillaSvgVisual::ObjetoParado);
            e_clave.set_text(plantilla.prefijo_sugerido());
        });
    }

    caja.append(&Label::new(Some("Tipo de asset:")));
    caja.append(&combo_plantilla);
    caja.append(&Label::new(Some("Clave (nombre del archivo sin .svg):")));
    caja.append(&entrada_clave);
    caja.append(&Label::new(Some("Color principal:")));
    caja.append(&combo_color);
    caja.append(&check_comun);
    caja.append(&lbl_error);

    let btn_crear = Button::with_label("✨ Crear SVG y regenerar assets.json");
    btn_crear.add_css_class("accion-ejecutar");
    caja.append(&btn_crear);

    let dlg_ref = dialogo.clone();
    btn_crear.connect_clicked(move |_| {
        let plantilla = PlantillaSvgVisual::TODAS
            .get(combo_plantilla.selected() as usize)
            .copied()
            .unwrap_or(PlantillaSvgVisual::ObjetoParado);
        let color = colores
            .get(combo_color.selected() as usize)
            .map(|(_, hex)| *hex)
            .unwrap_or("#458588");
        let nombre = entrada_clave.text().trim().to_string();
        let en_comun = check_comun.is_active();

        let resultado = {
            controlador
                .borrow_mut()
                .crear_asset_svg_rapido(&nombre, plantilla, color, en_comun)
        };
        match resultado {
            Ok(_) => {
                al_cambiar();
                dlg_ref.close();
            }
            Err(err) => {
                lbl_error.set_text(&err);
                lbl_error.set_visible(true);
            }
        }
    });

    dialogo.set_child(Some(&caja));
    dialogo.present();
}
