//! Modelo de dominio y plantillas para el editor básico de minijuegos de Pardalis.
//!
//! Todos los minijuegos respetan los principios de Pardalis:
//! - Nunca castigar (no hay vidas ni derrota; salir termina con `{ exito: false }`).
//! - Nada requiere leer (audio + elementos visuales).
//! - Respetan `senal` (AbortSignal) para limpiar oyentes y `enCadaCuadro` para pausar bien.

use crate::dominio::validacion::{ProblemaDeValidacion, Severidad};

/// Plantillas listas para empezar un minijuego desde el IDE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlantillaDeMinijuego {
    TocarYEscuchar,
    VoltearObjetos,
    EnBlanco,
}

impl PlantillaDeMinijuego {
    pub const TODAS: &'static [PlantillaDeMinijuego] = &[
        PlantillaDeMinijuego::TocarYEscuchar,
        PlantillaDeMinijuego::VoltearObjetos,
        PlantillaDeMinijuego::EnBlanco,
    ];

    pub fn etiqueta(self) -> &'static str {
        match self {
            PlantillaDeMinijuego::TocarYEscuchar => "Tocar y escuchar (vocabulario)",
            PlantillaDeMinijuego::VoltearObjetos => "Voltear objetos (estilo Tortillería)",
            PlantillaDeMinijuego::EnBlanco => "Minijuego en blanco",
        }
    }
}

/// Representación de un archivo de minijuego del proyecto.
#[derive(Debug, Clone, PartialEq)]
pub struct MinijuegoDelProyecto {
    /// Nombre exportado que se registra en `crearEscenario` y en `{ "juego": "..." }`.
    pub nombre: String,
    /// Ruta relativa al proyecto (ej. `minijuegos/tortilleria.ts`).
    pub ruta_relativa: String,
    /// Código fuente TypeScript/JavaScript del minijuego.
    pub codigo_fuente: String,
    /// Objetivo de `estado.objetivos` que otorga al lograrlo (opcional, solo referencia visual).
    pub objetivo_por_defecto: String,
}

/// Convierte un nombre libre en un identificador válido de exportación PascalCase ASCII.
pub fn normalizar_nombre_de_minijuego(nombre: &str) -> String {
    let mut resultado = String::new();
    let mut mayuscula_siguiente = true;
    for caracter in nombre.chars() {
        if caracter.is_ascii_alphanumeric() {
            if mayuscula_siguiente {
                resultado.push(caracter.to_ascii_uppercase());
                mayuscula_siguiente = false;
            } else {
                resultado.push(caracter);
            }
        } else {
            mayuscula_siguiente = true;
        }
    }
    if resultado.is_empty() || resultado.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        resultado.insert(0, 'M');
    }
    resultado
}

/// Convierte un nombre en un nombre de archivo seguro en minúsculas con guiones.
pub fn nombre_de_archivo_de_minijuego(nombre: &str) -> String {
    let mut salida = String::new();
    let mut anterior_guion = false;
    for caracter in nombre.chars() {
        if caracter.is_ascii_alphanumeric() {
            salida.push(caracter.to_ascii_lowercase());
            anterior_guion = false;
        } else if !anterior_guion && !salida.is_empty() {
            salida.push('-');
            anterior_guion = true;
        }
    }
    let limpio = salida.trim_end_matches('-');
    if limpio.is_empty() {
        "minijuego.ts".to_string()
    } else {
        format!("{limpio}.ts")
    }
}

/// Genera código fuente inicial para un minijuego compatible con `escenario-engine` 3.0.
pub fn generar_codigo_de_plantilla(
    nombre_exportado: &str,
    objetivo_otorgado: &str,
    plantilla: PlantillaDeMinijuego,
) -> String {
    let nombre = normalizar_nombre_de_minijuego(nombre_exportado);
    let objetivo = if objetivo_otorgado.trim().is_empty() {
        "reto_completado"
    } else {
        objetivo_otorgado.trim()
    };

    match plantilla {
        PlantillaDeMinijuego::TocarYEscuchar => format!(
            r#"// Minijuego {nombre}: tocar tarjetas visuales y escuchar cada palabra en inglés.
// Principios de Pardalis: nada requiere leer y nunca se castiga.

import type {{ Minijuego }} from '@pardalis/escenario-engine';

export const {nombre}: Minijuego = ({{ elemento, config, audio, senal }}) => {{
  return new Promise((terminar) => {{
    const palabras = leerPalabras(config);
    const colores = ['#f6b93b', '#78e08f', '#82ccdd', '#e58e26'];
    let tocadas = 0;

    elemento.style.cssText =
      'position:relative; display:flex; flex-direction:column; align-items:center;' +
      ' justify-content:center; gap:24px; background:#2c3a47; width:100%; height:100%;';

    const fila = document.createElement('div');
    fila.style.cssText = 'display:flex; flex-wrap:wrap; gap:20px; justify-content:center;';

    for (let i = 0; i < palabras.length; i++) {{
      const palabra = palabras[i];
      const boton = document.createElement('button');
      boton.type = 'button';
      boton.setAttribute('aria-label', palabra);
      boton.textContent = '🔊';
      boton.style.cssText =
        `width:120px; height:120px; border-radius:24px; border:6px solid #fffdf5;` +
        ` background:${{colores[i % colores.length]}}; font-size:48px; cursor:pointer;`;

      boton.addEventListener(
        'click',
        () => {{
          boton.disabled = true;
          boton.style.opacity = '0.6';
          tocadas++;
          void audio.decir(palabra, 'en');
          if (tocadas >= palabras.length) {{
            terminar({{ exito: true, otorgar: {{ {objetivo}: true }} }});
          }}
        }},
        {{ signal: senal }},
      );
      fila.append(boton);
    }}

    const salir = crearBotonDeSalir(() => terminar({{ exito: false }}), senal);
    elemento.append(fila, salir);
  }});
}};

function crearBotonDeSalir(alSalir: () => void, senal: AbortSignal): HTMLButtonElement {{
  const boton = document.createElement('button');
  boton.type = 'button';
  boton.textContent = '✕';
  boton.setAttribute('aria-label', 'Salir');
  boton.style.cssText =
    'position:absolute; top:16px; right:16px; width:64px; height:64px; border-radius:50%;' +
    ' border:4px solid #2b2b2b; background:#fffdf5; font-size:32px; cursor:pointer;';
  boton.addEventListener('click', alSalir, {{ signal: senal }});
  return boton;
}}

function leerPalabras(config: unknown): string[] {{
  if (typeof config === 'object' && config !== null && 'palabras' in config) {{
    const lista = (config as {{ palabras: unknown }}).palabras;
    if (Array.isArray(lista)) {{
      const limpias = lista.filter((item): item is string => typeof item === 'string');
      if (limpias.length > 0) return limpias;
    }}
  }}
  return ['hello', 'corn', 'water'];
}}
"#
        ),
        PlantillaDeMinijuego::VoltearObjetos => format!(
            r#"// Minijuego {nombre}: voltear elementos interactivos con pausa respetando enCadaCuadro.
// Principios de Pardalis: sin castigos, todo con sonido y salida amable.

import type {{ Minijuego }} from '@pardalis/escenario-engine';

const TOTAL_DE_ELEMENTOS = 3;
const PAUSA_FINAL_EN_SEGUNDOS = 0.8;

export const {nombre}: Minijuego = ({{ elemento, config, audio, senal, enCadaCuadro }}) => {{
  return new Promise((terminar) => {{
    const palabras = leerPalabras(config);
    let completados = 0;

    elemento.style.cssText =
      'position:relative; display:flex; align-items:center; justify-content:center;' +
      ' gap:24px; background:#3a2a1a; width:100%; height:100%;';

    for (let i = 0; i < TOTAL_DE_ELEMENTOS; i++) {{
      const pieza = document.createElement('button');
      pieza.type = 'button';
      pieza.setAttribute('aria-label', 'Tocar pieza');
      pieza.style.cssText =
        'width:110px; height:110px; border-radius:50%; border:6px solid #b98a45;' +
        ' background:#f6e3b0; cursor:pointer;';

      pieza.addEventListener(
        'click',
        () => {{
          pieza.style.background = '#d9a253';
          pieza.disabled = true;
          completados++;
          const palabra = palabras[i % palabras.length];
          if (palabra !== undefined) {{
            void audio.decir(palabra, 'en');
          }}
          if (completados === TOTAL_DE_ELEMENTOS) {{
            let restante = PAUSA_FINAL_EN_SEGUNDOS;
            const detener = enCadaCuadro((segundos) => {{
              restante -= segundos;
              if (restante > 0) return;
              detener();
              terminar({{ exito: true, otorgar: {{ {objetivo}: true }} }});
            }});
          }}
        }},
        {{ signal: senal }},
      );
      elemento.append(pieza);
    }}

    const salir = document.createElement('button');
    salir.type = 'button';
    salir.textContent = '✕';
    salir.setAttribute('aria-label', 'Salir');
    salir.style.cssText =
      'position:absolute; top:16px; right:16px; width:64px; height:64px; border-radius:50%;' +
      ' border:4px solid #2b2b2b; background:#fffdf5; font-size:32px; cursor:pointer;';
    salir.addEventListener('click', () => terminar({{ exito: false }}), {{ signal: senal }});
    elemento.append(salir);
  }});
}};

function leerPalabras(config: unknown): string[] {{
  if (typeof config === 'object' && config !== null && 'palabras' in config) {{
    const lista = (config as {{ palabras: unknown }}).palabras;
    if (Array.isArray(lista)) {{
      return lista.filter((item): item is string => typeof item === 'string');
    }}
  }}
  return ['hot', 'corn'];
}}
"#
        ),
        PlantillaDeMinijuego::EnBlanco => format!(
            r#"// Minijuego {nombre}.
// Recibe {{ elemento, config, audio, assets, senal, enCadaCuadro }} y devuelve una Promesa.

import type {{ Minijuego }} from '@pardalis/escenario-engine';

export const {nombre}: Minijuego = ({{ elemento, audio, senal }}) => {{
  return new Promise((terminar) => {{
    elemento.style.cssText =
      'position:relative; display:flex; gap:24px; align-items:center;' +
      ' justify-content:center; background:#233142; width:100%; height:100%;';

    const listo = document.createElement('button');
    listo.type = 'button';
    listo.textContent = '★';
    listo.setAttribute('aria-label', 'Terminar');
    listo.style.cssText =
      'width:120px; height:120px; border-radius:24px; font-size:56px; cursor:pointer;';
    listo.addEventListener(
      'click',
      async () => {{
        await audio.decir('great', 'en');
        terminar({{ exito: true, otorgar: {{ {objetivo}: true }} }});
      }},
      {{ signal: senal }},
    );

    const salir = document.createElement('button');
    salir.type = 'button';
    salir.textContent = '✕';
    salir.setAttribute('aria-label', 'Salir');
    salir.style.cssText =
      'position:absolute; top:16px; right:16px; width:64px; height:64px; border-radius:50%; cursor:pointer;';
    salir.addEventListener('click', () => terminar({{ exito: false }}), {{ signal: senal }});

    elemento.append(listo, salir);
  }});
}};
"#
        ),
    }
}

/// Revisa de forma estática que el código del minijuego cumpla el contrato de escenario-engine y Pardalis.
pub fn revisar_minijuego(minijuego: &MinijuegoDelProyecto) -> Vec<ProblemaDeValidacion> {
    let mut problemas = Vec::new();
    let codigo = &minijuego.codigo_fuente;
    let ubicacion = format!("minijuego {}", minijuego.ruta_relativa);

    let export_const = format!("export const {}", minijuego.nombre);
    let export_fn = format!("export function {}", minijuego.nombre);
    if !codigo.contains(&export_const) && !codigo.contains(&export_fn) {
        problemas.push(ProblemaDeValidacion {
            severidad: Severidad::Error,
            ubicacion: ubicacion.clone(),
            mensaje: format!(
                "no se encontró `export const {}` ni `export function {}`",
                minijuego.nombre, minijuego.nombre
            ),
        });
    }

    if !codigo.contains("exito") {
        problemas.push(ProblemaDeValidacion {
            severidad: Severidad::Error,
            ubicacion: ubicacion.clone(),
            mensaje: "el minijuego debe resolver con un objeto `{ exito: true | false }`".to_string(),
        });
    }

    if !codigo.contains("senal") {
        problemas.push(ProblemaDeValidacion {
            severidad: Severidad::Advertencia,
            ubicacion: ubicacion.clone(),
            mensaje: "no usa `senal` (AbortSignal) para limpiar oyentes al cerrar el minijuego".to_string(),
        });
    }

    if !codigo.contains("audio.") {
        problemas.push(ProblemaDeValidacion {
            severidad: Severidad::Advertencia,
            ubicacion: ubicacion.clone(),
            mensaje: "no usa `audio` (principio de Pardalis: nada debe requerir leer)".to_string(),
        });
    }

    let en_minusculas = codigo.to_ascii_lowercase();
    for palabra_punitiva in ["perdiste", "incorrecto", "game over", "vidas"] {
        if en_minusculas.contains(palabra_punitiva) {
            problemas.push(ProblemaDeValidacion {
                severidad: Severidad::Advertencia,
                ubicacion: ubicacion.clone(),
                mensaje: format!(
                    "aparece \"{palabra_punitiva}\": recuerda el principio de Pardalis de nunca castigar"
                ),
            });
        }
    }

    problemas
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plantilla_generada_pasa_revision_sin_errores_ni_advertencias() {
        let codigo = generar_codigo_de_plantilla(
            "fruteria dulce",
            "frutas",
            PlantillaDeMinijuego::TocarYEscuchar,
        );
        let minijuego = MinijuegoDelProyecto {
            nombre: "FruteriaDulce".to_string(),
            ruta_relativa: "minijuegos/fruteria-dulce.ts".to_string(),
            codigo_fuente: codigo,
            objetivo_por_defecto: "frutas".to_string(),
        };
        let problemas = revisar_minijuego(&minijuego);
        assert!(problemas.is_empty(), "problemas inesperados: {problemas:?}");
    }

    #[test]
    fn detecta_palabras_punitivas_y_falta_de_export() {
        let minijuego = MinijuegoDelProyecto {
            nombre: "Prueba".to_string(),
            ruta_relativa: "minijuegos/prueba.ts".to_string(),
            codigo_fuente: "const x = 'Perdiste';".to_string(),
            objetivo_por_defecto: String::new(),
        };
        let problemas = revisar_minijuego(&minijuego);
        assert!(problemas.iter().any(|p| p.severidad == Severidad::Error));
        assert!(problemas
            .iter()
            .any(|p| p.mensaje.contains("nunca castigar")));
    }
}
