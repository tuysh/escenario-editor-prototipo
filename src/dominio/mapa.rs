//! Modelo de dominio del mapa de Tiled (`.tmj`) usado por escenario-engine 3.0.
//!
//! Contiene las 6 capas oficiales (`suelo`, `telones`, `decorado`, `npcs`, `interaccion`, `piso`),
//! más utilidades puras para seleccionar, arrastrar, soltar desde paleta, redimensionar y borrar.

use crate::dominio::geometria::{
    caja_envolvente, distancia_a_segmento, punto_dentro_de_poligono, Punto2D, Rectangulo,
};

/// Dirección horizontal a la que mira un personaje.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DireccionDeMirada {
    Derecha,
    Izquierda,
}

impl DireccionDeMirada {
    pub fn como_texto(self) -> &'static str {
        match self {
            DireccionDeMirada::Derecha => "derecha",
            DireccionDeMirada::Izquierda => "izquierda",
        }
    }

    pub fn desde_texto(texto: &str) -> Option<Self> {
        match texto {
            "derecha" => Some(DireccionDeMirada::Derecha),
            "izquierda" => Some(DireccionDeMirada::Izquierda),
            _ => None,
        }
    }
}

/// Catálogo oficial de clases de la capa `decorado` en escenario-engine 3.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaseDeDecorado {
    Parado,
    Plano,
    Colgado,
}

impl ClaseDeDecorado {
    pub fn como_texto(self) -> &'static str {
        match self {
            ClaseDeDecorado::Parado => "parado",
            ClaseDeDecorado::Plano => "plano",
            ClaseDeDecorado::Colgado => "colgado",
        }
    }

    pub fn desde_texto(texto: &str) -> Option<Self> {
        match texto {
            "parado" => Some(ClaseDeDecorado::Parado),
            "plano" => Some(ClaseDeDecorado::Plano),
            "colgado" => Some(ClaseDeDecorado::Colgado),
            _ => None,
        }
    }
}

/// Capa de imagen `suelo` vista desde arriba.
#[derive(Debug, Clone, PartialEq)]
pub struct CapaDeSuelo {
    pub imagen: String,
    pub asset: String,
    pub desplazamiento: Punto2D,
}

/// Telón vertical definido por una línea de dos puntos y su altura en píxeles.
#[derive(Debug, Clone, PartialEq)]
pub struct Telon {
    pub id_objeto: u32,
    pub nombre: String,
    pub inicio: Punto2D,
    pub fin: Punto2D,
    pub asset: String,
    pub alto_en_pixeles: f64,
}

/// Objeto del decorado (huella rectangular en el piso).
#[derive(Debug, Clone, PartialEq)]
pub struct ObjetoDeDecorado {
    pub id_objeto: u32,
    pub nombre: String,
    pub clase: ClaseDeDecorado,
    pub rectangulo: Rectangulo,
    pub asset: String,
    pub id_logico: Option<String>,
    pub altura_en_pixeles: Option<f64>,
    pub visible_cuando: Option<String>,
}

/// Personaje no jugable colocado en la capa `npcs`.
#[derive(Debug, Clone, PartialEq)]
pub struct NpcEnMapa {
    pub id_objeto: u32,
    pub nombre: String,
    pub id_personaje: String,
    pub posicion: Punto2D,
    pub mira: DireccionDeMirada,
    pub anima: Option<String>,
}

/// Punto inicial del jugador en la capa `interaccion`.
#[derive(Debug, Clone, PartialEq)]
pub struct InicioDelJugador {
    pub id_objeto: u32,
    pub nombre: String,
    pub posicion: Punto2D,
    pub mira: DireccionDeMirada,
    pub anima: Option<String>,
}

/// Punto con nombre para los pasos `camina`, `aparece` y `mira`.
#[derive(Debug, Clone, PartialEq)]
pub struct PuntoDeNavegacion {
    pub id_objeto: u32,
    pub nombre: String,
    pub posicion: Punto2D,
}

/// Forma de un área (salida, zona o piso): rectángulo o polígono en coordenadas absolutas del mapa.
#[derive(Debug, Clone, PartialEq)]
pub enum FormaDeArea {
    Rectangulo(Rectangulo),
    Poligono(Vec<Punto2D>),
}

impl FormaDeArea {
    pub fn contiene_punto(&self, punto: Punto2D) -> bool {
        match self {
            FormaDeArea::Rectangulo(rect) => rect.contiene_punto(punto),
            FormaDeArea::Poligono(vertices) => punto_dentro_de_poligono(punto, vertices),
        }
    }

    pub fn trasladar(&mut self, dx: f64, dy: f64) {
        match self {
            FormaDeArea::Rectangulo(rect) => {
                rect.x += dx;
                rect.y += dy;
            }
            FormaDeArea::Poligono(vertices) => {
                for vertice in vertices {
                    vertice.x += dx;
                    vertice.y += dy;
                }
            }
        }
    }

    pub fn caja_envolvente(&self) -> Option<Rectangulo> {
        match self {
            FormaDeArea::Rectangulo(rect) => Some(*rect),
            FormaDeArea::Poligono(vertices) => caja_envolvente(vertices),
        }
    }
}

/// Área de salida del nivel en la capa `interaccion`.
#[derive(Debug, Clone, PartialEq)]
pub struct SalidaEnMapa {
    pub id_objeto: u32,
    pub nombre: String,
    pub forma: FormaDeArea,
}

/// Zona interactiva (comentarios o disparador de cinemática) en `interaccion`.
#[derive(Debug, Clone, PartialEq)]
pub struct ZonaEnMapa {
    pub id_objeto: u32,
    pub nombre: String,
    pub forma: FormaDeArea,
    pub grupo: Option<String>,
    pub espera_en_segundos: Option<f64>,
}

/// Polígono o rectángulo caminable de la capa `piso`.
#[derive(Debug, Clone, PartialEq)]
pub struct AreaDePiso {
    pub id_objeto: u32,
    pub nombre: String,
    pub forma: FormaDeArea,
}

/// Identifica de forma estable cualquier elemento editable del mapa por su tipo y su `id_objeto`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReferenciaDeElemento {
    Telon(u32),
    Decorado(u32),
    Npc(u32),
    InicioJugador(u32),
    Punto(u32),
    Salida(u32),
    Zona(u32),
    Piso(u32),
}

/// Tipos de piezas que el usuario puede arrastrar desde la paleta al lienzo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PiezaDePaleta {
    DecoradoParado,
    DecoradoPlano,
    DecoradoColgado,
    Npc,
    InicioJugador,
    Punto,
    Zona,
    Salida,
    Telon,
    Piso,
}

impl PiezaDePaleta {
    pub const TODAS: &'static [PiezaDePaleta] = &[
        PiezaDePaleta::DecoradoParado,
        PiezaDePaleta::DecoradoPlano,
        PiezaDePaleta::DecoradoColgado,
        PiezaDePaleta::Npc,
        PiezaDePaleta::InicioJugador,
        PiezaDePaleta::Punto,
        PiezaDePaleta::Zona,
        PiezaDePaleta::Salida,
        PiezaDePaleta::Telon,
        PiezaDePaleta::Piso,
    ];

    pub fn etiqueta(self) -> &'static str {
        match self {
            PiezaDePaleta::DecoradoParado => "Decorado parado",
            PiezaDePaleta::DecoradoPlano => "Decorado plano",
            PiezaDePaleta::DecoradoColgado => "Decorado colgado",
            PiezaDePaleta::Npc => "NPC",
            PiezaDePaleta::InicioJugador => "Inicio jugador",
            PiezaDePaleta::Punto => "Punto",
            PiezaDePaleta::Zona => "Zona",
            PiezaDePaleta::Salida => "Salida",
            PiezaDePaleta::Telon => "Telón",
            PiezaDePaleta::Piso => "Piso caminable",
        }
    }

    pub fn clave_drag(self) -> &'static str {
        match self {
            PiezaDePaleta::DecoradoParado => "pieza:parado",
            PiezaDePaleta::DecoradoPlano => "pieza:plano",
            PiezaDePaleta::DecoradoColgado => "pieza:colgado",
            PiezaDePaleta::Npc => "pieza:npc",
            PiezaDePaleta::InicioJugador => "pieza:inicioJugador",
            PiezaDePaleta::Punto => "pieza:punto",
            PiezaDePaleta::Zona => "pieza:zona",
            PiezaDePaleta::Salida => "pieza:salida",
            PiezaDePaleta::Telon => "pieza:telon",
            PiezaDePaleta::Piso => "pieza:piso",
        }
    }

    pub fn desde_clave_drag(clave: &str) -> Option<Self> {
        match clave {
            "pieza:parado" => Some(PiezaDePaleta::DecoradoParado),
            "pieza:plano" => Some(PiezaDePaleta::DecoradoPlano),
            "pieza:colgado" => Some(PiezaDePaleta::DecoradoColgado),
            "pieza:npc" => Some(PiezaDePaleta::Npc),
            "pieza:inicioJugador" => Some(PiezaDePaleta::InicioJugador),
            "pieza:punto" => Some(PiezaDePaleta::Punto),
            "pieza:zona" => Some(PiezaDePaleta::Zona),
            "pieza:salida" => Some(PiezaDePaleta::Salida),
            "pieza:telon" => Some(PiezaDePaleta::Telon),
            "pieza:piso" => Some(PiezaDePaleta::Piso),
            _ => None,
        }
    }
}

/// Visibilidad de cada capa en el lienzo del editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisibilidadDeCapas {
    pub suelo: bool,
    pub telones: bool,
    pub decorado: bool,
    pub npcs: bool,
    pub interaccion: bool,
    pub piso: bool,
}

impl Default for VisibilidadDeCapas {
    fn default() -> Self {
        Self {
            suelo: true,
            telones: true,
            decorado: true,
            npcs: true,
            interaccion: true,
            piso: true,
        }
    }
}

/// Mapa completo de un nivel de escenario-engine.
#[derive(Debug, Clone, PartialEq)]
pub struct MapaDelNivel {
    pub ancho_en_cuadros: u32,
    pub alto_en_cuadros: u32,
    pub tamano_de_cuadro_en_pixeles: u32,
    pub suelo: Option<CapaDeSuelo>,
    pub telones: Vec<Telon>,
    pub decorado: Vec<ObjetoDeDecorado>,
    pub npcs: Vec<NpcEnMapa>,
    pub inicio_jugador: Option<InicioDelJugador>,
    pub puntos: Vec<PuntoDeNavegacion>,
    pub salida: Option<SalidaEnMapa>,
    pub zonas: Vec<ZonaEnMapa>,
    pub piso: Vec<AreaDePiso>,
    pub siguiente_id_objeto: u32,
}

impl MapaDelNivel {
    /// Crea un mapa mínimo listo para empezar a arrastrar piezas, con un piso caminable inicial.
    pub fn nuevo_base() -> Self {
        Self {
            ancho_en_cuadros: 32,
            alto_en_cuadros: 12,
            tamano_de_cuadro_en_pixeles: 64,
            suelo: None,
            telones: Vec::new(),
            decorado: Vec::new(),
            npcs: Vec::new(),
            inicio_jugador: Some(InicioDelJugador {
                id_objeto: 1,
                nombre: "Inicio".to_string(),
                posicion: Punto2D::nuevo(260.0, 480.0),
                mira: DireccionDeMirada::Derecha,
                anima: None,
            }),
            puntos: Vec::new(),
            salida: None,
            zonas: Vec::new(),
            piso: vec![AreaDePiso {
                id_objeto: 2,
                nombre: "Piso principal".to_string(),
                forma: FormaDeArea::Rectangulo(Rectangulo::nuevo(40.0, 200.0, 1960.0, 520.0)),
            }],
            siguiente_id_objeto: 3,
        }
    }

    pub fn ancho_en_pixeles(&self) -> f64 {
        f64::from(self.ancho_en_cuadros * self.tamano_de_cuadro_en_pixeles)
    }

    pub fn alto_en_pixeles(&self) -> f64 {
        f64::from(self.alto_en_cuadros * self.tamano_de_cuadro_en_pixeles)
    }

    pub fn reservar_id_objeto(&mut self) -> u32 {
        let id = self.siguiente_id_objeto.max(1);
        self.siguiente_id_objeto = id + 1;
        id
    }

    /// Comprueba si un punto cae dentro de al menos un área caminable de la capa `piso`.
    pub fn punto_esta_en_piso(&self, punto: Punto2D) -> bool {
        self.piso.iter().any(|area| area.forma.contiene_punto(punto))
    }

    /// Crea y agrega un nuevo elemento al soltar una pieza de la paleta en `posicion`.
    pub fn insertar_pieza(&mut self, pieza: PiezaDePaleta, posicion: Punto2D) -> ReferenciaDeElemento {
        let id = self.reservar_id_objeto();
        match pieza {
            PiezaDePaleta::DecoradoParado => {
                self.decorado.push(ObjetoDeDecorado {
                    id_objeto: id,
                    nombre: format!("Objeto {id}"),
                    clase: ClaseDeDecorado::Parado,
                    rectangulo: Rectangulo::nuevo(posicion.x - 60.0, posicion.y - 30.0, 120.0, 60.0),
                    asset: String::new(),
                    id_logico: None,
                    altura_en_pixeles: None,
                    visible_cuando: None,
                });
                ReferenciaDeElemento::Decorado(id)
            }
            PiezaDePaleta::DecoradoPlano => {
                self.decorado.push(ObjetoDeDecorado {
                    id_objeto: id,
                    nombre: format!("Tapete {id}"),
                    clase: ClaseDeDecorado::Plano,
                    rectangulo: Rectangulo::nuevo(posicion.x - 80.0, posicion.y - 45.0, 160.0, 90.0),
                    asset: String::new(),
                    id_logico: None,
                    altura_en_pixeles: None,
                    visible_cuando: None,
                });
                ReferenciaDeElemento::Decorado(id)
            }
            PiezaDePaleta::DecoradoColgado => {
                self.decorado.push(ObjetoDeDecorado {
                    id_objeto: id,
                    nombre: format!("Colgado {id}"),
                    clase: ClaseDeDecorado::Colgado,
                    rectangulo: Rectangulo::nuevo(posicion.x - 100.0, posicion.y - 10.0, 200.0, 20.0),
                    asset: String::new(),
                    id_logico: None,
                    altura_en_pixeles: Some(220.0),
                    visible_cuando: None,
                });
                ReferenciaDeElemento::Decorado(id)
            }
            PiezaDePaleta::Npc => {
                let id_personaje = format!("npc_{id}");
                self.npcs.push(NpcEnMapa {
                    id_objeto: id,
                    nombre: format!("NPC {id}"),
                    id_personaje,
                    posicion,
                    mira: DireccionDeMirada::Izquierda,
                    anima: None,
                });
                ReferenciaDeElemento::Npc(id)
            }
            PiezaDePaleta::InicioJugador => {
                let id_final = self
                    .inicio_jugador
                    .as_ref()
                    .map(|inicio| inicio.id_objeto)
                    .unwrap_or(id);
                self.inicio_jugador = Some(InicioDelJugador {
                    id_objeto: id_final,
                    nombre: "Inicio".to_string(),
                    posicion,
                    mira: DireccionDeMirada::Derecha,
                    anima: None,
                });
                ReferenciaDeElemento::InicioJugador(id_final)
            }
            PiezaDePaleta::Punto => {
                self.puntos.push(PuntoDeNavegacion {
                    id_objeto: id,
                    nombre: format!("punto_{id}"),
                    posicion,
                });
                ReferenciaDeElemento::Punto(id)
            }
            PiezaDePaleta::Zona => {
                self.zonas.push(ZonaEnMapa {
                    id_objeto: id,
                    nombre: format!("zona_{id}"),
                    forma: FormaDeArea::Rectangulo(Rectangulo::nuevo(
                        posicion.x - 100.0,
                        posicion.y - 75.0,
                        200.0,
                        150.0,
                    )),
                    grupo: None,
                    espera_en_segundos: Some(20.0),
                });
                ReferenciaDeElemento::Zona(id)
            }
            PiezaDePaleta::Salida => {
                let id_final = self.salida.as_ref().map(|s| s.id_objeto).unwrap_or(id);
                self.salida = Some(SalidaEnMapa {
                    id_objeto: id_final,
                    nombre: "Salida".to_string(),
                    forma: FormaDeArea::Rectangulo(Rectangulo::nuevo(
                        posicion.x - 60.0,
                        posicion.y - 100.0,
                        120.0,
                        200.0,
                    )),
                });
                ReferenciaDeElemento::Salida(id_final)
            }
            PiezaDePaleta::Telon => {
                self.telones.push(Telon {
                    id_objeto: id,
                    nombre: format!("Telón {id}"),
                    inicio: Punto2D::nuevo(posicion.x - 200.0, posicion.y),
                    fin: Punto2D::nuevo(posicion.x + 200.0, posicion.y),
                    asset: String::new(),
                    alto_en_pixeles: 450.0,
                });
                ReferenciaDeElemento::Telon(id)
            }
            PiezaDePaleta::Piso => {
                self.piso.push(AreaDePiso {
                    id_objeto: id,
                    nombre: format!("Piso {id}"),
                    forma: FormaDeArea::Rectangulo(Rectangulo::nuevo(
                        posicion.x - 160.0,
                        posicion.y - 100.0,
                        320.0,
                        200.0,
                    )),
                });
                ReferenciaDeElemento::Piso(id)
            }
        }
    }

    /// Busca el elemento visible más cercano arriba del punto en el lienzo (priorizando puntos y NPCs).
    pub fn buscar_elemento_en(
        &self,
        punto: Punto2D,
        radio_de_punto_en_pixeles: f64,
        visibilidad: VisibilidadDeCapas,
    ) -> Option<ReferenciaDeElemento> {
        if visibilidad.interaccion {
            if let Some(inicio) = &self.inicio_jugador {
                if inicio.posicion.distancia_a(punto) <= radio_de_punto_en_pixeles {
                    return Some(ReferenciaDeElemento::InicioJugador(inicio.id_objeto));
                }
            }
            for punto_nav in self.puntos.iter().rev() {
                if punto_nav.posicion.distancia_a(punto) <= radio_de_punto_en_pixeles {
                    return Some(ReferenciaDeElemento::Punto(punto_nav.id_objeto));
                }
            }
        }

        if visibilidad.npcs {
            for npc in self.npcs.iter().rev() {
                if npc.posicion.distancia_a(punto) <= radio_de_punto_en_pixeles {
                    return Some(ReferenciaDeElemento::Npc(npc.id_objeto));
                }
            }
        }

        if visibilidad.decorado {
            for objeto in self.decorado.iter().rev() {
                if objeto.rectangulo.contiene_punto(punto) {
                    return Some(ReferenciaDeElemento::Decorado(objeto.id_objeto));
                }
            }
        }

        if visibilidad.telones {
            for telon in self.telones.iter().rev() {
                if distancia_a_segmento(punto, telon.inicio, telon.fin) <= radio_de_punto_en_pixeles {
                    return Some(ReferenciaDeElemento::Telon(telon.id_objeto));
                }
            }
        }

        if visibilidad.interaccion {
            if let Some(salida) = &self.salida {
                if salida.forma.contiene_punto(punto) {
                    return Some(ReferenciaDeElemento::Salida(salida.id_objeto));
                }
            }
            for zona in self.zonas.iter().rev() {
                if zona.forma.contiene_punto(punto) {
                    return Some(ReferenciaDeElemento::Zona(zona.id_objeto));
                }
            }
        }

        if visibilidad.piso {
            for area in self.piso.iter().rev() {
                if area.forma.contiene_punto(punto) {
                    return Some(ReferenciaDeElemento::Piso(area.id_objeto));
                }
            }
        }

        None
    }

    /// Comprueba si `punto` cae sobre la agarradera de redimensionamiento del elemento seleccionado.
    pub fn toca_agarradera_de_tamano(
        &self,
        referencia: ReferenciaDeElemento,
        punto: Punto2D,
        radio_en_pixeles: f64,
    ) -> bool {
        match self.rectangulo_redimensionable(referencia) {
            Some(rect) => rect.esquina_inferior_derecha().distancia_a(punto) <= radio_en_pixeles,
            None => false,
        }
    }

    pub fn rectangulo_redimensionable(&self, referencia: ReferenciaDeElemento) -> Option<Rectangulo> {
        match referencia {
            ReferenciaDeElemento::Decorado(id) => self
                .decorado
                .iter()
                .find(|o| o.id_objeto == id)
                .map(|o| o.rectangulo),
            ReferenciaDeElemento::Zona(id) => self
                .zonas
                .iter()
                .find(|z| z.id_objeto == id)
                .and_then(|z| match z.forma {
                    FormaDeArea::Rectangulo(rect) => Some(rect),
                    FormaDeArea::Poligono(_) => None,
                }),
            ReferenciaDeElemento::Salida(id) => self
                .salida
                .as_ref()
                .filter(|s| s.id_objeto == id)
                .and_then(|s| match s.forma {
                    FormaDeArea::Rectangulo(rect) => Some(rect),
                    FormaDeArea::Poligono(_) => None,
                }),
            ReferenciaDeElemento::Piso(id) => self
                .piso
                .iter()
                .find(|p| p.id_objeto == id)
                .and_then(|p| match p.forma {
                    FormaDeArea::Rectangulo(rect) => Some(rect),
                    FormaDeArea::Poligono(_) => None,
                }),
            _ => None,
        }
    }

    /// Mueve un elemento por `(dx, dy)` píxeles. Devuelve `true` si existía.
    pub fn trasladar_elemento(&mut self, referencia: ReferenciaDeElemento, dx: f64, dy: f64) -> bool {
        match referencia {
            ReferenciaDeElemento::Telon(id) => {
                if let Some(telon) = self.telones.iter_mut().find(|t| t.id_objeto == id) {
                    telon.inicio.x += dx;
                    telon.inicio.y += dy;
                    telon.fin.x += dx;
                    telon.fin.y += dy;
                    return true;
                }
            }
            ReferenciaDeElemento::Decorado(id) => {
                if let Some(objeto) = self.decorado.iter_mut().find(|o| o.id_objeto == id) {
                    objeto.rectangulo.x += dx;
                    objeto.rectangulo.y += dy;
                    return true;
                }
            }
            ReferenciaDeElemento::Npc(id) => {
                if let Some(npc) = self.npcs.iter_mut().find(|n| n.id_objeto == id) {
                    npc.posicion.x += dx;
                    npc.posicion.y += dy;
                    return true;
                }
            }
            ReferenciaDeElemento::InicioJugador(id) => {
                if let Some(inicio) = &mut self.inicio_jugador {
                    if inicio.id_objeto == id {
                        inicio.posicion.x += dx;
                        inicio.posicion.y += dy;
                        return true;
                    }
                }
            }
            ReferenciaDeElemento::Punto(id) => {
                if let Some(punto) = self.puntos.iter_mut().find(|p| p.id_objeto == id) {
                    punto.posicion.x += dx;
                    punto.posicion.y += dy;
                    return true;
                }
            }
            ReferenciaDeElemento::Salida(id) => {
                if let Some(salida) = &mut self.salida {
                    if salida.id_objeto == id {
                        salida.forma.trasladar(dx, dy);
                        return true;
                    }
                }
            }
            ReferenciaDeElemento::Zona(id) => {
                if let Some(zona) = self.zonas.iter_mut().find(|z| z.id_objeto == id) {
                    zona.forma.trasladar(dx, dy);
                    return true;
                }
            }
            ReferenciaDeElemento::Piso(id) => {
                if let Some(piso) = self.piso.iter_mut().find(|p| p.id_objeto == id) {
                    piso.forma.trasladar(dx, dy);
                    return true;
                }
            }
        }
        false
    }

    /// Ajusta el ancho y alto de un elemento rectangular respetando un tamaño mínimo de 10 px.
    pub fn redimensionar_elemento(
        &mut self,
        referencia: ReferenciaDeElemento,
        nuevo_ancho: f64,
        nuevo_alto: f64,
    ) -> bool {
        let ancho = nuevo_ancho.max(10.0);
        let alto = nuevo_alto.max(10.0);
        match referencia {
            ReferenciaDeElemento::Decorado(id) => {
                if let Some(objeto) = self.decorado.iter_mut().find(|o| o.id_objeto == id) {
                    objeto.rectangulo.ancho = ancho;
                    objeto.rectangulo.alto = alto;
                    return true;
                }
            }
            ReferenciaDeElemento::Zona(id) => {
                if let Some(zona) = self.zonas.iter_mut().find(|z| z.id_objeto == id) {
                    if let FormaDeArea::Rectangulo(rect) = &mut zona.forma {
                        rect.ancho = ancho;
                        rect.alto = alto;
                        return true;
                    }
                }
            }
            ReferenciaDeElemento::Salida(id) => {
                if let Some(salida) = &mut self.salida {
                    if salida.id_objeto == id {
                        if let FormaDeArea::Rectangulo(rect) = &mut salida.forma {
                            rect.ancho = ancho;
                            rect.alto = alto;
                            return true;
                        }
                    }
                }
            }
            ReferenciaDeElemento::Piso(id) => {
                if let Some(piso) = self.piso.iter_mut().find(|p| p.id_objeto == id) {
                    if let FormaDeArea::Rectangulo(rect) = &mut piso.forma {
                        rect.ancho = ancho;
                        rect.alto = alto;
                        return true;
                    }
                }
            }
            _ => {}
        }
        false
    }

    /// Elimina el elemento indicado del mapa. Devuelve `true` si se eliminó.
    pub fn eliminar_elemento(&mut self, referencia: ReferenciaDeElemento) -> bool {
        match referencia {
            ReferenciaDeElemento::Telon(id) => {
                let antes = self.telones.len();
                self.telones.retain(|t| t.id_objeto != id);
                self.telones.len() != antes
            }
            ReferenciaDeElemento::Decorado(id) => {
                let antes = self.decorado.len();
                self.decorado.retain(|o| o.id_objeto != id);
                self.decorado.len() != antes
            }
            ReferenciaDeElemento::Npc(id) => {
                let antes = self.npcs.len();
                self.npcs.retain(|n| n.id_objeto != id);
                self.npcs.len() != antes
            }
            ReferenciaDeElemento::InicioJugador(id) => {
                if self.inicio_jugador.as_ref().map(|i| i.id_objeto) == Some(id) {
                    self.inicio_jugador = None;
                    return true;
                }
                false
            }
            ReferenciaDeElemento::Punto(id) => {
                let antes = self.puntos.len();
                self.puntos.retain(|p| p.id_objeto != id);
                self.puntos.len() != antes
            }
            ReferenciaDeElemento::Salida(id) => {
                if self.salida.as_ref().map(|s| s.id_objeto) == Some(id) {
                    self.salida = None;
                    return true;
                }
                false
            }
            ReferenciaDeElemento::Zona(id) => {
                let antes = self.zonas.len();
                self.zonas.retain(|z| z.id_objeto != id);
                self.zonas.len() != antes
            }
            ReferenciaDeElemento::Piso(id) => {
                let antes = self.piso.len();
                self.piso.retain(|p| p.id_objeto != id);
                self.piso.len() != antes
            }
        }
    }

    /// Coloca un asset visual (imagen o animación) sobre el mapa según el modo elegido,
    /// asignando su clave y proporciones reales estilo Godot.
    pub fn colocar_asset_visual(
        &mut self,
        clave: &str,
        archivo_relativo: &str,
        ancho_svg: f64,
        alto_svg: f64,
        posicion: Punto2D,
        modo: ModoDeColocacionDeAsset,
    ) -> Option<ReferenciaDeElemento> {
        let modo_resuelto = match modo {
            ModoDeColocacionDeAsset::Automatico => {
                if clave.starts_with("suelo") {
                    ModoDeColocacionDeAsset::Suelo
                } else if clave.starts_with("telon") {
                    ModoDeColocacionDeAsset::Telon
                } else if clave.starts_with("spr_") {
                    ModoDeColocacionDeAsset::Npc
                } else {
                    ModoDeColocacionDeAsset::DecoradoParado
                }
            }
            otro => otro,
        };

        let nombre_bonito = clave.replace('_', " ");
        let id = self.reservar_id_objeto();

        match modo_resuelto {
            ModoDeColocacionDeAsset::Automatico => None,
            ModoDeColocacionDeAsset::DecoradoParado => {
                let w = ancho_svg.clamp(40.0, 600.0);
                let h = (alto_svg * 0.30).clamp(24.0, 220.0);
                self.decorado.push(ObjetoDeDecorado {
                    id_objeto: id,
                    nombre: nombre_bonito,
                    clase: ClaseDeDecorado::Parado,
                    rectangulo: Rectangulo::nuevo(posicion.x - w * 0.5, posicion.y - h * 0.5, w, h),
                    asset: clave.to_string(),
                    id_logico: None,
                    altura_en_pixeles: None,
                    visible_cuando: None,
                });
                Some(ReferenciaDeElemento::Decorado(id))
            }
            ModoDeColocacionDeAsset::DecoradoPlano => {
                let w = ancho_svg.clamp(40.0, 800.0);
                let h = alto_svg.clamp(30.0, 600.0);
                self.decorado.push(ObjetoDeDecorado {
                    id_objeto: id,
                    nombre: nombre_bonito,
                    clase: ClaseDeDecorado::Plano,
                    rectangulo: Rectangulo::nuevo(posicion.x - w * 0.5, posicion.y - h * 0.5, w, h),
                    asset: clave.to_string(),
                    id_logico: None,
                    altura_en_pixeles: None,
                    visible_cuando: None,
                });
                Some(ReferenciaDeElemento::Decorado(id))
            }
            ModoDeColocacionDeAsset::DecoradoColgado => {
                let w = ancho_svg.clamp(60.0, 800.0);
                self.decorado.push(ObjetoDeDecorado {
                    id_objeto: id,
                    nombre: nombre_bonito,
                    clase: ClaseDeDecorado::Colgado,
                    rectangulo: Rectangulo::nuevo(posicion.x - w * 0.5, posicion.y - 10.0, w, 20.0),
                    asset: clave.to_string(),
                    id_logico: None,
                    altura_en_pixeles: Some(220.0),
                    visible_cuando: None,
                });
                Some(ReferenciaDeElemento::Decorado(id))
            }
            ModoDeColocacionDeAsset::Npc => {
                let id_personaje = clave
                    .strip_prefix("spr_")
                    .unwrap_or(clave)
                    .to_string();
                self.npcs.push(NpcEnMapa {
                    id_objeto: id,
                    nombre: nombre_bonito,
                    id_personaje,
                    posicion,
                    mira: DireccionDeMirada::Izquierda,
                    anima: None,
                });
                Some(ReferenciaDeElemento::Npc(id))
            }
            ModoDeColocacionDeAsset::Telon => {
                let largo = ancho_svg.clamp(160.0, 2400.0);
                let alto_px = alto_svg.clamp(120.0, 1000.0);
                self.telones.push(Telon {
                    id_objeto: id,
                    nombre: nombre_bonito,
                    inicio: Punto2D::nuevo(posicion.x - largo * 0.5, posicion.y),
                    fin: Punto2D::nuevo(posicion.x + largo * 0.5, posicion.y),
                    asset: clave.to_string(),
                    alto_en_pixeles: alto_px,
                });
                Some(ReferenciaDeElemento::Telon(id))
            }
            ModoDeColocacionDeAsset::Suelo => {
                self.suelo = Some(CapaDeSuelo {
                    imagen: archivo_relativo.to_string(),
                    asset: clave.to_string(),
                    desplazamiento: Punto2D::nuevo(0.0, 0.0),
                });
                None
            }
        }
    }
}

/// Modo de inserción al arrastrar o colocar un asset visual sobre el mapa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModoDeColocacionDeAsset {
    Automatico,
    DecoradoParado,
    DecoradoPlano,
    DecoradoColgado,
    Npc,
    Telon,
    Suelo,
}

impl ModoDeColocacionDeAsset {
    pub const TODOS: &'static [ModoDeColocacionDeAsset] = &[
        ModoDeColocacionDeAsset::Automatico,
        ModoDeColocacionDeAsset::DecoradoParado,
        ModoDeColocacionDeAsset::DecoradoPlano,
        ModoDeColocacionDeAsset::DecoradoColgado,
        ModoDeColocacionDeAsset::Npc,
        ModoDeColocacionDeAsset::Telon,
        ModoDeColocacionDeAsset::Suelo,
    ];

    pub fn etiqueta(self) -> &'static str {
        match self {
            ModoDeColocacionDeAsset::Automatico => "Auto (según clave)",
            ModoDeColocacionDeAsset::DecoradoParado => "Decorado parado",
            ModoDeColocacionDeAsset::DecoradoPlano => "Decorado plano",
            ModoDeColocacionDeAsset::DecoradoColgado => "Decorado colgado",
            ModoDeColocacionDeAsset::Npc => "NPC",
            ModoDeColocacionDeAsset::Telon => "Telón",
            ModoDeColocacionDeAsset::Suelo => "Suelo del nivel",
        }
    }

    pub fn como_clave(self) -> &'static str {
        match self {
            ModoDeColocacionDeAsset::Automatico => "auto",
            ModoDeColocacionDeAsset::DecoradoParado => "parado",
            ModoDeColocacionDeAsset::DecoradoPlano => "plano",
            ModoDeColocacionDeAsset::DecoradoColgado => "colgado",
            ModoDeColocacionDeAsset::Npc => "npc",
            ModoDeColocacionDeAsset::Telon => "telon",
            ModoDeColocacionDeAsset::Suelo => "suelo",
        }
    }

    pub fn desde_clave(clave: &str) -> Option<Self> {
        match clave {
            "auto" => Some(ModoDeColocacionDeAsset::Automatico),
            "parado" => Some(ModoDeColocacionDeAsset::DecoradoParado),
            "plano" => Some(ModoDeColocacionDeAsset::DecoradoPlano),
            "colgado" => Some(ModoDeColocacionDeAsset::DecoradoColgado),
            "npc" => Some(ModoDeColocacionDeAsset::Npc),
            "telon" => Some(ModoDeColocacionDeAsset::Telon),
            "suelo" => Some(ModoDeColocacionDeAsset::Suelo),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insertar_y_arrastrar_decorado_actualiza_posicion_y_tamano() {
        let mut mapa = MapaDelNivel::nuevo_base();
        let ref_obj = mapa.insertar_pieza(PiezaDePaleta::DecoradoParado, Punto2D::nuevo(400.0, 300.0));

        let encontrado = mapa.buscar_elemento_en(
            Punto2D::nuevo(400.0, 300.0),
            16.0,
            VisibilidadDeCapas::default(),
        );
        assert_eq!(encontrado, Some(ref_obj));

        assert!(mapa.trasladar_elemento(ref_obj, 50.0, -20.0));
        assert!(mapa.redimensionar_elemento(ref_obj, 200.0, 90.0));

        let rect = mapa.rectangulo_redimensionable(ref_obj).unwrap();
        assert_eq!(rect, Rectangulo::nuevo(390.0, 250.0, 200.0, 90.0));
    }

    #[test]
    fn eliminar_elemento_lo_quita_del_mapa() {
        let mut mapa = MapaDelNivel::nuevo_base();
        let ref_npc = mapa.insertar_pieza(PiezaDePaleta::Npc, Punto2D::nuevo(500.0, 350.0));
        assert_eq!(mapa.npcs.len(), 1);
        assert!(mapa.eliminar_elemento(ref_npc));
        assert!(mapa.npcs.is_empty());
    }

    #[test]
    fn colocar_asset_visual_en_modo_automatico_detecta_suelo_npc_y_decorado() {
        let mut mapa = MapaDelNivel::nuevo_base();

        let ref_suelo = mapa.colocar_asset_visual(
            "suelo_plaza",
            "img/suelo_plaza.svg",
            2048.0,
            768.0,
            Punto2D::nuevo(100.0, 100.0),
            ModoDeColocacionDeAsset::Automatico,
        );
        assert_eq!(ref_suelo, None);
        assert_eq!(mapa.suelo.as_ref().unwrap().asset, "suelo_plaza");

        let ref_npc = mapa.colocar_asset_visual(
            "spr_tortu",
            "img/spr_tortu.svg",
            110.0,
            170.0,
            Punto2D::nuevo(500.0, 400.0),
            ModoDeColocacionDeAsset::Automatico,
        );
        assert!(matches!(ref_npc, Some(ReferenciaDeElemento::Npc(_))));
        assert_eq!(mapa.npcs[0].id_personaje, "tortu");

        let ref_dec = mapa.colocar_asset_visual(
            "arbol",
            "img/arbol.svg",
            180.0,
            280.0,
            Punto2D::nuevo(700.0, 400.0),
            ModoDeColocacionDeAsset::Automatico,
        );
        assert!(matches!(ref_dec, Some(ReferenciaDeElemento::Decorado(_))));
        assert_eq!(mapa.decorado[0].asset, "arbol");
    }
}
