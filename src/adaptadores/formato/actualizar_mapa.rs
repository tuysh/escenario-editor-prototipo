//! Tiled guarda metadatos, capas auxiliares y propiedades que no aparecen en el inspector.
//! Aplicamos al documento original solo las diferencias entre los dos modelos del editor.
use super::mapa_tmj::{escribir_mapa_tmj, leer_mapa_tmj};
use crate::dominio::mapa::MapaDelNivel;
use serde_json::Value;

pub fn actualizar(texto: &str, mapa: &MapaDelNivel) -> Result<Option<String>, String> {
    let previo = leer_mapa_tmj(texto)?;
    if previo == *mapa {
        return Ok(None);
    }
    let json = |s: &str| serde_json::from_str::<Value>(s).map_err(|e| e.to_string());
    let mut original = json(texto)?;
    let antes = json(&escribir_mapa_tmj(&previo)?)?;
    let despues = json(&escribir_mapa_tmj(mapa)?)?;
    let mut siguiente = original["nextlayerid"].as_u64().unwrap_or(1);
    if let Some(capas) = original["layers"].as_array() {
        for capa in capas {
            siguiente = siguiente.max(capa["id"].as_u64().unwrap_or(0) + 1);
        }
    }
    for campo in ["width", "height", "tilewidth", "tileheight", "nextobjectid"] {
        if antes[campo] != despues[campo] {
            original[campo] = despues[campo].clone();
        }
    }
    let capas = original["layers"]
        .as_array_mut()
        .ok_or("Faltan las capas de Tiled")?;
    for capa in &mut *capas {
        let nombre = &capa["name"];
        let anterior = buscar(&antes["layers"], "name", nombre);
        let nueva = buscar(&despues["layers"], "name", nombre);
        if anterior == nueva {
            continue;
        }
        if nombre == "suelo" {
            for campo in ["offsetx", "offsety", "image"] {
                if anterior[campo] != nueva[campo] {
                    capa[campo] = nueva[campo].clone();
                }
            }
            actualizar_lista(capa, anterior, nueva, "properties", "name");
        } else {
            actualizar_lista(capa, anterior, nueva, "objects", "id");
        }
    }
    let inicial = siguiente;
    for nueva in despues["layers"].as_array().unwrap() {
        if !capas.iter().any(|c| c["name"] == nueva["name"]) {
            let mut capa = nueva.clone();
            capa["id"] = siguiente.into();
            siguiente += 1;
            capas.push(capa);
        }
    }
    if siguiente != inicial {
        original["nextlayerid"] = siguiente.into();
    }
    let salida = serde_json::to_string_pretty(&original).map_err(|e| e.to_string())?;
    Ok(Some(salida))
}

fn buscar<'a>(lista: &'a Value, campo: &str, clave: &Value) -> &'a Value {
    lista
        .as_array()
        .and_then(|a| a.iter().find(|v| v[campo] == *clave))
        .unwrap_or(&Value::Null)
}

fn actualizar_lista(
    original: &mut Value,
    antes: &Value,
    despues: &Value,
    campo: &str,
    clave: &str,
) {
    if antes[campo] == despues[campo] {
        return;
    }
    if original[campo].is_null() {
        original[campo] = Value::Array(vec![]);
    }
    let Some(lista) = original[campo].as_array_mut() else {
        return;
    };
    lista.retain_mut(|objeto| {
        let anterior = buscar(&antes[campo], clave, &objeto[clave]);
        if anterior.is_null() {
            return true;
        }
        let nuevo = buscar(&despues[campo], clave, &objeto[clave]);
        let Some(campos) = nuevo.as_object() else {
            return false;
        };
        if nuevo == anterior {
            return true;
        }
        for (k, valor) in campos {
            if anterior[k] == *valor || k == "properties" {
                continue;
            }
            if k == "type" && objeto.get("class").is_some() {
                objeto["class"] = valor.clone();
            } else {
                objeto[k] = valor.clone();
            }
        }
        if campo == "objects" {
            actualizar_lista(objeto, anterior, nuevo, "properties", "name");
        }
        true
    });
    if let Some(nuevos) = despues[campo].as_array() {
        for nuevo in nuevos {
            if buscar(&antes[campo], clave, &nuevo[clave]).is_null() {
                lista.push(nuevo.clone());
            }
        }
    }
}
