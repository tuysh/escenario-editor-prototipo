//! Modelo de dominio del contenido narrativo (`contenido.json`) de escenario-engine 3.0.
//!
//! Modela personajes, jugador, mundo, planos de cámara, estado, secuencias, NPCs,
//! interactivos, cinemáticas, comentarios y salida. Los pasos y condiciones usan
//! `Valor` estructurado para preservar cualquier campo avanzado al guardar.

use std::collections::BTreeMap;

use crate::dominio::valor::Valor;

/// Idioma de un personaje en Pardalis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Idioma {
    Es,
    En,
}

impl Idioma {
    pub fn como_texto(self) -> &'static str {
        match self {
            Idioma::Es => "es",
            Idioma::En => "en",
        }
    }

    pub fn desde_texto(texto: &str) -> Option<Self> {
        match texto {
            "es" => Some(Idioma::Es),
            "en" => Some(Idioma::En),
            _ => None,
        }
    }
}

/// Ajustes opcionales de voz sintetizada para un personaje.
#[derive(Debug, Clone, PartialEq)]
pub struct AjusteDeVoz {
    pub tono: Option<f64>,
    pub velocidad: Option<f64>,
}

/// Definición de un personaje dentro de `meta.personajes`.
#[derive(Debug, Clone, PartialEq)]
pub struct Personaje {
    pub idioma: Idioma,
    pub sprite: String,
    pub voz: Option<AjusteDeVoz>,
}

/// Metadatos obligatorios del nivel (`meta`).
#[derive(Debug, Clone, PartialEq)]
pub struct MetaDelNivel {
    pub id: String,
    pub titulo: String,
    pub personajes: BTreeMap<String, Personaje>,
}

/// Configuración del jugador (`jugador`).
#[derive(Debug, Clone, PartialEq)]
pub struct ConfiguracionDeJugador {
    pub personaje: String,
    pub velocidad_en_metros_por_segundo: Option<f64>,
    pub acompanante: Option<String>,
    pub distancia_del_acompanante_en_metros: Option<f64>,
}

/// Estilo de franjas de cine durante cinemáticas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstiloDeFranjas {
    Normales,
    Delgadas,
    Ninguna,
}

impl EstiloDeFranjas {
    pub fn como_texto(self) -> &'static str {
        match self {
            EstiloDeFranjas::Normales => "normales",
            EstiloDeFranjas::Delgadas => "delgadas",
            EstiloDeFranjas::Ninguna => "ninguna",
        }
    }

    pub fn desde_texto(texto: &str) -> Option<Self> {
        match texto {
            "normales" => Some(EstiloDeFranjas::Normales),
            "delgadas" => Some(EstiloDeFranjas::Delgadas),
            "ninguna" => Some(EstiloDeFranjas::Ninguna),
            _ => None,
        }
    }
}

/// Encuadre de cámara base del mundo (`mundo.camara`).
#[derive(Debug, Clone, PartialEq)]
pub struct CamaraDeMundo {
    pub distancia_en_metros: Option<f64>,
    pub altura_en_metros: Option<f64>,
    pub giro_en_grados: Option<f64>,
}

/// Plano de cámara con nombre (`mundo.planos.<nombre>`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlanoDeCamara {
    pub mira: String,
    pub distancia_en_metros: Option<f64>,
    pub altura_en_metros: Option<f64>,
    pub giro_en_grados: Option<f64>,
}

/// Sonidos globales del nivel (`mundo.sonidos`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SonidosDeMundo {
    pub musica: Option<String>,
}

/// Configuración del mundo 3D (`mundo`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ConfiguracionDeMundo {
    pub pixeles_por_metro: Option<f64>,
    pub camara: Option<CamaraDeMundo>,
    pub fondo: Option<String>,
    pub sonidos: Option<SonidosDeMundo>,
    pub planos: BTreeMap<String, PlanoDeCamara>,
    pub franjas: Option<EstiloDeFranjas>,
}

/// Variables y objetivos declarados en el nivel (`estado`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EstadoDelNivel {
    pub objetivos: Vec<String>,
    pub variables: Vec<String>,
    pub compartidas: Vec<String>,
    pub lista: BTreeMap<String, String>,
    pub dinero: Option<f64>,
}

/// Señal visual de objetivo pendiente sobre un NPC o interactivo.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SenalDePendiente {
    pub visible_cuando: Option<Valor>,
}

/// Rama de diálogo con condición opcional y lista de pasos.
#[derive(Debug, Clone, PartialEq)]
pub struct RamaDeDialogo {
    pub cuando: Option<Valor>,
    pub dice: Vec<Valor>,
}

/// Qué pasa al terminar un minijuego (`alVolver`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AlVolverDeMinijuego {
    pub si_logrado: Option<Valor>,
    pub si_no: Option<Valor>,
}

/// Definición de diálogo y regreso de minijuego de un NPC (`npcs.<id>`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NpcDeContenido {
    pub senal: Option<SenalDePendiente>,
    pub dialogo: Vec<RamaDeDialogo>,
    pub al_volver: Option<AlVolverDeMinijuego>,
}

/// Definición de un objeto interactivo del decorado (`interactivos.<id>`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InteractivoDeContenido {
    pub senal: Option<SenalDePendiente>,
    pub dialogo: Vec<RamaDeDialogo>,
    pub al_volver: Option<AlVolverDeMinijuego>,
}

/// Cinemática declarada en `cinematicas.<id>`.
#[derive(Debug, Clone, PartialEq)]
pub struct Cinematica {
    pub inicia: Valor,
    pub cuando: Option<Valor>,
    pub saltable: Option<bool>,
    pub pasos: Option<Vec<Valor>>,
    pub codigo: Option<String>,
}

/// Flecha visual opcional sobre la salida.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FlechaDeSalida {
    pub visible_cuando: Option<Valor>,
    pub texto: Option<String>,
}

/// Regla de salida del nivel (`salida`).
#[derive(Debug, Clone, PartialEq)]
pub struct SalidaDelNivel {
    pub destino: String,
    pub requiere: Option<Valor>,
    pub si_bloqueada: Option<Valor>,
    pub flecha: Option<FlechaDeSalida>,
}

/// Documento completo `contenido.json`.
#[derive(Debug, Clone, PartialEq)]
pub struct ContenidoDelNivel {
    pub meta: MetaDelNivel,
    pub jugador: Option<ConfiguracionDeJugador>,
    pub mundo: Option<ConfiguracionDeMundo>,
    pub estado: Option<EstadoDelNivel>,
    pub secuencias: BTreeMap<String, Vec<Valor>>,
    pub npcs: BTreeMap<String, NpcDeContenido>,
    pub interactivos: BTreeMap<String, InteractivoDeContenido>,
    pub comentarios: BTreeMap<String, Vec<Valor>>,
    pub cinematicas: BTreeMap<String, Cinematica>,
    pub salida: Option<SalidaDelNivel>,
}

impl ContenidoDelNivel {
    /// Crea un contenido inicial válido para un nivel nuevo.
    pub fn nuevo_base(id: &str, titulo: &str) -> Self {
        let mut personajes = BTreeMap::new();
        personajes.insert(
            "jugador".to_string(),
            Personaje {
                idioma: Idioma::Es,
                sprite: "spr_jugador".to_string(),
                voz: Some(AjusteDeVoz {
                    tono: Some(1.1),
                    velocidad: Some(1.0),
                }),
            },
        );

        Self {
            meta: MetaDelNivel {
                id: id.to_string(),
                titulo: titulo.to_string(),
                personajes,
            },
            jugador: Some(ConfiguracionDeJugador {
                personaje: "jugador".to_string(),
                velocidad_en_metros_por_segundo: Some(2.4),
                acompanante: None,
                distancia_del_acompanante_en_metros: None,
            }),
            mundo: Some(ConfiguracionDeMundo {
                pixeles_por_metro: Some(100.0),
                camara: Some(CamaraDeMundo {
                    distancia_en_metros: Some(8.0),
                    altura_en_metros: Some(4.0),
                    giro_en_grados: Some(0.0),
                }),
                fondo: Some("#bfe6f5".to_string()),
                sonidos: None,
                planos: BTreeMap::new(),
                franjas: Some(EstiloDeFranjas::Normales),
            }),
            estado: Some(EstadoDelNivel::default()),
            secuencias: BTreeMap::new(),
            npcs: BTreeMap::new(),
            interactivos: BTreeMap::new(),
            comentarios: BTreeMap::new(),
            cinematicas: BTreeMap::new(),
            salida: None,
        }
    }

    /// Extrae todos los nombres de minijuegos referenciados en pasos `{ "juego": "..." }`.
    pub fn minijuegos_referenciados(&self) -> Vec<String> {
        let mut nombres = Vec::new();
        for pasos in self.secuencias.values() {
            recolectar_minijuegos_en_pasos(pasos, &mut nombres);
        }
        for npc in self.npcs.values() {
            for rama in &npc.dialogo {
                recolectar_minijuegos_en_pasos(&rama.dice, &mut nombres);
            }
            if let Some(al_volver) = &npc.al_volver {
                if let Some(Valor::Lista(pasos)) = &al_volver.si_logrado {
                    recolectar_minijuegos_en_pasos(pasos, &mut nombres);
                }
                if let Some(Valor::Lista(pasos)) = &al_volver.si_no {
                    recolectar_minijuegos_en_pasos(pasos, &mut nombres);
                }
            }
        }
        for interactivo in self.interactivos.values() {
            for rama in &interactivo.dialogo {
                recolectar_minijuegos_en_pasos(&rama.dice, &mut nombres);
            }
        }
        nombres.sort();
        nombres.dedup();
        nombres
    }
}

fn recolectar_minijuegos_en_pasos(pasos: &[Valor], salida: &mut Vec<String>) {
    for paso in pasos {
        let Some(objeto) = paso.como_objeto() else {
            continue;
        };
        if let Some(nombre) = objeto.get("juego").and_then(Valor::como_texto) {
            salida.push(nombre.to_string());
        }
        if let Some(Valor::Lista(subpasos)) = objeto.get("dice") {
            recolectar_minijuegos_en_pasos(subpasos, salida);
        }
        if let Some(Valor::Lista(subpasos)) = objeto.get("juntos") {
            recolectar_minijuegos_en_pasos(subpasos, salida);
        }
        if let Some(Valor::Lista(opciones)) = objeto.get("opciones") {
            for opcion in opciones {
                if let Some(Valor::Lista(secuencia)) =
                    opcion.como_objeto().and_then(|o| o.get("secuencia"))
                {
                    recolectar_minijuegos_en_pasos(secuencia, salida);
                }
            }
        }
    }
}
