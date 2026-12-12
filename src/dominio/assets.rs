//! Modelo y reglas puras de assets y manifiestos (`assets.json` y `assets.config.json`).
//!
//! Implementa en Rust puro:
//! - Lectura de medidas de archivos SVG (`viewBox` o `width`/`height`) y detección de enlaces externos.
//! - Agrupación de cuadros numerados (`clave_1.svg`, `clave_2.svg`...) en animaciones.
//! - Rechazo de imágenes raster (`.png`, `.jpg`, `.jpeg`, `.webp`), siguiendo las reglas de escenario-engine.

use std::collections::BTreeMap;

pub const FPS_POR_DEFECTO: f64 = 8.0;

/// Entrada individual del manifiesto `assets.json`.
#[derive(Debug, Clone, PartialEq)]
pub enum EntradaDeAsset {
    Imagen {
        archivo: String,
        ancho: f64,
        alto: f64,
    },
    Animacion {
        cuadros: Vec<String>,
        fps: f64,
        ancho: f64,
        alto: f64,
    },
    Audio {
        archivo: String,
    },
    Video {
        archivo: String,
    },
}

impl EntradaDeAsset {
    pub fn es_visual(&self) -> bool {
        matches!(
            self,
            EntradaDeAsset::Imagen { .. } | EntradaDeAsset::Animacion { .. }
        )
    }

    pub fn es_audio(&self) -> bool {
        matches!(self, EntradaDeAsset::Audio { .. })
    }

    pub fn es_video(&self) -> bool {
        matches!(self, EntradaDeAsset::Video { .. })
    }
}

/// Manifiesto completo de una carpeta de assets (`clave -> EntradaDeAsset`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ManifiestoDeAssets {
    pub entradas: BTreeMap<String, EntradaDeAsset>,
}

/// Configuración opcional `assets.config.json`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ConfiguracionDeAssets {
    pub fps: BTreeMap<String, f64>,
    pub secuencia: BTreeMap<String, Vec<usize>>,
}

/// Archivo encontrado al recorrer una carpeta de assets.
#[derive(Debug, Clone, PartialEq)]
pub struct ArchivoDeAsset {
    /// Ruta relativa con separador `/` respecto a la carpeta del manifiesto (ej. `img/arbol.svg`).
    pub ruta_relativa: String,
    /// Contenido textual si es `.svg`.
    pub contenido_svg: Option<String>,
}

/// Resultado de generar un manifiesto de assets.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ResultadoDeManifiesto {
    pub manifiesto: ManifiestoDeAssets,
    pub errores: Vec<String>,
    pub advertencias: Vec<String>,
    pub resumen_animaciones: Vec<String>,
}

/// Medidas extraídas de un SVG.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DimensionesSvg {
    pub ancho: f64,
    pub alto: f64,
}

/// Genera un `ManifiestoDeAssets` a partir de la lista de archivos de una carpeta.
pub fn construir_manifiesto(
    archivos: &[ArchivoDeAsset],
    configuracion: &ConfiguracionDeAssets,
) -> ResultadoDeManifiesto {
    let mut resultado = ResultadoDeManifiesto::default();
    let mut claves_usadas: BTreeMap<String, String> = BTreeMap::new();
    let mut svgs_simples: Vec<(String, String, DimensionesSvg)> = Vec::new();
    let mut grupos_numerados: BTreeMap<String, Vec<(usize, String, DimensionesSvg)>> =
        BTreeMap::new();

    for archivo in archivos {
        if ruta_es_oculta_o_excluida(&archivo.ruta_relativa) {
            continue;
        }
        let Some((nombre_base, extension)) = dividir_nombre_y_extension(&archivo.ruta_relativa)
        else {
            continue;
        };

        let ext = extension.to_ascii_lowercase();
        match ext.as_str() {
            "png" | "jpg" | "jpeg" | "webp" => {
                resultado.errores.push(format!(
                    "archivo \"{}\": solo se permiten imágenes .svg (mueve los bocetos a una carpeta que empiece con punto, como .bocetos/)",
                    archivo.ruta_relativa
                ));
            }
            "svg" => {
                let texto = archivo.contenido_svg.as_deref().unwrap_or("");
                let Some(dimensiones) = leer_dimensiones_svg(texto) else {
                    resultado.errores.push(format!(
                        "archivo \"{}\": el SVG no tiene viewBox ni width/height válidos",
                        archivo.ruta_relativa
                    ));
                    continue;
                };
                if svg_tiene_enlaces_externos(texto) {
                    resultado.advertencias.push(format!(
                        "archivo \"{}\": el SVG enlaza recursos externos que no se cargarán en el juego",
                        archivo.ruta_relativa
                    ));
                }
                if let Some((base, numero)) = separar_sufijo_numerico(&nombre_base) {
                    grupos_numerados.entry(base).or_default().push((
                        numero,
                        archivo.ruta_relativa.clone(),
                        dimensiones,
                    ));
                } else {
                    svgs_simples.push((nombre_base, archivo.ruta_relativa.clone(), dimensiones));
                }
            }
            "mp3" | "ogg" | "wav" | "m4a" => {
                if let Some(previo) = claves_usadas.insert(nombre_base.clone(), archivo.ruta_relativa.clone()) {
                    resultado.errores.push(format!(
                        "clave duplicada \"{}\": aparece en \"{}\" y \"{}\"",
                        nombre_base, previo, archivo.ruta_relativa
                    ));
                } else {
                    resultado.manifiesto.entradas.insert(
                        nombre_base,
                        EntradaDeAsset::Audio {
                            archivo: archivo.ruta_relativa.clone(),
                        },
                    );
                }
            }
            "mp4" => {
                if let Some(previo) = claves_usadas.insert(nombre_base.clone(), archivo.ruta_relativa.clone()) {
                    resultado.errores.push(format!(
                        "clave duplicada \"{}\": aparece en \"{}\" y \"{}\"",
                        nombre_base, previo, archivo.ruta_relativa
                    ));
                } else {
                    resultado.manifiesto.entradas.insert(
                        nombre_base,
                        EntradaDeAsset::Video {
                            archivo: archivo.ruta_relativa.clone(),
                        },
                    );
                }
            }
            _ => {}
        }
    }

    for (clave, ruta, dims) in svgs_simples {
        if let Some(previo) = claves_usadas.insert(clave.clone(), ruta.clone()) {
            resultado.errores.push(format!(
                "clave duplicada \"{}\": aparece en \"{}\" y \"{}\"",
                clave, previo, ruta
            ));
        } else {
            resultado.manifiesto.entradas.insert(
                clave,
                EntradaDeAsset::Imagen {
                    archivo: ruta,
                    ancho: dims.ancho,
                    alto: dims.alto,
                },
            );
        }
    }

    for (base, mut cuadros) in grupos_numerados {
        cuadros.sort_by_key(|(numero, _, _)| *numero);

        // Un solo archivo terminado en `_numero` sigue siendo una imagen normal.
        if cuadros.len() == 1 {
            let (numero, ruta, dims) = cuadros.remove(0);
            let clave_completa = format!("{base}_{numero}");
            if let Some(previo) = claves_usadas.insert(clave_completa.clone(), ruta.clone()) {
                resultado.errores.push(format!(
                    "clave duplicada \"{}\": aparece en \"{}\" y \"{}\"",
                    clave_completa, previo, ruta
                ));
            } else {
                resultado.manifiesto.entradas.insert(
                    clave_completa,
                    EntradaDeAsset::Imagen {
                        archivo: ruta,
                        ancho: dims.ancho,
                        alto: dims.alto,
                    },
                );
            }
            continue;
        }

        if let Some(previo) = claves_usadas.insert(base.clone(), cuadros[0].1.clone()) {
            resultado.errores.push(format!(
                "clave duplicada \"{}\": aparece en \"{}\" y \"{}\"",
                base, previo, cuadros[0].1
            ));
            continue;
        }

        // Comprobar que los números vayan seguidos desde 1.
        let son_seguidos = cuadros
            .iter()
            .enumerate()
            .all(|(indice, (numero, _, _))| *numero == indice + 1);
        if !son_seguidos {
            let nombres: Vec<String> = cuadros
                .iter()
                .map(|(n, _, _)| format!("\"{base}_{n}\""))
                .collect();
            resultado.advertencias.push(format!(
                "{} se agruparon en la animación \"{}\", pero sus números no van seguidos desde 1",
                nombres.join(", "),
                base
            ));
        }

        // Todos los cuadros deben medir lo mismo.
        let primera_dim = cuadros[0].2;
        let mut medidas_iguales = true;
        for (_, ruta, dims) in &cuadros[1..] {
            if (dims.ancho - primera_dim.ancho).abs() > 0.01
                || (dims.alto - primera_dim.alto).abs() > 0.01
            {
                medidas_iguales = false;
                resultado.errores.push(format!(
                    "animación \"{}\": el cuadro \"{}\" mide {}x{} pero el primero mide {}x{}",
                    base, ruta, dims.ancho, dims.alto, primera_dim.ancho, primera_dim.alto
                ));
            }
        }
        if !medidas_iguales {
            continue;
        }

        let mapa_por_numero: BTreeMap<usize, String> = cuadros
            .iter()
            .map(|(numero, ruta, _)| (*numero, ruta.clone()))
            .collect();

        let rutas_ordenadas = if let Some(secuencia) = configuracion.secuencia.get(&base) {
            let mut rutas = Vec::with_capacity(secuencia.len());
            let mut fallo = false;
            for numero in secuencia {
                if let Some(ruta) = mapa_por_numero.get(numero) {
                    rutas.push(ruta.clone());
                } else {
                    resultado.errores.push(format!(
                        "assets.config.json: secuencia de \"{}\" nombra el cuadro {} que no existe",
                        base, numero
                    ));
                    fallo = true;
                }
            }
            if fallo {
                continue;
            }
            rutas
        } else {
            cuadros.into_iter().map(|(_, ruta, _)| ruta).collect()
        };

        let fps = configuracion
            .fps
            .get(&base)
            .copied()
            .unwrap_or(FPS_POR_DEFECTO);
        resultado.resumen_animaciones.push(format!(
            "animación \"{}\": {} cuadros a {} por segundo",
            base,
            rutas_ordenadas.len(),
            fps
        ));
        resultado.manifiesto.entradas.insert(
            base,
            EntradaDeAsset::Animacion {
                cuadros: rutas_ordenadas,
                fps,
                ancho: primera_dim.ancho,
                alto: primera_dim.alto,
            },
        );
    }

    resultado
}

/// Extrae el ancho y alto de la etiqueta `<svg ...>` a partir de `viewBox` o `width`/`height`.
pub fn leer_dimensiones_svg(contenido_svg: &str) -> Option<DimensionesSvg> {
    let inicio_svg = contenido_svg.find("<svg")?;
    let resto = &contenido_svg[inicio_svg..];
    let fin_etiqueta = resto.find('>')?;
    let cabecera = &resto[..fin_etiqueta];

    if let Some(view_box) = extraer_atributo_xml(cabecera, "viewBox") {
        let partes: Vec<f64> = view_box
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse::<f64>().ok())
            .collect();
        if partes.len() == 4 && partes[2] > 0.0 && partes[3] > 0.0 {
            return Some(DimensionesSvg {
                ancho: partes[2],
                alto: partes[3],
            });
        }
    }

    let ancho = extraer_atributo_xml(cabecera, "width").and_then(|v| leer_medida_svg(&v))?;
    let alto = extraer_atributo_xml(cabecera, "height").and_then(|v| leer_medida_svg(&v))?;
    if ancho > 0.0 && alto > 0.0 {
        Some(DimensionesSvg { ancho, alto })
    } else {
        None
    }
}

/// Detecta si un SVG contiene enlaces externos (`http://`, `https://`, `<image`).
pub fn svg_tiene_enlaces_externos(contenido_svg: &str) -> bool {
    let minusculas = contenido_svg.to_ascii_lowercase();
    minusculas.contains("<image")
        || minusculas.contains("href=\"http://")
        || minusculas.contains("href=\"https://")
        || minusculas.contains("href='http://")
        || minusculas.contains("href='https://")
}

fn ruta_es_oculta_o_excluida(ruta_relativa: &str) -> bool {
    for segmento in ruta_relativa.split('/') {
        if segmento.starts_with('.') {
            return true;
        }
    }
    matches!(
        ruta_relativa,
        "nivel.json" | "contenido.json" | "mapa.tmj" | "assets.json" | "assets.config.json"
    )
}

fn dividir_nombre_y_extension(ruta_relativa: &str) -> Option<(String, String)> {
    let nombre_archivo = ruta_relativa.rsplit('/').next()?;
    let punto = nombre_archivo.rfind('.')?;
    if punto == 0 {
        return None;
    }
    let base = &nombre_archivo[..punto];
    let extension = &nombre_archivo[punto + 1..];
    Some((base.to_string(), extension.to_string()))
}

fn separar_sufijo_numerico(nombre_base: &str) -> Option<(String, usize)> {
    let guion = nombre_base.rfind('_')?;
    let prefijo = &nombre_base[..guion];
    let sufijo = &nombre_base[guion + 1..];
    if prefijo.is_empty() || sufijo.is_empty() || !sufijo.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let numero = sufijo.parse::<usize>().ok()?;
    if numero == 0 {
        return None;
    }
    Some((prefijo.to_string(), numero))
}

fn extraer_atributo_xml(cabecera: &str, nombre: &str) -> Option<String> {
    let patron_doble = format!("{nombre}=\"");
    if let Some(pos) = cabecera.find(&patron_doble) {
        let inicio = pos + patron_doble.len();
        let fin = cabecera[inicio..].find('"')?;
        return Some(cabecera[inicio..inicio + fin].to_string());
    }
    let patron_simple = format!("{nombre}='");
    if let Some(pos) = cabecera.find(&patron_simple) {
        let inicio = pos + patron_simple.len();
        let fin = cabecera[inicio..].find('\'')?;
        return Some(cabecera[inicio..inicio + fin].to_string());
    }
    None
}

fn leer_medida_svg(texto: &str) -> Option<f64> {
    let limpio = texto.trim().trim_end_matches("px").trim();
    limpio.parse::<f64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agrupa_cuadros_numerados_en_animacion_y_respeta_secuencia() {
        let svg = r#"<svg viewBox="0 0 110 170"></svg>"#.to_string();
        let archivos = vec![
            ArchivoDeAsset {
                ruta_relativa: "img/tortu_quieta_1.svg".to_string(),
                contenido_svg: Some(svg.clone()),
            },
            ArchivoDeAsset {
                ruta_relativa: "img/tortu_quieta_2.svg".to_string(),
                contenido_svg: Some(svg),
            },
        ];

        let mut config = ConfiguracionDeAssets::default();
        config.fps.insert("tortu_quieta".to_string(), 4.0);
        config
            .secuencia
            .insert("tortu_quieta".to_string(), vec![1, 1, 2]);

        let resultado = construir_manifiesto(&archivos, &config);
        assert!(resultado.errores.is_empty());
        assert_eq!(
            resultado.manifiesto.entradas.get("tortu_quieta"),
            Some(&EntradaDeAsset::Animacion {
                cuadros: vec![
                    "img/tortu_quieta_1.svg".to_string(),
                    "img/tortu_quieta_1.svg".to_string(),
                    "img/tortu_quieta_2.svg".to_string(),
                ],
                fps: 4.0,
                ancho: 110.0,
                alto: 170.0,
            })
        );
    }

    #[test]
    fn rechaza_imagenes_png_y_ignora_carpeta_oculta() {
        let archivos = vec![
            ArchivoDeAsset {
                ruta_relativa: ".bocetos/referencia.png".to_string(),
                contenido_svg: None,
            },
            ArchivoDeAsset {
                ruta_relativa: "img/fondo.png".to_string(),
                contenido_svg: None,
            },
        ];
        let resultado = construir_manifiesto(&archivos, &ConfiguracionDeAssets::default());
        assert_eq!(resultado.errores.len(), 1);
        assert!(resultado.errores[0].contains("img/fondo.png"));
    }
}
