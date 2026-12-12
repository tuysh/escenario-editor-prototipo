//! Capa de aplicación (casos de uso) del IDE.
//!
//! Solo importa `dominio/` y `puertos/`. Toda la lógica interactiva del IDE vive aquí
//! y se prueba sin cargar GTK ni tocar el disco.

pub mod controlador;
pub mod empaquetar;
pub mod gestion_assets;
pub mod host_web;
