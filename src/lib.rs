//! Biblioteca principal de `escenario-editor`.
//!
//! Organizada con arquitectura hexagonal estricta:
//! - `dominio`: reglas puras del juego, mapas, contenido, assets, minijuegos y validación.
//! - `puertos`: contratos de salida independientes de la tecnología.
//! - `aplicacion`: casos de uso completos del IDE, probables sin cargar GTK.
//! - `adaptadores`: implementaciones concretas (GTK4, formato JSON/Tiled, disco, servidor HTTP, sistema y memoria).

pub mod adaptadores;
pub mod aplicacion;
pub mod dominio;
pub mod puertos;
