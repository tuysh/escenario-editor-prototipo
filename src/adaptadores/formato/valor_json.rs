//! Conversión bidireccional entre `serde_json::Value` y `dominio::valor::Valor`.

use std::collections::BTreeMap;

use serde_json::{Map, Number, Value};

use crate::dominio::valor::Valor;

pub fn desde_json(valor: &Value) -> Valor {
    match valor {
        Value::Null => Valor::Nulo,
        Value::Bool(b) => Valor::Booleano(*b),
        Value::Number(n) => Valor::Numero(n.as_f64().unwrap_or(0.0)),
        Value::String(texto) => Valor::Texto(texto.clone()),
        Value::Array(items) => Valor::Lista(items.iter().map(desde_json).collect()),
        Value::Object(mapa) => {
            let mut resultado = BTreeMap::new();
            for (clave, val) in mapa {
                if clave == "__proto__" {
                    continue;
                }
                resultado.insert(clave.clone(), desde_json(val));
            }
            Valor::Objeto(resultado)
        }
    }
}

pub fn hacia_json(valor: &Valor) -> Value {
    match valor {
        Valor::Nulo => Value::Null,
        Valor::Booleano(b) => Value::Bool(*b),
        Valor::Numero(n) => {
            if n.fract() == 0.0 && *n >= (i64::MIN as f64) && *n <= (i64::MAX as f64) {
                Value::Number(Number::from(*n as i64))
            } else {
                Number::from_f64(*n)
                    .map(Value::Number)
                    .unwrap_or(Value::Null)
            }
        }
        Valor::Texto(texto) => Value::String(texto.clone()),
        Valor::Lista(items) => Value::Array(items.iter().map(hacia_json).collect()),
        Valor::Objeto(mapa) => {
            let mut salida = Map::new();
            for (clave, val) in mapa {
                if clave == "__proto__" {
                    continue;
                }
                salida.insert(clave.clone(), hacia_json(val));
            }
            Value::Object(salida)
        }
    }
}
