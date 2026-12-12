//! Prueba automática de reglas de arquitectura hexagonal.
//!
//! Lee el código fuente de `src/` y garantiza que las flechas de dependencia
//! apunten siempre hacia adentro (dominio <- puertos <- aplicacion <- adaptadores).

use std::fs;
use std::path::{Path, PathBuf};

fn listar_archivos_rs(carpeta: &Path) -> Vec<PathBuf> {
    let mut salida = Vec::new();
    let Ok(entradas) = fs::read_dir(carpeta) else {
        return salida;
    };
    for entrada in entradas.flatten() {
        let ruta = entrada.path();
        if ruta.is_dir() {
            salida.extend(listar_archivos_rs(&ruta));
        } else if ruta.extension().and_then(|e| e.to_str()) == Some("rs") {
            salida.push(ruta);
        }
    }
    salida
}

fn comprobar_prohibidos(carpeta: &str, prohibidos: &[&str]) {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join(carpeta);
    let archivos = listar_archivos_rs(&raiz);
    assert!(
        !archivos.is_empty(),
        "no se encontraron archivos .rs en {carpeta}"
    );

    for archivo in archivos {
        let contenido = fs::read_to_string(&archivo).expect("debe poderse leer el archivo .rs");
        for linea in contenido.lines() {
            let limpia = linea.trim();
            if limpia.starts_with("//") {
                continue;
            }
            for prohibido in prohibidos {
                assert!(
                    !limpia.contains(prohibido),
                    "Regla hexagonal violada en {}: contiene `{}` en la línea `{}`",
                    archivo.display(),
                    prohibido,
                    limpia
                );
            }
        }
    }
}

#[test]
fn dominio_no_importa_puertos_aplicacion_adaptadores_ni_tecnologias_externas() {
    comprobar_prohibidos(
        "src/dominio",
        &[
            "crate::puertos",
            "crate::aplicacion",
            "crate::adaptadores",
            "gtk4",
            "serde",
            "std::fs",
            "std::net",
            "std::process",
        ],
    );
}

#[test]
fn puertos_solo_dependen_de_dominio() {
    comprobar_prohibidos(
        "src/puertos",
        &[
            "crate::aplicacion",
            "crate::adaptadores",
            "gtk4",
            "serde",
            "std::fs",
            "std::net",
            "std::process",
        ],
    );
}

#[test]
fn aplicacion_nunca_importa_adaptadores_ni_gtk_ni_disco_ni_red() {
    comprobar_prohibidos(
        "src/aplicacion",
        &[
            "crate::adaptadores",
            "gtk4",
            "serde",
            "std::fs",
            "std::net",
            "std::process",
        ],
    );
}

#[test]
fn gtk_no_aparece_fuera_de_adaptadores_gtk_y_main() {
    for carpeta in [
        "src/adaptadores/archivos",
        "src/adaptadores/formato",
        "src/adaptadores/memoria",
        "src/adaptadores/servidor_web",
        "src/adaptadores/sistema",
    ] {
        comprobar_prohibidos(carpeta, &["gtk4"]);
    }
}
