//! Capa de dominio puro del IDE de escenario-engine.
//!
//! Regla hexagonal estricta: ningún archivo en `dominio/` importa GTK, `std::fs`,
//! `std::net`, `std::process`, `serde` ni nada de `aplicacion/` o `adaptadores/`.

pub mod assets;
pub mod contenido;
pub mod geometria;
pub mod historial;
pub mod mapa;
pub mod minijuego;
pub mod proyecto;
pub mod recientes;
pub mod svg_mini;
pub mod validacion;
pub mod valor;
