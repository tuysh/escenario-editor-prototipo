//! Puertos (contratos) de la arquitectura hexagonal del IDE.
//!
//! La capa `aplicacion/` solo depende de estos traits y de `dominio/`.
//! Ningún puerto menciona GTK, `serde`, `std::fs`, `std::net` ni `std::process`.

use crate::dominio::assets::{ConfiguracionDeAssets, ManifiestoDeAssets};
use crate::dominio::contenido::ContenidoDelNivel;
use crate::dominio::mapa::MapaDelNivel;
use crate::dominio::proyecto::{ConfiguracionDelProyecto, DescripcionDeNivel};
use crate::dominio::recientes::ProyectoReciente;

/// Puerto de lectura y escritura de archivos locales o en memoria.
pub trait RepositorioDeArchivos {
    fn leer_texto(&self, ruta: &str) -> Result<String, String>;
    fn leer_bytes(&self, ruta: &str) -> Result<Vec<u8>, String>;
    fn escribir_texto(&self, ruta: &str, contenido: &str) -> Result<(), String>;
    fn escribir_bytes(&self, ruta: &str, bytes: &[u8]) -> Result<(), String>;
    fn eliminar_archivo(&self, ruta: &str) -> Result<(), String>;
    fn existe(&self, ruta: &str) -> bool;
    fn crear_carpeta(&self, ruta: &str) -> Result<(), String>;
    /// Lista todas las rutas relativas (separadas con `/`) dentro de `carpeta`.
    fn listar_archivos_recursivo(&self, carpeta: &str) -> Result<Vec<String>, String>;
}

/// Puerto de serialización y deserialización de formatos de `escenario-engine`.
pub trait FormatoDeArchivos {
    fn leer_proyecto(&self, texto: &str) -> Result<ConfiguracionDelProyecto, String>;
    fn escribir_proyecto(&self, config: &ConfiguracionDelProyecto) -> Result<String, String>;

    fn leer_descripcion_de_nivel(&self, texto: &str) -> Result<DescripcionDeNivel, String>;
    fn escribir_descripcion_de_nivel(&self, descripcion: &DescripcionDeNivel) -> Result<String, String>;

    fn leer_mapa(&self, texto: &str) -> Result<MapaDelNivel, String>;
    fn escribir_mapa(&self, mapa: &MapaDelNivel) -> Result<String, String>;
    fn actualizar_mapa(&self, texto: &str, mapa: &MapaDelNivel) -> Result<Option<String>, String>;

    fn leer_contenido(&self, texto: &str) -> Result<ContenidoDelNivel, String>;
    fn escribir_contenido(&self, contenido: &ContenidoDelNivel) -> Result<String, String>;

    fn leer_manifiesto(&self, texto: &str) -> Result<ManifiestoDeAssets, String>;
    fn escribir_manifiesto(&self, manifiesto: &ManifiestoDeAssets) -> Result<String, String>;

    fn leer_configuracion_de_assets(&self, texto: &str) -> Result<ConfiguracionDeAssets, String>;
    fn escribir_configuracion_de_assets(&self, config: &ConfiguracionDeAssets) -> Result<String, String>;

    fn leer_recientes(&self, texto: &str) -> Result<Vec<ProyectoReciente>, String>;
    fn escribir_recientes(&self, recientes: &[ProyectoReciente]) -> Result<String, String>;
}

/// Parámetros para arrancar el servidor local de pruebas del juego.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfiguracionDeServidor {
    /// Carpeta raíz del proyecto del usuario.
    pub carpeta_proyecto: String,
    /// Carpeta local opcional de `escenario-engine` (si existe `dist/` o `src/`).
    pub carpeta_motor_local: Option<String>,
    /// HTML generado del host de pruebas (`index.html`).
    pub html_inicio: String,
    /// Código JS generado del host de pruebas (`host-prueba.js`).
    pub script_host: String,
    /// Puerto preferido (0 = elegir puerto libre automáticamente).
    pub puerto_preferido: u16,
}

/// Estado observable del servidor de pruebas en ejecución.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EstadoDelServidor {
    pub url_base: String,
    pub puerto: u16,
}

/// Puerto para iniciar y detener el servidor HTTP ligero de vista previa.
pub trait ServidorDePrueba {
    fn iniciar(&mut self, configuracion: ConfiguracionDeServidor) -> Result<EstadoDelServidor, String>;
    fn detener(&mut self) -> Result<(), String>;
    fn estado(&self) -> Option<EstadoDelServidor>;
}

/// Resultado de ejecutar un comando externo (por ejemplo, `bun` o `escenario-engine`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SalidaDeComando {
    pub codigo_salida: i32,
    pub salida_estandar: String,
    pub salida_error: String,
}

/// Puerto para invocar herramientas externas opcionales (como Bun para empaquetar JS/TS).
pub trait EjecutorDeComandos {
    fn ejecutar(
        &self,
        programa: &str,
        argumentos: &[String],
        carpeta_trabajo: &str,
    ) -> Result<SalidaDeComando, String>;
}

/// Puerto para abrir la URL del juego en el navegador predeterminado del sistema operativo.
pub trait LanzadorDeNavegador {
    fn abrir_url(&self, url: &str) -> Result<(), String>;
}

/// Puerto de telemetría liviana de memoria RAM usada por el proceso del IDE.
pub trait MonitorDeMemoria {
    fn ram_actual_en_kb(&self) -> Option<u64>;
}
