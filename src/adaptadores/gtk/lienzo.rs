//! Lienzo 2D interactivo sobre `gtk4::DrawingArea` + Cairo.
//!
//! Soporta:
//! - Arrastrar y soltar piezas desde la paleta (`DropTarget` con clave `pieza:...`).
//! - Selección por clic, arrastre para mover y agarradera inferior derecha para redimensionar.
//! - Paneo (arrastre sobre fondo vacío) y zoom con rueda del ratón.
//! - Dibujo vectorial directo en Cairo (sin bitmaps gigantes en RAM).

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

use crate::aplicacion::controlador::ControladorDelIde;
use crate::dominio::geometria::Punto2D;
use crate::dominio::mapa::{
    ClaseDeDecorado, DireccionDeMirada, FormaDeArea, MapaDelNivel, PiezaDePaleta,
    ReferenciaDeElemento,
};

/// Estado ligero de cámara 2D (zoom y desplazamiento) y operación de arrastre en curso.
#[derive(Debug, Clone)]
pub struct EstadoDelLienzo {
    pub zoom: f64,
    pub desplazamiento_x: f64,
    pub desplazamiento_y: f64,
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
            desplazamiento_x: 24.0,
            desplazamiento_y: 24.0,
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

    pub fn ajustar_zoom(&mut self, factor: f64) {
        self.zoom = (self.zoom * factor).clamp(0.2, 2.5);
    }

    pub fn centrar(&mut self) {
        self.zoom = 0.55;
        self.desplazamiento_x = 24.0;
        self.desplazamiento_y = 24.0;
    }
}

/// Construye el widget `DrawingArea` conectado al `ControladorDelIde` y a un callback de refresco.
pub fn crear_lienzo_mapa(
    controlador: Rc<RefCell<ControladorDelIde>>,
    estado_lienzo: Rc<RefCell<EstadoDelLienzo>>,
    al_cambiar: Rc<dyn Fn()>,
) -> DrawingArea {
    let area = DrawingArea::new();
    area.set_hexpand(true);
    area.set_vexpand(true);
    area.set_content_width(680);
    area.set_content_height(460);

    // 1. Dibujo vectorial Cairo bajo demanda.
    {
        let ctrl = Rc::clone(&controlador);
        let estado = Rc::clone(&estado_lienzo);
        area.set_draw_func(move |_area, cr, ancho, alto| {
            dibujar_escenario(cr, ancho as f64, alto as f64, &ctrl.borrow(), &estado.borrow());
        });
    }

    // 2. Arrastrar y soltar piezas desde la paleta.
    let destino_soltar = DropTarget::new(glib::Type::STRING, gdk::DragAction::COPY);
    {
        let ctrl = Rc::clone(&controlador);
        let estado = Rc::clone(&estado_lienzo);
        let notificar = Rc::clone(&al_cambiar);
        let area_ref = area.clone();
        destino_soltar.connect_drop(move |_target, valor, x, y| {
            let Ok(clave) = valor.get::<String>() else {
                return false;
            };
            let Some(pieza) = PiezaDePaleta::desde_clave_drag(&clave) else {
                return false;
            };
            let punto_mapa = estado.borrow().pantalla_a_mapa(x, y);
            let insertado = ctrl
                .borrow_mut()
                .soltar_pieza_en_mapa(pieza, punto_mapa)
                .is_some();
            if insertado {
                area_ref.queue_draw();
                notificar();
            }
            insertado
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
            let zoom = estado.borrow().zoom;
            let punto_mapa = estado.borrow().pantalla_a_mapa(x, y);
            let radio = 18.0 / zoom;
            ctrl.borrow_mut().seleccionar_en_mapa(punto_mapa, radio);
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
            // Comprobar primero si se agarró la esquina de redimensionamiento del elemento activo.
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
                        if ctrl.borrow_mut().mover_elemento_seleccionado(dx, dy) {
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
                    if ctrl
                        .borrow_mut()
                        .redimensionar_elemento_seleccionado(nuevo_ancho, nuevo_alto)
                    {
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
                ctrl.borrow_mut().validar_nivel_activo();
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
            estado.borrow_mut().ajustar_zoom(factor);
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
) {
    // Fondo oscuro suave del área de trabajo.
    cr.set_source_rgb(0.11, 0.13, 0.16);
    cr.rectangle(0.0, 0.0, ancho, alto);
    let _ = cr.fill();

    let Some(nivel) = controlador.nivel_activo() else {
        cr.set_source_rgb(0.82, 0.85, 0.90);
        cr.set_font_size(16.0);
        cr.move_to(32.0, 60.0);
        let _ = cr.show_text("Abre o crea un proyecto para empezar a diseñar niveles.");
        return;
    };

    let mapa = &nivel.mapa;
    let visibilidad = controlador.visibilidad_capas();
    let seleccionado = controlador.elemento_seleccionado();

    let _ = cr.save();
    cr.translate(estado.desplazamiento_x, estado.desplazamiento_y);
    cr.scale(estado.zoom, estado.zoom);

    dibujar_fondo_y_cuadricula(cr, mapa, controlador.paso_cuadricula());

    if visibilidad.piso {
        dibujar_piso(cr, mapa, seleccionado);
    }
    if visibilidad.interaccion {
        dibujar_zonas_y_salida(cr, mapa, seleccionado);
    }
    if visibilidad.decorado {
        dibujar_decorado(cr, mapa, seleccionado);
    }
    if visibilidad.telones {
        dibujar_telones(cr, mapa, seleccionado);
    }
    if visibilidad.npcs {
        dibujar_npcs(cr, mapa, seleccionado);
    }
    if visibilidad.interaccion {
        dibujar_puntos_e_inicio(cr, mapa, seleccionado);
    }

    // Agarradera de redimensionamiento en la esquina inferior derecha del elemento seleccionado.
    if let Some(ref_sel) = seleccionado {
        if let Some(rect) = mapa.rectangulo_redimensionable(ref_sel) {
            let esquina = rect.esquina_inferior_derecha();
            let tam = 14.0 / estado.zoom;
            cr.set_source_rgb(1.0, 0.95, 0.35);
            cr.rectangle(esquina.x - tam * 0.5, esquina.y - tam * 0.5, tam, tam);
            let _ = cr.fill_preserve();
            cr.set_source_rgb(0.1, 0.1, 0.1);
            cr.set_line_width(2.0 / estado.zoom);
            let _ = cr.stroke();
        }
    }

    let _ = cr.restore();

    // Leyenda compacta de ayuda en la esquina superior izquierda.
    cr.set_source_rgba(0.08, 0.09, 0.12, 0.82);
    cr.rectangle(10.0, 10.0, 390.0, 26.0);
    let _ = cr.fill();
    cr.set_source_rgb(0.88, 0.91, 0.95);
    cr.set_font_size(12.0);
    cr.move_to(18.0, 27.0);
    let _ = cr.show_text(&format!(
        "Arrastra piezas desde la izquierda | Zoom {:.0}% | Cuadrícula {:.0}px",
        estado.zoom * 100.0,
        controlador.paso_cuadricula()
    ));
}

fn dibujar_fondo_y_cuadricula(cr: &cairo::Context, mapa: &MapaDelNivel, paso: f64) {
    let ancho = mapa.ancho_en_pixeles();
    let alto = mapa.alto_en_pixeles();

    cr.set_source_rgb(0.16, 0.19, 0.23);
    cr.rectangle(0.0, 0.0, ancho, alto);
    let _ = cr.fill();

    let paso_dibujo = if paso >= 20.0 { paso } else { 64.0 };
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.06);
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

    cr.set_source_rgba(0.6, 0.72, 0.88, 0.45);
    cr.set_line_width(3.0);
    cr.rectangle(0.0, 0.0, ancho, alto);
    let _ = cr.stroke();
}

fn dibujar_piso(
    cr: &cairo::Context,
    mapa: &MapaDelNivel,
    seleccionado: Option<ReferenciaDeElemento>,
) {
    for area in &mapa.piso {
        let es_sel = seleccionado == Some(ReferenciaDeElemento::Piso(area.id_objeto));
        trazar_forma(cr, &area.forma);
        cr.set_source_rgba(0.22, 0.78, 0.45, 0.25);
        let _ = cr.fill_preserve();
        if es_sel {
            cr.set_source_rgb(1.0, 0.95, 0.35);
            cr.set_line_width(4.0);
        } else {
            cr.set_source_rgba(0.28, 0.88, 0.52, 0.85);
            cr.set_line_width(2.0);
        }
        let _ = cr.stroke();

        if let Some(caja) = area.forma.caja_envolvente() {
            dibujar_etiqueta(cr, caja.x + 8.0, caja.y + 22.0, &format!("Piso: {}", area.nombre));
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
        cr.set_source_rgba(0.25, 0.55, 0.96, 0.22);
        let _ = cr.fill_preserve();
        cr.set_source_rgb(
            if es_sel { 1.0 } else { 0.35 },
            if es_sel { 0.95 } else { 0.65 },
            if es_sel { 0.35 } else { 1.0 },
        );
        cr.set_line_width(if es_sel { 4.0 } else { 2.0 });
        let _ = cr.stroke();

        if let Some(caja) = zona.forma.caja_envolvente() {
            dibujar_etiqueta(cr, caja.x + 8.0, caja.y + 22.0, &format!("Zona: {}", zona.nombre));
        }
    }

    if let Some(salida) = &mapa.salida {
        let es_sel = seleccionado == Some(ReferenciaDeElemento::Salida(salida.id_objeto));
        trazar_forma(cr, &salida.forma);
        cr.set_source_rgba(0.68, 0.35, 0.95, 0.30);
        let _ = cr.fill_preserve();
        cr.set_source_rgb(
            if es_sel { 1.0 } else { 0.78 },
            if es_sel { 0.95 } else { 0.45 },
            if es_sel { 0.35 } else { 1.0 },
        );
        cr.set_line_width(if es_sel { 4.0 } else { 2.5 });
        let _ = cr.stroke();

        if let Some(caja) = salida.forma.caja_envolvente() {
            dibujar_etiqueta(cr, caja.x + 8.0, caja.y + 22.0, "Salida");
        }
    }
}

fn dibujar_decorado(
    cr: &cairo::Context,
    mapa: &MapaDelNivel,
    seleccionado: Option<ReferenciaDeElemento>,
) {
    for obj in &mapa.decorado {
        let es_sel = seleccionado == Some(ReferenciaDeElemento::Decorado(obj.id_objeto));
        let r = obj.rectangulo;
        cr.rectangle(r.x, r.y, r.ancho, r.alto);

        match obj.clase {
            ClaseDeDecorado::Parado => cr.set_source_rgba(0.90, 0.30, 0.28, 0.42),
            ClaseDeDecorado::Plano => cr.set_source_rgba(0.96, 0.62, 0.20, 0.35),
            ClaseDeDecorado::Colgado => cr.set_source_rgba(0.96, 0.82, 0.25, 0.35),
        }
        let _ = cr.fill_preserve();

        if es_sel {
            cr.set_source_rgb(1.0, 0.95, 0.35);
            cr.set_line_width(4.0);
        } else {
            match obj.clase {
                ClaseDeDecorado::Parado => cr.set_source_rgb(0.98, 0.42, 0.38),
                ClaseDeDecorado::Plano => cr.set_source_rgb(0.98, 0.70, 0.28),
                ClaseDeDecorado::Colgado => cr.set_source_rgb(1.0, 0.88, 0.38),
            }
            cr.set_line_width(2.0);
        }
        let _ = cr.stroke();

        let texto = if obj.asset.is_empty() {
            format!("{} ({})", obj.nombre, obj.clase.como_texto())
        } else {
            format!("{} [{}]", obj.nombre, obj.asset)
        };
        dibujar_etiqueta(cr, r.x + 6.0, r.y + 20.0, &texto);
    }
}

fn dibujar_telones(
    cr: &cairo::Context,
    mapa: &MapaDelNivel,
    seleccionado: Option<ReferenciaDeElemento>,
) {
    for telon in &mapa.telones {
        let es_sel = seleccionado == Some(ReferenciaDeElemento::Telon(telon.id_objeto));
        cr.move_to(telon.inicio.x, telon.inicio.y);
        cr.line_to(telon.fin.x, telon.fin.y);
        if es_sel {
            cr.set_source_rgb(1.0, 0.95, 0.35);
            cr.set_line_width(8.0);
        } else {
            cr.set_source_rgb(0.20, 0.85, 0.92);
            cr.set_line_width(6.0);
        }
        let _ = cr.stroke();

        let medio_x = (telon.inicio.x + telon.fin.x) * 0.5;
        let medio_y = (telon.inicio.y + telon.fin.y) * 0.5;
        dibujar_etiqueta(
            cr,
            medio_x + 8.0,
            medio_y - 8.0,
            &format!("Telón: {} ({:.0}px)", telon.nombre, telon.alto_en_pixeles),
        );
    }
}

fn dibujar_npcs(
    cr: &cairo::Context,
    mapa: &MapaDelNivel,
    seleccionado: Option<ReferenciaDeElemento>,
) {
    for npc in &mapa.npcs {
        let es_sel = seleccionado == Some(ReferenciaDeElemento::Npc(npc.id_objeto));
        let p = npc.posicion;
        cr.arc(p.x, p.y, 16.0, 0.0, std::f64::consts::TAU);
        cr.set_source_rgb(0.98, 0.76, 0.22);
        let _ = cr.fill_preserve();
        cr.set_source_rgb(
            if es_sel { 1.0 } else { 0.15 },
            if es_sel { 1.0 } else { 0.12 },
            if es_sel { 1.0 } else { 0.08 },
        );
        cr.set_line_width(if es_sel { 4.0 } else { 2.0 });
        let _ = cr.stroke();

        let flecha = match npc.mira {
            DireccionDeMirada::Derecha => "→",
            DireccionDeMirada::Izquierda => "←",
        };
        dibujar_etiqueta(
            cr,
            p.x + 20.0,
            p.y + 5.0,
            &format!("NPC {} ({}) {flecha}", npc.nombre, npc.id_personaje),
        );
    }
}

fn dibujar_puntos_e_inicio(
    cr: &cairo::Context,
    mapa: &MapaDelNivel,
    seleccionado: Option<ReferenciaDeElemento>,
) {
    for punto in &mapa.puntos {
        let es_sel = seleccionado == Some(ReferenciaDeElemento::Punto(punto.id_objeto));
        let p = punto.posicion;
        cr.move_to(p.x, p.y - 12.0);
        cr.line_to(p.x + 12.0, p.y);
        cr.line_to(p.x, p.y + 12.0);
        cr.line_to(p.x - 12.0, p.y);
        cr.close_path();
        cr.set_source_rgb(0.95, 0.35, 0.72);
        let _ = cr.fill_preserve();
        cr.set_source_rgb(1.0, 1.0, if es_sel { 0.3 } else { 1.0 });
        cr.set_line_width(if es_sel { 4.0 } else { 2.0 });
        let _ = cr.stroke();
        dibujar_etiqueta(cr, p.x + 16.0, p.y + 4.0, &punto.nombre);
    }

    if let Some(inicio) = &mapa.inicio_jugador {
        let es_sel = seleccionado == Some(ReferenciaDeElemento::InicioJugador(inicio.id_objeto));
        let p = inicio.posicion;
        cr.arc(p.x, p.y, 18.0, 0.0, std::f64::consts::TAU);
        cr.set_source_rgb(0.18, 0.88, 0.76);
        let _ = cr.fill_preserve();
        cr.set_source_rgb(
            if es_sel { 1.0 } else { 0.05 },
            if es_sel { 0.95 } else { 0.25 },
            if es_sel { 0.35 } else { 0.22 },
        );
        cr.set_line_width(if es_sel { 4.5 } else { 2.5 });
        let _ = cr.stroke();
        let flecha = match inicio.mira {
            DireccionDeMirada::Derecha => "→",
            DireccionDeMirada::Izquierda => "←",
        };
        dibujar_etiqueta(cr, p.x + 22.0, p.y + 5.0, &format!("Inicio jugador {flecha}"));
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
    cr.set_font_size(14.0);
    cr.set_source_rgba(0.05, 0.06, 0.08, 0.85);
    cr.move_to(x + 1.0, y + 1.0);
    let _ = cr.show_text(texto);
    cr.set_source_rgb(0.96, 0.97, 0.99);
    cr.move_to(x, y);
    let _ = cr.show_text(texto);
}
