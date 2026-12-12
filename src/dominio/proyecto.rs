//! Modelo de dominio de un proyecto de aventura editable en el IDE.
//!
//! Un proyecto agrupa varios niveles (cada uno con su `nivel.json`, `mapa.tmj`, `contenido.json`
//! y carpetas de `assets`), una lista de minijuegos del host y la ruta opcional a una copia local
//! de `escenario-engine`.

use std::collections::BTreeMap;

use crate::dominio::assets::ManifiestoDeAssets;
use crate::dominio::contenido::ContenidoDelNivel;
use crate::dominio::mapa::MapaDelNivel;
use crate::dominio::minijuego::MinijuegoDelProyecto;

/// Contenido del archivo `nivel.json`.
#[derive(Debug, Clone, PartialEq)]
pub struct DescripcionDeNivel {
    pub mapa: String,
    pub contenido: String,
    pub assets: Vec<String>,
}

impl Default for DescripcionDeNivel {
    fn default() -> Self {
        Self {
            mapa: "mapa.tmj".to_string(),
            contenido: "contenido.json".to_string(),
            assets: vec![".".to_string()],
        }
    }
}

/// Estado en memoria de un nivel abierto para edición.
#[derive(Debug, Clone, PartialEq)]
pub struct NivelAbierto {
    /// Identificador lógico del nivel (ej. `barrio`, `casa`).
    pub id: String,
    /// Ruta relativa a la raíz del proyecto hasta `nivel.json` (ej. `niveles/barrio/nivel.json`).
    pub ruta_nivel_json: String,
    pub descripcion: DescripcionDeNivel,
    pub mapa: MapaDelNivel,
    pub contenido: ContenidoDelNivel,
    /// Unión de los manifiestos de todas las carpetas declaradas en `descripcion.assets`.
    pub assets_combinados: ManifiestoDeAssets,
    /// Indica si hay cambios sin guardar en disco.
    pub modificado: bool,
}

impl NivelAbierto {
    /// Carpeta relativa del nivel (ej. `niveles/barrio` a partir de `niveles/barrio/nivel.json`).
    pub fn carpeta_relativa(&self) -> String {
        match self.ruta_nivel_json.rsplit_once('/') {
            Some((carpeta, _)) => carpeta.to_string(),
            None => ".".to_string(),
        }
    }

    /// Ruta relativa al mapa del nivel dentro del proyecto.
    pub fn ruta_mapa(&self) -> String {
        unir_ruta_relativa(&self.carpeta_relativa(), &self.descripcion.mapa)
    }

    /// Ruta relativa al `contenido.json` del nivel dentro del proyecto.
    pub fn ruta_contenido(&self) -> String {
        unir_ruta_relativa(&self.carpeta_relativa(), &self.descripcion.contenido)
    }
}

/// Configuración persistida en `proyecto.escenario.json`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfiguracionDelProyecto {
    pub titulo: String,
    pub nivel_inicial: String,
    /// Mapa `id_nivel -> ruta relativa a nivel.json`.
    pub niveles: BTreeMap<String, String>,
    /// Lista de rutas relativas a archivos de minijuegos (`minijuegos/tortilleria.ts`).
    pub minijuegos: BTreeMap<String, String>,
    /// Ruta local opcional al repositorio `escenario-engine` para correr pruebas sin npm.
    pub ruta_motor_local: Option<String>,
}

impl ConfiguracionDelProyecto {
    pub fn nuevo(titulo: &str, nivel_inicial: &str) -> Self {
        let mut niveles = BTreeMap::new();
        niveles.insert(
            nivel_inicial.to_string(),
            format!("niveles/{nivel_inicial}/nivel.json"),
        );
        Self {
            titulo: titulo.to_string(),
            nivel_inicial: nivel_inicial.to_string(),
            niveles,
            minijuegos: BTreeMap::new(),
            ruta_motor_local: None,
        }
    }
}

/// Proyecto completo cargado en el IDE.
#[derive(Debug, Clone, PartialEq)]
pub struct Proyecto {
    /// Ruta absoluta o lógica de la carpeta raíz del proyecto.
    pub raiz: String,
    pub configuracion: ConfiguracionDelProyecto,
    pub niveles: BTreeMap<String, NivelAbierto>,
    pub minijuegos: BTreeMap<String, MinijuegoDelProyecto>,
}

/// Une una carpeta base y una ruta relativa normalizando `.` y `..` con separador `/`.
pub fn unir_ruta_relativa(base: &str, relativa: &str) -> String {
    let mut segmentos: Vec<&str> = Vec::new();
    for parte in base.split('/').chain(relativa.split('/')) {
        match parte {
            "" | "." => {}
            ".." => {
                segmentos.pop();
            }
            otro => segmentos.push(otro),
        }
    }
    if segmentos.is_empty() {
        ".".to_string()
    } else {
        segmentos.join("/")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_rutas_relativas_con_parent_correctamente() {
        assert_eq!(
            unir_ruta_relativa("niveles/barrio", "../comun"),
            "niveles/comun"
        );
        assert_eq!(
            unir_ruta_relativa("niveles/barrio", "mapa.tmj"),
            "niveles/barrio/mapa.tmj"
        );
    }
}
