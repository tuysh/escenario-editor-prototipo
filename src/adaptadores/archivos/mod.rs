//! Adaptador real del sistema de archivos (`std::fs`) implementando `RepositorioDeArchivos`.

use std::fs;
use std::path::Path;

use crate::puertos::RepositorioDeArchivos;

/// Repositorio de archivos sobre el disco local (Linux, Windows y macOS).
#[derive(Debug, Default, Clone, Copy)]
pub struct ArchivosDelDisco;

impl RepositorioDeArchivos for ArchivosDelDisco {
    fn leer_texto(&self, ruta: &str) -> Result<String, String> {
        fs::read_to_string(ruta)
            .map_err(|e| format!("no se pudo leer el archivo \"{ruta}\": {e}"))
    }

    fn leer_bytes(&self, ruta: &str) -> Result<Vec<u8>, String> {
        fs::read(ruta).map_err(|e| format!("no se pudo leer el archivo \"{ruta}\": {e}"))
    }

    fn escribir_texto(&self, ruta: &str, contenido: &str) -> Result<(), String> {
        self.escribir_bytes(ruta, contenido.as_bytes())
    }

    fn escribir_bytes(&self, ruta: &str, bytes: &[u8]) -> Result<(), String> {
        let path = Path::new(ruta);
        if let Some(padre) = path.parent() {
            if !padre.as_os_str().is_empty() {
                fs::create_dir_all(padre).map_err(|e| {
                    format!(
                        "no se pudo crear la carpeta \"{}\": {e}",
                        padre.display()
                    )
                })?;
            }
        }
        fs::write(path, bytes).map_err(|e| format!("no se pudo escribir \"{ruta}\": {e}"))
    }

    fn eliminar_archivo(&self, ruta: &str) -> Result<(), String> {
        let path = Path::new(ruta);
        if !path.exists() {
            return Ok(());
        }
        fs::remove_file(path).map_err(|e| format!("no se pudo eliminar \"{ruta}\": {e}"))
    }

    fn existe(&self, ruta: &str) -> bool {
        Path::new(ruta).exists()
    }

    fn crear_carpeta(&self, ruta: &str) -> Result<(), String> {
        fs::create_dir_all(ruta)
            .map_err(|e| format!("no se pudo crear la carpeta \"{ruta}\": {e}"))
    }

    fn listar_archivos_recursivo(&self, carpeta: &str) -> Result<Vec<String>, String> {
        let base = Path::new(carpeta);
        if !base.exists() {
            return Ok(Vec::new());
        }
        let mut salida = Vec::new();
        recorrer_carpeta(base, base, &mut salida)?;
        salida.sort();
        Ok(salida)
    }
}

fn recorrer_carpeta(base: &Path, actual: &Path, salida: &mut Vec<String>) -> Result<(), String> {
    let entradas = fs::read_dir(actual)
        .map_err(|e| format!("no se pudo listar \"{}\": {e}", actual.display()))?;

    for entrada in entradas {
        let entrada =
            entrada.map_err(|e| format!("error al leer carpeta \"{}\": {e}", actual.display()))?;
        let Ok(tipo) = entrada.file_type() else {
            continue;
        };
        if tipo.is_symlink() {
            continue;
        }
        let ruta = entrada.path();
        if tipo.is_dir() {
            let nombre = entrada.file_name();
            if nombre == ".git" || nombre == "node_modules" || nombre == "target" {
                continue;
            }
            recorrer_carpeta(base, &ruta, salida)?;
        } else if tipo.is_file() {
            let relativa = ruta
                .strip_prefix(base)
                .map_err(|e| format!("ruta inesperada \"{}\": {e}", ruta.display()))?;
            let texto = relativa.to_string_lossy().replace('\\', "/");
            salida.push(texto);
        }
    }
    Ok(())
}
