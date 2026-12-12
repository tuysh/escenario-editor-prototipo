//! Adaptadores de infraestructura y de interfaz gráfica (capa exterior de la arquitectura hexagonal).

pub mod archivos;
pub mod formato;
#[cfg(feature = "gui")]
pub mod gtk;
pub mod memoria;
pub mod servidor_web;
pub mod sistema;
