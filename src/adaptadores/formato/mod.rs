//! Adaptador de formatos JSON y Tiled que implementa `puertos::FormatoDeArchivos`.
//!
//! Es la única carpeta del proyecto que importa `serde` y `serde_json`.

pub mod contenido_json;
pub mod mapa_tmj;
mod actualizar_mapa;
pub mod valor_json;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::dominio::assets::{ConfiguracionDeAssets, EntradaDeAsset, ManifiestoDeAssets};
use crate::dominio::contenido::ContenidoDelNivel;
use crate::dominio::mapa::MapaDelNivel;
use crate::dominio::proyecto::{ConfiguracionDelProyecto, DescripcionDeNivel};
use crate::dominio::recientes::ProyectoReciente;
use crate::puertos::FormatoDeArchivos;

/// Implementación real del puerto de formatos usando `serde_json`.
#[derive(Debug, Default, Clone, Copy)]
pub struct FormatoJsonDeEscenario;

#[derive(Serialize, Deserialize)]
struct ProyectoDto {
    titulo: String,
    #[serde(rename = "nivelInicial")]
    nivel_inicial: String,
    niveles: BTreeMap<String, String>,
    #[serde(default)]
    minijuegos: BTreeMap<String, String>,
    #[serde(rename = "rutaMotorLocal", skip_serializing_if = "Option::is_none")]
    ruta_motor_local: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct NivelJsonDto {
    mapa: String,
    contenido: String,
    #[serde(default = "assets_por_defecto")]
    assets: Vec<String>,
}

fn assets_por_defecto() -> Vec<String> {
    vec![".".to_string()]
}

#[derive(Serialize, Deserialize, Default)]
struct AssetsConfigDto {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    fps: BTreeMap<String, f64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    secuencia: BTreeMap<String, Vec<usize>>,
}

#[derive(Serialize, Deserialize)]
struct RecienteDto {
    titulo: String,
    ruta: String,
    #[serde(rename = "ultimoNivel", skip_serializing_if = "Option::is_none")]
    ultimo_nivel: Option<String>,
}

impl FormatoDeArchivos for FormatoJsonDeEscenario {
    fn leer_proyecto(&self, texto: &str) -> Result<ConfiguracionDelProyecto, String> {
        let dto: ProyectoDto = serde_json::from_str(texto)
            .map_err(|e| format!("proyecto.escenario.json inválido: {e}"))?;
        Ok(ConfiguracionDelProyecto {
            titulo: dto.titulo,
            nivel_inicial: dto.nivel_inicial,
            niveles: dto.niveles,
            minijuegos: dto.minijuegos,
            ruta_motor_local: dto.ruta_motor_local,
        })
    }

    fn escribir_proyecto(&self, config: &ConfiguracionDelProyecto) -> Result<String, String> {
        let dto = ProyectoDto {
            titulo: config.titulo.clone(),
            nivel_inicial: config.nivel_inicial.clone(),
            niveles: config.niveles.clone(),
            minijuegos: config.minijuegos.clone(),
            ruta_motor_local: config.ruta_motor_local.clone(),
        };
        serde_json::to_string_pretty(&dto)
            .map_err(|e| format!("no se pudo escribir proyecto.escenario.json: {e}"))
    }

    fn leer_descripcion_de_nivel(&self, texto: &str) -> Result<DescripcionDeNivel, String> {
        let dto: NivelJsonDto =
            serde_json::from_str(texto).map_err(|e| format!("nivel.json inválido: {e}"))?;
        Ok(DescripcionDeNivel {
            mapa: dto.mapa,
            contenido: dto.contenido,
            assets: if dto.assets.is_empty() {
                vec![".".to_string()]
            } else {
                dto.assets
            },
        })
    }

    fn escribir_descripcion_de_nivel(
        &self,
        descripcion: &DescripcionDeNivel,
    ) -> Result<String, String> {
        let dto = NivelJsonDto {
            mapa: descripcion.mapa.clone(),
            contenido: descripcion.contenido.clone(),
            assets: descripcion.assets.clone(),
        };
        serde_json::to_string_pretty(&dto)
            .map_err(|e| format!("no se pudo escribir nivel.json: {e}"))
    }

    fn leer_mapa(&self, texto: &str) -> Result<MapaDelNivel, String> {
        mapa_tmj::leer_mapa_tmj(texto)
    }

    fn escribir_mapa(&self, mapa: &MapaDelNivel) -> Result<String, String> {
        mapa_tmj::escribir_mapa_tmj(mapa)
    }

    fn actualizar_mapa(&self, texto: &str, mapa: &MapaDelNivel) -> Result<Option<String>, String> {
        actualizar_mapa::actualizar(texto, mapa)
    }

    fn leer_contenido(&self, texto: &str) -> Result<ContenidoDelNivel, String> {
        contenido_json::leer_contenido_json(texto)
    }

    fn escribir_contenido(&self, contenido: &ContenidoDelNivel) -> Result<String, String> {
        contenido_json::escribir_contenido_json(contenido)
    }

    fn leer_manifiesto(&self, texto: &str) -> Result<ManifiestoDeAssets, String> {
        let raiz: Value =
            serde_json::from_str(texto).map_err(|e| format!("assets.json inválido: {e}"))?;
        let objeto = raiz
            .as_object()
            .ok_or_else(|| "assets.json debe ser un objeto JSON".to_string())?;
        let mut entradas = BTreeMap::new();
        for (clave, val) in objeto {
            let tipo = val.get("tipo").and_then(Value::as_str).unwrap_or("");
            match tipo {
                "imagen" => {
                    entradas.insert(
                        clave.clone(),
                        EntradaDeAsset::Imagen {
                            archivo: val
                                .get("archivo")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                            ancho: val.get("ancho").and_then(Value::as_f64).unwrap_or(0.0),
                            alto: val.get("alto").and_then(Value::as_f64).unwrap_or(0.0),
                        },
                    );
                }
                "animacion" => {
                    let cuadros = val
                        .get("cuadros")
                        .and_then(Value::as_array)
                        .map(|lista| {
                            lista
                                .iter()
                                .filter_map(Value::as_str)
                                .map(ToString::to_string)
                                .collect()
                        })
                        .unwrap_or_default();
                    entradas.insert(
                        clave.clone(),
                        EntradaDeAsset::Animacion {
                            cuadros,
                            fps: val.get("fps").and_then(Value::as_f64).unwrap_or(8.0),
                            ancho: val.get("ancho").and_then(Value::as_f64).unwrap_or(0.0),
                            alto: val.get("alto").and_then(Value::as_f64).unwrap_or(0.0),
                        },
                    );
                }
                "audio" => {
                    entradas.insert(
                        clave.clone(),
                        EntradaDeAsset::Audio {
                            archivo: val
                                .get("archivo")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                        },
                    );
                }
                "video" => {
                    entradas.insert(
                        clave.clone(),
                        EntradaDeAsset::Video {
                            archivo: val
                                .get("archivo")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                        },
                    );
                }
                _ => {}
            }
        }
        Ok(ManifiestoDeAssets { entradas })
    }

    fn escribir_manifiesto(&self, manifiesto: &ManifiestoDeAssets) -> Result<String, String> {
        let mut raiz = Map::new();
        for (clave, entrada) in &manifiesto.entradas {
            let valor = match entrada {
                EntradaDeAsset::Imagen {
                    archivo,
                    ancho,
                    alto,
                } => json!({
                    "tipo": "imagen",
                    "archivo": archivo,
                    "ancho": ancho,
                    "alto": alto
                }),
                EntradaDeAsset::Animacion {
                    cuadros,
                    fps,
                    ancho,
                    alto,
                } => json!({
                    "tipo": "animacion",
                    "cuadros": cuadros,
                    "fps": fps,
                    "ancho": ancho,
                    "alto": alto
                }),
                EntradaDeAsset::Audio { archivo } => json!({
                    "tipo": "audio",
                    "archivo": archivo
                }),
                EntradaDeAsset::Video { archivo } => json!({
                    "tipo": "video",
                    "archivo": archivo
                }),
            };
            raiz.insert(clave.clone(), valor);
        }
        serde_json::to_string_pretty(&Value::Object(raiz))
            .map_err(|e| format!("no se pudo escribir assets.json: {e}"))
    }

    fn leer_configuracion_de_assets(&self, texto: &str) -> Result<ConfiguracionDeAssets, String> {
        let dto: AssetsConfigDto = serde_json::from_str(texto)
            .map_err(|e| format!("assets.config.json inválido: {e}"))?;
        Ok(ConfiguracionDeAssets {
            fps: dto.fps,
            secuencia: dto.secuencia,
        })
    }

    fn escribir_configuracion_de_assets(
        &self,
        config: &ConfiguracionDeAssets,
    ) -> Result<String, String> {
        let dto = AssetsConfigDto {
            fps: config.fps.clone(),
            secuencia: config.secuencia.clone(),
        };
        serde_json::to_string_pretty(&dto)
            .map_err(|e| format!("no se pudo escribir assets.config.json: {e}"))
    }

    fn leer_recientes(&self, texto: &str) -> Result<Vec<ProyectoReciente>, String> {
        let lista: Vec<RecienteDto> =
            serde_json::from_str(texto).map_err(|e| format!("recientes.json inválido: {e}"))?;
        Ok(lista
            .into_iter()
            .map(|item| ProyectoReciente {
                titulo: item.titulo,
                ruta: item.ruta,
                ultimo_nivel: item.ultimo_nivel,
            })
            .collect())
    }

    fn escribir_recientes(&self, recientes: &[ProyectoReciente]) -> Result<String, String> {
        let lista: Vec<RecienteDto> = recientes
            .iter()
            .map(|item| RecienteDto {
                titulo: item.titulo.clone(),
                ruta: item.ruta.clone(),
                ultimo_nivel: item.ultimo_nivel.clone(),
            })
            .collect();
        serde_json::to_string_pretty(&lista)
            .map_err(|e| format!("no se pudo escribir recientes.json: {e}"))
    }
}
