//! Lienzo 2D interactivo sobre `gtk4::DrawingArea` + Cairo con estética Codely Theme.
//!
//! Soporta:
//! - Arrastrar y soltar piezas (`pieza:...`), assets visuales del dock Godot (`asset:<clave>:<modo>`)
//!   y archivos externos `.svg` desde el sistema operativo (`gdk::FileList`).
//! - Dibujo real de los SVGs de `suelo`, `telones`, `decorado`, `npcs` e `inicioJugador`
//!   usando `CacheDeEscenasSvg` sin mantener bitmaps pesados en RAM.
//! - Selección por clic, arrastre para mover, agarradera para redimensionar, paneo y zoom.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::cairo;
use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    DrawingArea, DropTarget, EventControllerScroll, EventControllerScrollFlags, GestureClick,
    GestureDrag,
};

use crate::adaptadores::gtk::estilos::VarianteDeTemaCodely;
use crate::adaptadores::gtk::svg_cairo::{
    dibujar_escena_svg, dibujar_escena_svg_estirada, CacheDeEscenasSvg,
};
use crate::aplicacion::controlador::ControladorDelIde;
use crate::dominio::assets::EntradaDeAsset;
use crate::dominio::geometria::Punto2D;
use crate::dominio::mapa::{
    ClaseDeDecorado, DireccionDeMirada, FormaDeArea, MapaDelNivel, ModoDeColocacionDeAsset,
    PiezaDePaleta, ReferenciaDeElemento,
};

/// Estado ligero de cámara 2D (zoom, desplazamiento, tema activo) y arrastre en curso.
#[derive(Debug, Clone)]
pub struct EstadoDelLienzo {
    pub zoom: f64,
    ajuste_automatico: bool,
    ultimo_nivel: String,
    pub desplazamiento_x: f64,
    pub desplazamiento_y: f64,
    pub tema: VarianteDeTemaCodely,
    modo_arrastre: ModoDeArrastre,
}

#[derive(Debug, Clone, Copy)]
enum ModoDeArrastre {
    Ninguno,
    Paneo {
        desplazamiento_inicial_x: f64,
        desplazamiento_inicial_y: f64,
    },
    MoverElemento {
        ultimo_x_mapa: f64,
        ultimo_y_mapa: f64,
    },
    RedimensionarElemento {
        origen_x: f64,
        origen_y: f64,
    },
}

impl Default for EstadoDelLienzo {
    fn default() -> Self {
        Self {
            zoom: 0.55,
            ajuste_automatico: true,
            ultimo_nivel: String::new(),
            desplazamiento_x: 32.0,
            desplazamiento_y: 36.0,
            tema: VarianteDeTemaCodely::Codely,
            modo_arrastre: ModoDeArrastre::Ninguno,
        }
    }
}

impl EstadoDelLienzo {
    pub fn pantalla_a_mapa(&self, x_pantalla: f64, y_pantalla: f64) -> Punto2D {
        Punto2D::nuevo(
            (x_pantalla - self.desplazamiento_x) / self.zoom,
            (y_pantalla - self.desplazamiento_y) / self.zoom,
        )
    }

    pub fn ajustar_zoom(&mut self, factor: f64, ancho: i32, alto: i32) {
        let (x, y) = (ancho as f64 / 2.0, alto as f64 / 2.0);
        let centro = self.pantalla_a_mapa(x, y);
        self.ajuste_automatico = false;
        self.zoom = (self.zoom * factor).clamp(0.02, 3.0);
        self.desplazamiento_x = x - centro.x * self.zoom;
        self.desplazamiento_y = y - centro.y * self.zoom;
    }

    pub fn centrar(&mut self) {
        self.ajuste_automatico = true;
    }

    fn encuadrar(&mut self, mapa: &MapaDelNivel, ancho: f64, alto: f64) {
        let w = mapa.ancho_en_pixeles().max(1.0);
        let h = mapa.alto_en_pixeles().max(1.0);
        self.zoom = ((ancho - 48.0) / w).min((alto - 72.0) / h).clamp(0.01, 2.0);
        self.desplazamiento_x = (ancho - w * self.zoom) / 2.0;
        self.desplazamiento_y = (alto - h * self.zoom - 22.0) / 2.0;
    }
}

/// Construye el widget `DrawingArea` conectado al `ControladorDelIde` y a la caché SVG.
pub fn crear_lienzo_mapa(
    controlador: Rc<RefCell<ControladorDelIde>>,
    estado_lienzo: Rc<RefCell<EstadoDelLienzo>>,
    cache_svg: Rc<CacheDeEscenasSvg>,
    al_cambiar: Rc<dyn Fn()>,
) -> DrawingArea {
    let area = DrawingArea::new();
    area.set_hexpand(true);
    area.set_vexpand(true);
    area.set_focusable(true);
    area.set_content_width(400);
    area.set_content_height(280);

    // 1. Dibujo vectorial Cairo bajo demanda.
    {
        let ctrl = Rc::clone(&controlador);
        let estado = Rc::clone(&estado_lienzo);
        let cache = Rc::clone(&cache_svg);
        area.set_draw_func(move |_area, cr, ancho, alto| {
            let c = ctrl.borrow();
            let mut est = estado.borrow_mut();
            if let Some(nivel) = c.nivel_activo() {
                if est.ultimo_nivel != nivel.id {
                    est.ultimo_nivel.clone_from(&nivel.id);
                    est.centrar();
                }
                if est.ajuste_automatico {
                    est.encuadrar(&nivel.mapa, ancho as f64, alto as f64);
                }
            }
            dibujar_escenario(cr, ancho as f64, alto as f64, &c, &est, &cache);
        });
    }

    // 2. Arrastrar y soltar: piezas (`pieza:...`), assets estilo Godot (`asset:...`) o archivos `.svg`.
    let destino_soltar = DropTarget::new(glib::Type::INVALID, gdk::DragAction::COPY);
    destino_soltar.set_types(&[glib::Type::STRING, gdk::FileList::static_type()]);
    {
        let ctrl = Rc::clone(&controlador);
        let estado = Rc::clone(&estado_lienzo);
        let cache = Rc::clone(&cache_svg);
        let notificar = Rc::clone(&al_cambiar);
        let area_ref = area.clone();
        destino_soltar.connect_drop(move |_target, valor, x, y| {
            let punto_mapa = estado.borrow().pantalla_a_mapa(x, y);

            if let Ok(texto) = valor.get::<String>() {
                if let Some(pieza) = PiezaDePaleta::desde_clave_drag(&texto) {
                    let insertado = {
                        ctrl.borrow_mut()
                            .soltar_pieza_en_mapa(pieza, punto_mapa)
                            .is_some()
                    };
                    if insertado {
                        area_ref.grab_focus();
                        area_ref.queue_draw();
                        notificar();
                    }
                    return insertado;
                }

                if let Some(resto) = texto.strip_prefix("asset:") {
                    let mut partes = resto.splitn(2, ':');
                    let clave = partes.next().unwrap_or("");
                    let modo = partes
                        .next()
                        .and_then(ModoDeColocacionDeAsset::desde_clave)
                        .unwrap_or(ModoDeColocacionDeAsset::Automatico);
                    let resultado = {
                        ctrl.borrow_mut()
                            .colocar_asset_en_mapa(clave, punto_mapa, modo)
                    };
                    if resultado.is_ok() {
                        area_ref.grab_focus();
                        area_ref.queue_draw();
                        notificar();
                        return true;
                    }
                    return false;
                }
            }

            if let Ok(lista) = valor.get::<gdk::FileList>() {
                let mut importados = 0usize;
                for archivo in lista.files() {
                    if let Some(ruta) = archivo.path() {
                        let ruta_str = ruta.to_string_lossy().into_owned();
                        let res_import = {
                            ctrl.borrow_mut()
                                .importar_archivo_de_asset(&ruta_str, false)
                        };
                        if let Ok(clave) = res_import {
                            importados += 1;
                            let _ = {
                                ctrl.borrow_mut().colocar_asset_en_mapa(
                                    &clave,
                                    punto_mapa,
                                    ModoDeColocacionDeAsset::Automatico,
                                )
                            };
                        }
                    }
                }
                if importados > 0 {
                    cache.limpiar();
                    area_ref.grab_focus();
                    area_ref.queue_draw();
                    notificar();
                    return true;
                }
            }

            false
        });
    }
    area.add_controller(destino_soltar);

    // 3. Clic simple para seleccionar.
    let gesto_clic = GestureClick::new();
    {
        let ctrl = Rc::clone(&controlador);
        let estado = Rc::clone(&estado_lienzo);
        let notificar = Rc::clone(&al_cambiar);
        let area_ref = area.clone();
        gesto_clic.connect_pressed(move |_gesto, _n, x, y| {
            area_ref.grab_focus();
            let zoom = estado.borrow().zoom;
            let punto_mapa = estado.borrow().pantalla_a_mapa(x, y);
            let radio = 18.0 / zoom;
            {
                ctrl.borrow_mut().seleccionar_en_mapa(punto_mapa, radio);
            }
            area_ref.queue_draw();
            notificar();
        });
    }
    area.add_controller(gesto_clic);

    // 4. Arrastre para mover, redimensionar o hacer paneo.
    let gesto_arrastre = GestureDrag::new();
    {
        let ctrl = Rc::clone(&controlador);
        let estado = Rc::clone(&estado_lienzo);
        gesto_arrastre.connect_drag_begin(move |_gesto, x, y| {
            let mut est = estado.borrow_mut();
            let punto_mapa = est.pantalla_a_mapa(x, y);
            let radio = 18.0 / est.zoom;

            let mut c = ctrl.borrow_mut();
            if let Some(seleccionado) = c.elemento_seleccionado() {
                if let Some(nivel) = c.nivel_activo() {
                    if nivel
                        .mapa
                        .toca_agarradera_de_tamano(seleccionado, punto_mapa, radio)
                    {
                        if let Some(rect) = nivel.mapa.rectangulo_redimensionable(seleccionado) {
                            c.registrar_punto_de_deshacer_del_mapa();
                            est.modo_arrastre = ModoDeArrastre::RedimensionarElemento {
                                origen_x: rect.x,
                                origen_y: rect.y,
                            };
                            return;
                        }
                    }
                }
            }

            if c.seleccionar_en_mapa(punto_mapa, radio).is_some() {
                c.registrar_punto_de_deshacer_del_mapa();
                est.modo_arrastre = ModoDeArrastre::MoverElemento {
                    ultimo_x_mapa: punto_mapa.x,
                    ultimo_y_mapa: punto_mapa.y,
                };
            } else {
                est.modo_arrastre = ModoDeArrastre::Paneo {
                    desplazamiento_inicial_x: est.desplazamiento_x,
                    desplazamiento_inicial_y: est.desplazamiento_y,
                };
            }
        });
    }
    {
        let ctrl = Rc::clone(&controlador);
        let estado = Rc::clone(&estado_lienzo);
        let area_ref = area.clone();
        gesto_arrastre.connect_drag_update(move |gesto, dx_pantalla, dy_pantalla| {
            let Some((inicio_x, inicio_y)) = gesto.start_point() else {
                return;
            };
            let mut est = estado.borrow_mut();
            match est.modo_arrastre {
                ModoDeArrastre::Ninguno => {}
                ModoDeArrastre::Paneo {
                    desplazamiento_inicial_x,
                    desplazamiento_inicial_y,
                } => {
                    est.ajuste_automatico = false;
                    est.desplazamiento_x = desplazamiento_inicial_x + dx_pantalla;
                    est.desplazamiento_y = desplazamiento_inicial_y + dy_pantalla;
                    area_ref.queue_draw();
                }
                ModoDeArrastre::MoverElemento {
                    ultimo_x_mapa,
                    ultimo_y_mapa,
                } => {
                    let actual = est.pantalla_a_mapa(inicio_x + dx_pantalla, inicio_y + dy_pantalla);
                    let paso = ctrl.borrow().paso_cuadricula();
                    let ajustado = actual.ajustar_a_cuadricula(paso);
                    let dx = ajustado.x - ultimo_x_mapa;
                    let dy = ajustado.y - ultimo_y_mapa;
                    if dx.abs() > 0.01 || dy.abs() > 0.01 {
                        let movido = { ctrl.borrow_mut().mover_elemento_seleccionado(dx, dy) };
                        if movido {
                            est.modo_arrastre = ModoDeArrastre::MoverElemento {
                                ultimo_x_mapa: ajustado.x,
                                ultimo_y_mapa: ajustado.y,
                            };
                            area_ref.queue_draw();
                        }
                    }
                }
                ModoDeArrastre::RedimensionarElemento { origen_x, origen_y } => {
                    let actual = est.pantalla_a_mapa(inicio_x + dx_pantalla, inicio_y + dy_pantalla);
                    let paso = ctrl.borrow().paso_cuadricula();
                    let ajustado = actual.ajustar_a_cuadricula(paso);
                    let nuevo_ancho = ajustado.x - origen_x;
                    let nuevo_alto = ajustado.y - origen_y;
                    let redimensionado = {
                        ctrl.borrow_mut()
                            .redimensionar_elemento_seleccionado(nuevo_ancho, nuevo_alto)
                    };
                    if redimensionado {
                        area_ref.queue_draw();
                    }
                }
            }
        });
    }
    {
        let ctrl = Rc::clone(&controlador);
        let estado = Rc::clone(&estado_lienzo);
        let notificar = Rc::clone(&al_cambiar);
        gesto_arrastre.connect_drag_end(move |_gesto, _dx, _dy| {
            let era_edicion = !matches!(
                estado.borrow().modo_arrastre,
                ModoDeArrastre::Ninguno | ModoDeArrastre::Paneo { .. }
            );
            estado.borrow_mut().modo_arrastre = ModoDeArrastre::Ninguno;
            if era_edicion {
                {
                    ctrl.borrow_mut().validar_nivel_activo();
                }
                notificar();
            }
        });
    }
    area.add_controller(gesto_arrastre);

    // 5. Zoom con la rueda del ratón.
    let control_rueda = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL);
    {
        let estado = Rc::clone(&estado_lienzo);
        let area_ref = area.clone();
        control_rueda.connect_scroll(move |_ctrl, _dx, dy| {
            let factor = if dy < 0.0 { 1.12 } else { 0.89 };
            estado.borrow_mut().ajustar_zoom(factor, area_ref.width(), area_ref.height());
            area_ref.queue_draw();
            glib::Propagation::Stop
        });
    }
    area.add_controller(control_rueda);

    area
}

fn dibujar_escenario(
    cr: &cairo::Context,
    ancho: f64,
    alto: f64,
    controlador: &ControladorDelIde,
    estado: &EstadoDelLienzo,
    cache: &CacheDeEscenasSvg,
) {
    let (exterior, lienzo, cuadricula, borde) = estado.tema.colores_cairo();

    cr.select_font_face(
        "JetBrains Mono",
        cairo::FontSlant::Normal,
        cairo::FontWeight::Normal,
    );

    cr.set_source_rgb(exterior.0, exterior.1, exterior.2);
    cr.rectangle(0.0, 0.0, ancho, alto);
    let _ = cr.fill();

    let Some(nivel) = controlador.nivel_activo() else {
        return;
    };

    let mapa = &nivel.mapa;
    let visibilidad = controlador.visibilidad_capas();
    let seleccionado = controlador.elemento_seleccionado();

    let _ = cr.save();
    cr.translate(estado.desplazamiento_x, estado.desplazamiento_y);
    cr.scale(estado.zoom, estado.zoom);

    dibujar_fondo_y_cuadricula(
        cr,
        mapa,
        controlador.paso_cuadricula(),
        lienzo,
        cuadricula,
        borde,
    );

    if visibilidad.suelo {
        dibujar_suelo_svg(cr, controlador, cache);
    }
    if visibilidad.piso {
        dibujar_piso(cr, mapa, seleccionado);
    }
    if visibilidad.interaccion {
        dibujar_zonas_y_salida(cr, mapa, seleccionado);
    }
    if visibilidad.decorado {
        dibujar_decorado(cr, controlador, cache, seleccionado);
    }
    if visibilidad.telones {
        dibujar_telones(cr, controlador, cache, seleccionado);
    }
    if visibilidad.npcs {
        dibujar_npcs(cr, controlador, cache, seleccionado);
    }
    if visibilidad.interaccion {
        dibujar_puntos_e_inicio(cr, controlador, cache, seleccionado);
    }

    if let Some(ref_sel) = seleccionado {
        if let Some(rect) = mapa.rectangulo_redimensionable(ref_sel) {
            let esquina = rect.esquina_inferior_derecha();
            let tam = 14.0 / estado.zoom;
            cr.set_source_rgb(0.235, 1.0, 0.392);
            cr.rectangle(esquina.x - tam * 0.5, esquina.y - tam * 0.5, tam, tam);
            let _ = cr.fill_preserve();
            cr.set_source_rgb(0.055, 0.059, 0.067);
            cr.set_line_width(2.0 / estado.zoom);
            let _ = cr.stroke();
        }
    }

    let _ = cr.restore();

    let y_pill = (alto - 32.0).max(8.0);
    cr.set_source_rgba(exterior.0, exterior.1, exterior.2, 0.88);
    cr.rectangle(10.0, y_pill, 260.0, 22.0);
    let _ = cr.fill();
    cr.set_source_rgb(0.69, 0.76, 0.84);
    cr.set_font_size(11.5);
    cr.move_to(18.0, y_pill + 15.0);
    let _ = cr.show_text(&format!(
        "{} × {} px    ·    {:.0}%    ·    Rejilla {:.0} px",
        mapa.ancho_en_pixeles() as i64,
        mapa.alto_en_pixeles() as i64,
        estado.zoom * 100.0,
        controlador.paso_cuadricula()
    ));
}

fn dibujar_fondo_y_cuadricula(
    cr: &cairo::Context,
    mapa: &MapaDelNivel,
    paso: f64,
    lienzo: (f64, f64, f64),
    cuadricula: (f64, f64, f64),
    borde: (f64, f64, f64),
) {
    let ancho = mapa.ancho_en_pixeles();
    let alto = mapa.alto_en_pixeles();

    cr.set_source_rgb(lienzo.0, lienzo.1, lienzo.2);
    cr.rectangle(0.0, 0.0, ancho, alto);
    let _ = cr.fill();

    let paso_dibujo = if paso >= 20.0 { paso } else { 64.0 };
    cr.set_source_rgb(cuadricula.0, cuadricula.1, cuadricula.2);
    cr.set_line_width(1.0);
    let mut x = 0.0;
    while x <= ancho {
        cr.move_to(x, 0.0);
        cr.line_to(x, alto);
        x += paso_dibujo;
    }
    let mut y = 0.0;
    while y <= alto {
        cr.move_to(0.0, y);
        cr.line_to(ancho, y);
        y += paso_dibujo;
    }
    let _ = cr.stroke();

    cr.set_source_rgb(0.478, 0.447, 0.361);
    cr.set_font_size(12.0);
    let mut rx = 0.0;
    while rx <= ancho {
        cr.move_to(rx + 4.0, -8.0);
        let _ = cr.show_text(&format!("{}", rx as i64));
        rx += 256.0;
    }

    cr.set_source_rgb(borde.0, borde.1, borde.2);
    cr.set_line_width(2.5);
    cr.rectangle(0.0, 0.0, ancho, alto);
    let _ = cr.stroke();
}

fn dibujar_suelo_svg(
    cr: &cairo::Context,
    controlador: &ControladorDelIde,
    cache: &CacheDeEscenasSvg,
) {
    let Some(nivel) = controlador.nivel_activo() else {
        return;
    };
    let Some(suelo) = &nivel.mapa.suelo else {
        return;
    };
    if suelo.asset.trim().is_empty() {
        return;
    }

    let clave_cache = format!("{}::{}", nivel.id, suelo.asset);
    let Some(escena) =
        cache.obtener_o_cargar(&clave_cache, || controlador.leer_svg_de_asset(&suelo.asset, 0))
    else {
        return;
    };

    let _ = cr.save();
    cr.rectangle(
        suelo.desplazamiento.x,
        suelo.desplazamiento.y,
        escena.ancho,
        escena.alto,
    );
    cr.clip();
    dibujar_escena_svg_estirada(
        cr,
        &escena,
        suelo.desplazamiento.x,
        suelo.desplazamiento.y,
        escena.ancho,
        escena.alto,
    );
    let _ = cr.restore();
}

fn dibujar_piso(
    cr: &cairo::Context,
    mapa: &MapaDelNivel,
    seleccionado: Option<ReferenciaDeElemento>,
) {
    for area in &mapa.piso {
        let es_sel = seleccionado == Some(ReferenciaDeElemento::Piso(area.id_objeto));
        trazar_forma(cr, &area.forma);
        cr.set_source_rgba(0.557, 0.753, 0.486, 0.14);
        let _ = cr.fill_preserve();
        if es_sel {
            cr.set_source_rgb(0.235, 1.0, 0.392);
            cr.set_line_width(4.0);
        } else {
            cr.set_source_rgba(0.557, 0.753, 0.486, 0.80);
            cr.set_line_width(2.0);
        }
        let _ = cr.stroke();

        if let Some(caja) = area.forma.caja_envolvente() {
            dibujar_etiqueta(cr, caja.x + 8.0, caja.y + 20.0, &format!("piso: {}", area.nombre));
        }
    }
}

fn dibujar_zonas_y_salida(
    cr: &cairo::Context,
    mapa: &MapaDelNivel,
    seleccionado: Option<ReferenciaDeElemento>,
) {
    for zona in &mapa.zonas {
        let es_sel = seleccionado == Some(ReferenciaDeElemento::Zona(zona.id_objeto));
        trazar_forma(cr, &zona.forma);
        cr.set_source_rgba(0.271, 0.522, 0.533, 0.22);
        let _ = cr.fill_preserve();
        if es_sel {
            cr.set_source_rgb(0.235, 1.0, 0.392);
            cr.set_line_width(4.0);
        } else {
            cr.set_source_rgb(0.514, 0.647, 0.596);
            cr.set_line_width(2.0);
        }
        let _ = cr.stroke();

        if let Some(caja) = zona.forma.caja_envolvente() {
            dibujar_etiqueta(cr, caja.x + 8.0, caja.y + 20.0, &format!("zona: {}", zona.nombre));
        }
    }

    if let Some(salida) = &mapa.salida {
        let es_sel = seleccionado == Some(ReferenciaDeElemento::Salida(salida.id_objeto));
        trazar_forma(cr, &salida.forma);
        cr.set_source_rgba(0.663, 0.420, 0.753, 0.26);
        let _ = cr.fill_preserve();
        if es_sel {
            cr.set_source_rgb(0.235, 1.0, 0.392);
            cr.set_line_width(4.0);
        } else {
            cr.set_source_rgb(0.663, 0.420, 0.753);
            cr.set_line_width(2.5);
        }
        let _ = cr.stroke();

        if let Some(caja) = salida.forma.caja_envolvente() {
            dibujar_etiqueta(cr, caja.x + 8.0, caja.y + 20.0, "salida");
        }
    }
}

fn dibujar_decorado(
    cr: &cairo::Context,
    controlador: &ControladorDelIde,
    cache: &CacheDeEscenasSvg,
    seleccionado: Option<ReferenciaDeElemento>,
) {
    let Some(nivel) = controlador.nivel_activo() else {
        return;
    };
    for obj in &nivel.mapa.decorado {
        let es_sel = seleccionado == Some(ReferenciaDeElemento::Decorado(obj.id_objeto));
        let r = obj.rectangulo;

        // Pintar huella en piso.
        cr.rectangle(r.x, r.y, r.ancho, r.alto);
        match obj.clase {
            ClaseDeDecorado::Parado => cr.set_source_rgba(0.984, 0.286, 0.204, 0.22),
            ClaseDeDecorado::Plano => cr.set_source_rgba(0.996, 0.502, 0.098, 0.20),
            ClaseDeDecorado::Colgado => cr.set_source_rgba(0.980, 0.741, 0.184, 0.20),
        }
        let _ = cr.fill();

        // Dibujar el SVG del asset encima o dentro de su huella.
        if !obj.asset.is_empty() {
            let clave_cache = format!("{}::{}", nivel.id, obj.asset);
            if let Some(escena) = cache.obtener_o_cargar(&clave_cache, || {
                controlador.leer_svg_de_asset(&obj.asset, 0)
            }) {
                match obj.clase {
                    ClaseDeDecorado::Plano => {
                        dibujar_escena_svg_estirada(cr, &escena, r.x, r.y, r.ancho, r.alto);
                    }
                    ClaseDeDecorado::Parado | ClaseDeDecorado::Colgado => {
                        let escala = (r.ancho / escena.ancho).min(1.0).max(0.25);
                        let alto_dibujo = (escena.alto * escala).min(240.0);
                        let ancho_dibujo = escena.ancho * (alto_dibujo / escena.alto);
                        let dx = r.x + (r.ancho - ancho_dibujo) * 0.5;
                        let dy = (r.y + r.alto - alto_dibujo).max(r.y - 200.0);
                        dibujar_escena_svg(cr, &escena, dx, dy, ancho_dibujo, alto_dibujo, false);
                    }
                }
            }
        }

        // Contorno de huella encima para conservar precisión de colisión.
        cr.rectangle(r.x, r.y, r.ancho, r.alto);
        if obj.clase != ClaseDeDecorado::Parado {
            cr.set_dash(&[8.0, 5.0], 0.0);
        }
        if es_sel {
            cr.set_source_rgb(0.235, 1.0, 0.392);
            cr.set_line_width(4.0);
        } else {
            match obj.clase {
                ClaseDeDecorado::Parado => cr.set_source_rgb(0.984, 0.286, 0.204),
                ClaseDeDecorado::Plano => cr.set_source_rgb(0.996, 0.502, 0.098),
                ClaseDeDecorado::Colgado => cr.set_source_rgb(0.980, 0.741, 0.184),
            }
            cr.set_line_width(2.0);
        }
        let _ = cr.stroke();
        cr.set_dash(&[], 0.0);

        let texto = if obj.asset.is_empty() {
            format!("{} ({})", obj.nombre, obj.clase.como_texto())
        } else {
            format!("{} [{}]", obj.nombre, obj.asset)
        };
        dibujar_etiqueta(cr, r.x + 6.0, r.y + 19.0, &texto);
    }
}

fn dibujar_telones(
    cr: &cairo::Context,
    controlador: &ControladorDelIde,
    cache: &CacheDeEscenasSvg,
    seleccionado: Option<ReferenciaDeElemento>,
) {
    let Some(nivel) = controlador.nivel_activo() else {
        return;
    };
    for telon in &nivel.mapa.telones {
        let es_sel = seleccionado == Some(ReferenciaDeElemento::Telon(telon.id_objeto));

        if !telon.asset.is_empty() {
            let clave_cache = format!("{}::{}", nivel.id, telon.asset);
            if let Some(escena) = cache.obtener_o_cargar(&clave_cache, || {
                controlador.leer_svg_de_asset(&telon.asset, 0)
            }) {
                let min_x = telon.inicio.x.min(telon.fin.x);
                let ancho = (telon.fin.x - telon.inicio.x).abs().max(40.0);
                let alto_prev = (telon.alto_en_pixeles * 0.28).clamp(40.0, 140.0);
                let _ = cr.save();
                cr.set_source_rgba(1.0, 1.0, 1.0, 0.55);
                dibujar_escena_svg_estirada(
                    cr,
                    &escena,
                    min_x,
                    telon.inicio.y - alto_prev,
                    ancho,
                    alto_prev,
                );
                let _ = cr.restore();
            }
        }

        cr.move_to(telon.inicio.x, telon.inicio.y);
        cr.line_to(telon.fin.x, telon.fin.y);
        if es_sel {
            cr.set_source_rgb(0.235, 1.0, 0.392);
            cr.set_line_width(8.0);
        } else {
            cr.set_source_rgb(0.514, 0.647, 0.596);
            cr.set_line_width(6.0);
        }
        let _ = cr.stroke();

        let medio_x = (telon.inicio.x + telon.fin.x) * 0.5;
        let medio_y = (telon.inicio.y + telon.fin.y) * 0.5;
        dibujar_etiqueta(
            cr,
            medio_x + 8.0,
            medio_y - 8.0,
            &format!("telon: {} ({:.0}px)", telon.nombre, telon.alto_en_pixeles),
        );
    }
}

fn dibujar_npcs(
    cr: &cairo::Context,
    controlador: &ControladorDelIde,
    cache: &CacheDeEscenasSvg,
    seleccionado: Option<ReferenciaDeElemento>,
) {
    let Some(nivel) = controlador.nivel_activo() else {
        return;
    };
    for npc in &nivel.mapa.npcs {
        let es_sel = seleccionado == Some(ReferenciaDeElemento::Npc(npc.id_objeto));
        let p = npc.posicion;

        let sprite_clave = npc.anima.as_deref().or_else(|| {
            nivel
                .contenido
                .meta
                .personajes
                .get(&npc.id_personaje)
                .map(|pers| pers.sprite.as_str())
        });

        let mut dibujo_svg = false;
        if let Some(clave) = sprite_clave {
            if !clave.is_empty() {
                let clave_cache = format!("{}::{}", nivel.id, clave);
                if let Some(escena) = cache.obtener_o_cargar(&clave_cache, || {
                    controlador.leer_svg_de_asset(clave, 0)
                }) {
                    let (w, h) = tamano_sprite_en_mapa(&nivel.assets_combinados, clave);
                    dibujar_escena_svg(
                        cr,
                        &escena,
                        p.x - w * 0.5,
                        p.y - h,
                        w,
                        h,
                        npc.mira == DireccionDeMirada::Izquierda,
                    );
                    dibujo_svg = true;
                }
            }
        }

        cr.arc(p.x, p.y, if dibujo_svg { 9.0 } else { 15.0 }, 0.0, std::f64::consts::TAU);
        cr.set_source_rgb(0.980, 0.741, 0.184);
        let _ = cr.fill_preserve();
        if es_sel {
            cr.set_source_rgb(0.235, 1.0, 0.392);
            cr.set_line_width(4.0);
        } else {
            cr.set_source_rgb(0.098, 0.106, 0.122);
            cr.set_line_width(2.0);
        }
        let _ = cr.stroke();

        let flecha = match npc.mira {
            DireccionDeMirada::Derecha => "→",
            DireccionDeMirada::Izquierda => "←",
        };
        dibujar_etiqueta(
            cr,
            p.x + 20.0,
            p.y + 5.0,
            &format!("npc: {} ({}) {flecha}", npc.nombre, npc.id_personaje),
        );
    }
}

fn dibujar_puntos_e_inicio(
    cr: &cairo::Context,
    controlador: &ControladorDelIde,
    cache: &CacheDeEscenasSvg,
    seleccionado: Option<ReferenciaDeElemento>,
) {
    let Some(nivel) = controlador.nivel_activo() else {
        return;
    };
    for punto in &nivel.mapa.puntos {
        let es_sel = seleccionado == Some(ReferenciaDeElemento::Punto(punto.id_objeto));
        let p = punto.posicion;
        cr.move_to(p.x, p.y - 11.0);
        cr.line_to(p.x + 11.0, p.y);
        cr.line_to(p.x, p.y + 11.0);
        cr.line_to(p.x - 11.0, p.y);
        cr.close_path();
        cr.set_source_rgb(0.922, 0.392, 0.725);
        let _ = cr.fill_preserve();
        if es_sel {
            cr.set_source_rgb(0.235, 1.0, 0.392);
            cr.set_line_width(4.0);
        } else {
            cr.set_source_rgb(0.922, 0.859, 0.698);
            cr.set_line_width(1.8);
        }
        let _ = cr.stroke();
        dibujar_etiqueta(cr, p.x + 16.0, p.y + 4.0, &punto.nombre);
    }

    if let Some(inicio) = &nivel.mapa.inicio_jugador {
        let es_sel = seleccionado == Some(ReferenciaDeElemento::InicioJugador(inicio.id_objeto));
        let p = inicio.posicion;

        let sprite_jugador = inicio.anima.as_deref().or_else(|| {
            nivel
                .contenido
                .jugador
                .as_ref()
                .and_then(|j| nivel.contenido.meta.personajes.get(&j.personaje))
                .map(|pers| pers.sprite.as_str())
        });

        let mut dibujo_svg = false;
        if let Some(clave) = sprite_jugador {
            if !clave.is_empty() {
                let clave_cache = format!("{}::{}", nivel.id, clave);
                if let Some(escena) = cache.obtener_o_cargar(&clave_cache, || {
                    controlador.leer_svg_de_asset(clave, 0)
                }) {
                    let (w, h) = tamano_sprite_en_mapa(&nivel.assets_combinados, clave);
                    dibujar_escena_svg(
                        cr,
                        &escena,
                        p.x - w * 0.5,
                        p.y - h,
                        w,
                        h,
                        inicio.mira == DireccionDeMirada::Izquierda,
                    );
                    dibujo_svg = true;
                }
            }
        }

        cr.arc(p.x, p.y, if dibujo_svg { 10.0 } else { 17.0 }, 0.0, std::f64::consts::TAU);
        cr.set_source_rgb(0.235, 1.0, 0.392);
        let _ = cr.fill_preserve();
        if es_sel {
            cr.set_source_rgb(0.922, 0.859, 0.698);
            cr.set_line_width(4.0);
        } else {
            cr.set_source_rgb(0.055, 0.059, 0.067);
            cr.set_line_width(2.5);
        }
        let _ = cr.stroke();
        let flecha = match inicio.mira {
            DireccionDeMirada::Derecha => "→",
            DireccionDeMirada::Izquierda => "←",
        };
        dibujar_etiqueta(cr, p.x + 22.0, p.y + 5.0, &format!("inicioJugador {flecha}"));
    }
}

fn tamano_sprite_en_mapa(
    assets: &crate::dominio::assets::ManifiestoDeAssets,
    clave: &str,
) -> (f64, f64) {
    match assets.entradas.get(clave) {
        Some(EntradaDeAsset::Imagen { ancho, alto, .. })
        | Some(EntradaDeAsset::Animacion { ancho, alto, .. }) => {
            (ancho.clamp(48.0, 220.0), alto.clamp(60.0, 260.0))
        }
        _ => (90.0, 140.0),
    }
}

fn trazar_forma(cr: &cairo::Context, forma: &FormaDeArea) {
    match forma {
        FormaDeArea::Rectangulo(rect) => {
            cr.rectangle(rect.x, rect.y, rect.ancho, rect.alto);
        }
        FormaDeArea::Poligono(vertices) => {
            if let Some(primero) = vertices.first() {
                cr.move_to(primero.x, primero.y);
                for vertice in &vertices[1..] {
                    cr.line_to(vertice.x, vertice.y);
                }
                cr.close_path();
            }
        }
    }
}

fn dibujar_etiqueta(cr: &cairo::Context, x: f64, y: f64, texto: &str) {
    cr.set_font_size(13.0);
    cr.set_source_rgba(0.055, 0.059, 0.067, 0.90);
    cr.move_to(x + 1.0, y + 1.0);
    let _ = cr.show_text(texto);
    cr.set_source_rgb(0.922, 0.859, 0.698);
    cr.move_to(x, y);
    let _ = cr.show_text(texto);
}

#[cfg(test)]
mod pruebas_de_vista {
    use super::*;

    #[test]
    fn ajustar_deja_el_mapa_completo_dentro_de_la_vista() {
        let mapa = MapaDelNivel::nuevo_base();
        let mut vista = EstadoDelLienzo::default();
        for (ancho, alto) in [(440., 600.), (1000., 300.)] {
            vista.encuadrar(&mapa, ancho, alto);
            let sup = vista.pantalla_a_mapa(0., 0.);
            let inf = vista.pantalla_a_mapa(ancho, alto);
            assert!(sup.x < 0. && sup.y < 0.);
            assert!(inf.x > mapa.ancho_en_pixeles() && inf.y > mapa.alto_en_pixeles());
        }
    }

    #[test]
    fn ampliar_conserva_el_punto_central_y_suspende_el_ajuste() {
        let mut vista = EstadoDelLienzo::default();
        let centro = vista.pantalla_a_mapa(400., 250.);
        vista.ajustar_zoom(1.2, 800, 500);
        let nuevo = vista.pantalla_a_mapa(400., 250.);
        assert!((nuevo.x - centro.x).abs() < 1e-6);
        assert!((nuevo.y - centro.y).abs() < 1e-6);
        assert!(!vista.ajuste_automatico);
        vista.centrar();
        assert!(vista.ajuste_automatico);
    }
}
