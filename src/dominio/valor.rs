//! Representación pura de valores dinámicos estilo JSON dentro del dominio.
//!
//! Permite guardar configuraciones abiertas (como `config` de minijuegos o pasos avanzados)
//! sin acoplar `dominio/` a `serde_json`.

use std::collections::BTreeMap;

/// Valor de datos estructurado independiente de la librería de serialización.
#[derive(Debug, Clone, PartialEq)]
pub enum Valor {
    Nulo,
    Booleano(bool),
    Numero(f64),
    Texto(String),
    Lista(Vec<Valor>),
    Objeto(BTreeMap<String, Valor>),
}

impl Valor {
    pub fn es_nulo(&self) -> bool {
        matches!(self, Valor::Nulo)
    }

    pub fn como_texto(&self) -> Option<&str> {
        match self {
            Valor::Texto(texto) => Some(texto.as_str()),
            _ => None,
        }
    }

    pub fn como_objeto(&self) -> Option<&BTreeMap<String, Valor>> {
        match self {
            Valor::Objeto(mapa) => Some(mapa),
            _ => None,
        }
    }

    pub fn como_lista(&self) -> Option<&[Valor]> {
        match self {
            Valor::Lista(elementos) => Some(elementos.as_slice()),
            _ => None,
        }
    }

    pub fn objeto_vacio() -> Self {
        Valor::Objeto(BTreeMap::new())
    }
}
