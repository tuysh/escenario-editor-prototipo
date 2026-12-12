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

/// Categoría visual para filtrar el explorador de assets estilo Godot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CategoriaDeAsset {
    Todos,
    Imagenes,
    Animaciones,
    Audio,
    Video,
}

impl CategoriaDeAsset {
    pub const TODAS: &'static [CategoriaDeAsset] = &[
        CategoriaDeAsset::Todos,
        CategoriaDeAsset::Imagenes,
        CategoriaDeAsset::Animaciones,
        CategoriaDeAsset::Audio,
        CategoriaDeAsset::Video,
    ];

    pub fn etiqueta(self) -> &'static str {
        match self {
            CategoriaDeAsset::Todos => "Todos",
            CategoriaDeAsset::Imagenes => "Imágenes",
            CategoriaDeAsset::Animaciones => "Animaciones",
            CategoriaDeAsset::Audio => "Audio",
            CategoriaDeAsset::Video => "Video",
        }
    }

    pub fn incluye(self, entrada: &EntradaDeAsset) -> bool {
        match self {
            CategoriaDeAsset::Todos => true,
            CategoriaDeAsset::Imagenes => matches!(entrada, EntradaDeAsset::Imagen { .. }),
            CategoriaDeAsset::Animaciones => matches!(entrada, EntradaDeAsset::Animacion { .. }),
            CategoriaDeAsset::Audio => matches!(entrada, EntradaDeAsset::Audio { .. }),
            CategoriaDeAsset::Video => matches!(entrada, EntradaDeAsset::Video { .. }),
        }
    }
}

/// Plantillas rápidas de dibujo SVG estilo papel recortado para crear assets sin salir del IDE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlantillaSvgVisual {
    Personaje,
    ObjetoParado,
    TapetePlano,
    LetreroColgado,
    TelonDeFondo,
    Suelo,
}

impl PlantillaSvgVisual {
    pub const TODAS: &'static [PlantillaSvgVisual] = &[
        PlantillaSvgVisual::Personaje,
        PlantillaSvgVisual::ObjetoParado,
        PlantillaSvgVisual::TapetePlano,
        PlantillaSvgVisual::LetreroColgado,
        PlantillaSvgVisual::TelonDeFondo,
        PlantillaSvgVisual::Suelo,
    ];

    pub fn etiqueta(self) -> &'static str {
        match self {
            PlantillaSvgVisual::Personaje => "Personaje (110×170)",
            PlantillaSvgVisual::ObjetoParado => "Decorado parado (140×180)",
            PlantillaSvgVisual::TapetePlano => "Tapete / plano (240×140)",
            PlantillaSvgVisual::LetreroColgado => "Letrero colgado (260×90)",
            PlantillaSvgVisual::TelonDeFondo => "Telón de fondo (1024×420)",
            PlantillaSvgVisual::Suelo => "Suelo base (2048×768)",
        }
    }

    pub fn prefijo_sugerido(self) -> &'static str {
        match self {
            PlantillaSvgVisual::Personaje => "spr_personaje",
            PlantillaSvgVisual::ObjetoParado => "obj_decorado",
            PlantillaSvgVisual::TapetePlano => "tapete",
            PlantillaSvgVisual::LetreroColgado => "letrero",
            PlantillaSvgVisual::TelonDeFondo => "telon_fondo",
            PlantillaSvgVisual::Suelo => "suelo_nivel",
        }
    }
}

/// Genera un SVG válido con `viewBox` listo para usarse en `escenario-engine`.
pub fn generar_svg_desde_plantilla(plantilla: PlantillaSvgVisual, color_hex: &str) -> String {
    let color = if color_hex.starts_with('#')
        && (color_hex.len() == 4 || color_hex.len() == 7)
        && color_hex[1..].chars().all(|c| c.is_ascii_hexdigit())
    {
        color_hex
    } else {
        "#458588"
    };

    match plantilla {
        PlantillaSvgVisual::Personaje => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 110 170">
  <ellipse cx="55" cy="158" rx="34" ry="8" fill="#00000033"/>
  <rect x="30" y="74" width="50" height="74" rx="18" fill="{color}"/>
  <circle cx="55" cy="44" r="28" fill="#fde68a" stroke="#2b2b2b" stroke-width="3"/>
  <circle cx="64" cy="40" r="4" fill="#2b2b2b"/>
  <path d="M50 54 Q60 62 68 54" stroke="#2b2b2b" stroke-width="3" fill="none" stroke-linecap="round"/>
</svg>
"##
        ),
        PlantillaSvgVisual::ObjetoParado => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 140 180">
  <ellipse cx="70" cy="168" rx="46" ry="8" fill="#00000028"/>
  <rect x="20" y="34" width="100" height="128" rx="14" fill="{color}" stroke="#2b2b2b" stroke-width="4"/>
  <rect x="32" y="48" width="76" height="44" rx="8" fill="#fffdf5" opacity="0.75"/>
</svg>
"##
        ),
        PlantillaSvgVisual::TapetePlano => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 140">
  <rect x="8" y="8" width="224" height="124" rx="16" fill="{color}" stroke="#fffdf5" stroke-width="5"/>
  <rect x="24" y="24" width="192" height="92" rx="10" fill="#fffdf5" opacity="0.22"/>
</svg>
"##
        ),
        PlantillaSvgVisual::LetreroColgado => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 260 90">
  <line x1="50" y1="0" x2="50" y2="24" stroke="#2b2b2b" stroke-width="4"/>
  <line x1="210" y1="0" x2="210" y2="24" stroke="#2b2b2b" stroke-width="4"/>
  <rect x="14" y="20" width="232" height="58" rx="12" fill="{color}" stroke="#2b2b2b" stroke-width="4"/>
  <circle cx="48" cy="49" r="14" fill="#fffdf5" opacity="0.85"/>
  <rect x="74" y="38" width="142" height="22" rx="6" fill="#fffdf5" opacity="0.75"/>
</svg>
"##
        ),
        PlantillaSvgVisual::TelonDeFondo => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 420">
  <rect x="0" y="0" width="1024" height="420" fill="{color}"/>
  <rect x="60" y="90" width="220" height="330" rx="8" fill="#2b2b2b" opacity="0.25"/>
  <rect x="340" y="50" width="260" height="370" rx="8" fill="#fffdf5" opacity="0.18"/>
  <rect x="660" y="110" width="280" height="310" rx="8" fill="#2b2b2b" opacity="0.20"/>
</svg>
"##
        ),
        PlantillaSvgVisual::Suelo => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 2048 768">
  <rect width="2048" height="768" fill="{color}"/>
  <rect x="40" y="190" width="1968" height="530" rx="28" fill="#fffdf5" opacity="0.25"/>
</svg>
"##
        ),
    }
}

/// Normaliza un nombre arbitrario a una clave ASCII segura para archivos y `assets.json`.
pub fn normalizar_clave_de_asset(nombre: &str) -> String {
    let mut salida = String::new();
    for c in nombre.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            salida.push(c.to_ascii_lowercase());
        } else if (c == ' ' || c == '-') && !salida.ends_with('_') && !salida.is_empty() {
            salida.push('_');
        }
    }
    let limpio = salida.trim_matches('_');
    if limpio.is_empty() {
        "asset_nuevo".to_string()
    } else {
        limpio.to_string()
    }
}

/// Valida el nombre y extensión de un archivo externo a importar, devolviendo
/// `(subcarpeta, nombre_archivo_normalizado)` compatible con `escenario-engine`.
pub fn clasificar_archivo_importado(nombre_archivo: &str) -> Result<(&'static str, String), String> {
    let solo_nombre = nombre_archivo
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim();

    if solo_nombre.is_empty() || solo_nombre.starts_with('.') {
        return Err("el nombre del archivo no es válido".to_string());
    }

    let Some((base, ext)) = solo_nombre.rsplit_once('.') else {
        return Err(format!("el archivo \"{solo_nombre}\" no tiene extensión"));
    };

    let ext_lower = ext.to_ascii_lowercase();
    let clave = normalizar_clave_de_asset(base);

    match ext_lower.as_str() {
        "svg" => Ok(("img", format!("{clave}.svg"))),
        "mp3" | "ogg" | "wav" | "m4a" => Ok(("voz", format!("{clave}.{ext_lower}"))),
        "mp4" => Ok(("video", format!("{clave}.mp4"))),
        "png" | "jpg" | "jpeg" | "webp" => Err(format!(
            "\"{solo_nombre}\" es una imagen raster (.{ext_lower}). En escenario-engine 3.0 todas las imágenes deben ser .svg vectoriales"
        )),
        otro => Err(format!(
            "formato \".{otro}\" no compatible en \"{solo_nombre}\". Usa .svg, .mp3, .ogg, .wav, .m4a o .mp4"
        )),
    }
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

    #[test]
    fn clasifica_archivos_importados_y_genera_plantillas_svg_validas() {
        assert_eq!(
            clasificar_archivo_importado("/ruta/Mi Arbol.SVG"),
            Ok(("img", "mi_arbol.svg".to_string()))
        );
        assert_eq!(
            clasificar_archivo_importado("vo_hola.mp3"),
            Ok(("voz", "vo_hola.mp3".to_string()))
        );
        assert!(clasificar_archivo_importado("foto.png").is_err());

        for &plantilla in PlantillaSvgVisual::TODAS {
            let svg = generar_svg_desde_plantilla(plantilla, "#3cff64");
            assert!(leer_dimensiones_svg(&svg).is_some());
        }
    }
}

