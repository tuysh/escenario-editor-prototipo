//! Lector y escritor del formato de mapa de Tiled (`.tmj`) usado por escenario-engine 3.0.
//!
//! Mantiene compatibilidad exacta con los mapas de ejemplo `casa/mapa.tmj` y `barrio/mapa.tmj`.

use serde_json::{json, Map, Value};

use crate::dominio::geometria::{Punto2D, Rectangulo};
use crate::dominio::mapa::{
    AreaDePiso, CapaDeSuelo, ClaseDeDecorado, DireccionDeMirada, FormaDeArea, InicioDelJugador,
    MapaDelNivel, NpcEnMapa, ObjetoDeDecorado, PuntoDeNavegacion, SalidaEnMapa, Telon, ZonaEnMapa,
};

pub fn leer_mapa_tmj(texto: &str) -> Result<MapaDelNivel, String> {
    let raiz: Value =
        serde_json::from_str(texto).map_err(|e| format!("mapa.tmj inválido: {e}"))?;

    let ancho_en_cuadros = raiz
        .get("width")
        .and_then(Value::as_u64)
        .unwrap_or(32) as u32;
    let alto_en_cuadros = raiz
        .get("height")
        .and_then(Value::as_u64)
        .unwrap_or(12) as u32;
    let tamano_de_cuadro_en_pixeles = raiz
        .get("tilewidth")
        .and_then(Value::as_u64)
        .unwrap_or(64) as u32;
    let mut siguiente_id_objeto = raiz
        .get("nextobjectid")
        .and_then(Value::as_u64)
        .unwrap_or(1) as u32;

    let mut mapa = MapaDelNivel {
        ancho_en_cuadros,
        alto_en_cuadros,
        tamano_de_cuadro_en_pixeles,
        suelo: None,
        telones: Vec::new(),
        decorado: Vec::new(),
        npcs: Vec::new(),
        inicio_jugador: None,
        puntos: Vec::new(),
        salida: None,
        zonas: Vec::new(),
        piso: Vec::new(),
        siguiente_id_objeto,
    };

    let capas = raiz
        .get("layers")
        .and_then(Value::as_array)
        .ok_or_else(|| "mapa.tmj: falta el arreglo `layers`".to_string())?;

    let mut id_maximo: u32 = 0;

    for capa in capas {
        let nombre_capa = capa.get("name").and_then(Value::as_str).unwrap_or("");
        let tipo_capa = capa.get("type").and_then(Value::as_str).unwrap_or("");

        if propiedad_bool(capa, "ignorar").unwrap_or(false) {
            continue;
        }

        if nombre_capa == "suelo" && tipo_capa == "imagelayer" {
            let imagen = capa
                .get("image")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let asset = propiedad_texto(capa, "asset").unwrap_or_default();
            let x = capa.get("offsetx").or_else(|| capa.get("x")).and_then(Value::as_f64).unwrap_or(0.0);
            let y = capa.get("offsety").or_else(|| capa.get("y")).and_then(Value::as_f64).unwrap_or(0.0);
            mapa.suelo = Some(CapaDeSuelo {
                imagen,
                asset,
                desplazamiento: Punto2D::nuevo(x, y),
            });
            continue;
        }

        let Some(objetos) = capa.get("objects").and_then(Value::as_array) else {
            continue;
        };

        for objeto in objetos {
            let id = objeto.get("id").and_then(Value::as_u64).unwrap_or(0) as u32;
            if id > id_maximo {
                id_maximo = id;
            }
            let nombre = objeto
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let clase_texto = objeto
                .get("class")
                .or_else(|| objeto.get("type"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let x = objeto.get("x").and_then(Value::as_f64).unwrap_or(0.0);
            let y = objeto.get("y").and_then(Value::as_f64).unwrap_or(0.0);
            let ancho = objeto.get("width").and_then(Value::as_f64).unwrap_or(0.0);
            let alto = objeto.get("height").and_then(Value::as_f64).unwrap_or(0.0);

            match nombre_capa {
                "telones" => {
                    let puntos = leer_lista_de_puntos(objeto, "polyline", x, y);
                    let inicio = puntos.first().copied().unwrap_or(Punto2D::nuevo(x, y));
                    let fin = puntos
                        .get(1)
                        .copied()
                        .unwrap_or(Punto2D::nuevo(x + ancho.max(100.0), y));
                    let asset = propiedad_texto(objeto, "asset").unwrap_or_default();
                    let alto_px = propiedad_numero(objeto, "alto").unwrap_or(400.0);
                    mapa.telones.push(Telon {
                        id_objeto: id,
                        nombre,
                        inicio,
                        fin,
                        asset,
                        alto_en_pixeles: alto_px,
                    });
                }
                "decorado" => {
                    let clase =
                        ClaseDeDecorado::desde_texto(clase_texto).unwrap_or(ClaseDeDecorado::Parado);
                    mapa.decorado.push(ObjetoDeDecorado {
                        id_objeto: id,
                        nombre,
                        clase,
                        rectangulo: Rectangulo::nuevo(x, y, ancho, alto),
                        asset: propiedad_texto(objeto, "asset").unwrap_or_default(),
                        id_logico: propiedad_texto(objeto, "id"),
                        altura_en_pixeles: propiedad_numero(objeto, "altura"),
                        visible_cuando: propiedad_texto(objeto, "visibleCuando"),
                    });
                }
                "npcs" => {
                    let id_personaje = propiedad_texto(objeto, "id").unwrap_or_default();
                    let mira = propiedad_texto(objeto, "mira")
                        .as_deref()
                        .and_then(DireccionDeMirada::desde_texto)
                        .unwrap_or(DireccionDeMirada::Derecha);
                    mapa.npcs.push(NpcEnMapa {
                        id_objeto: id,
                        nombre,
                        id_personaje,
                        posicion: Punto2D::nuevo(x, y),
                        mira,
                        anima: propiedad_texto(objeto, "anima"),
                    });
                }
                "interaccion" => match clase_texto {
                    "inicioJugador" => {
                        let mira = propiedad_texto(objeto, "mira")
                            .as_deref()
                            .and_then(DireccionDeMirada::desde_texto)
                            .unwrap_or(DireccionDeMirada::Derecha);
                        mapa.inicio_jugador = Some(InicioDelJugador {
                            id_objeto: id,
                            nombre,
                            posicion: Punto2D::nuevo(x, y),
                            mira,
                            anima: propiedad_texto(objeto, "anima"),
                        });
                    }
                    "punto" => {
                        mapa.puntos.push(PuntoDeNavegacion {
                            id_objeto: id,
                            nombre,
                            posicion: Punto2D::nuevo(x, y),
                        });
                    }
                    "salida" => {
                        mapa.salida = Some(SalidaEnMapa {
                            id_objeto: id,
                            nombre,
                            forma: leer_forma_de_area(objeto, x, y, ancho, alto),
                        });
                    }
                    "zona" => {
                        mapa.zonas.push(ZonaEnMapa {
                            id_objeto: id,
                            nombre,
                            forma: leer_forma_de_area(objeto, x, y, ancho, alto),
                            grupo: propiedad_texto(objeto, "grupo"),
                            espera_en_segundos: propiedad_numero(objeto, "espera"),
                        });
                    }
                    _ => {}
                },
                "piso" => {
                    mapa.piso.push(AreaDePiso {
                        id_objeto: id,
                        nombre,
                        forma: leer_forma_de_area(objeto, x, y, ancho, alto),
                    });
                }
                _ => {}
            }
        }
    }

    if siguiente_id_objeto <= id_maximo {
        siguiente_id_objeto = id_maximo + 1;
    }
    mapa.siguiente_id_objeto = siguiente_id_objeto;
    Ok(mapa)
}

pub fn escribir_mapa_tmj(mapa: &MapaDelNivel) -> Result<String, String> {
    let mut capas: Vec<Value> = Vec::new();
    let mut id_capa: u32 = 1;

    if let Some(suelo) = &mapa.suelo {
        let mut props = Vec::new();
        if !suelo.asset.is_empty() {
            props.push(prop_texto("asset", &suelo.asset));
        }
        let mut capa = json!({
            "id": id_capa,
            "name": "suelo",
            "type": "imagelayer",
            "image": suelo.imagen,
            "opacity": 1,
            "visible": true,
            "x": 0, "offsetx": suelo.desplazamiento.x,
            "y": 0, "offsety": suelo.desplazamiento.y,
        });
        if !props.is_empty() {
            capa["properties"] = Value::Array(props);
        }
        capas.push(capa);
        id_capa += 1;
    }

    // Capa telones
    let objetos_telones: Vec<Value> = mapa
        .telones
        .iter()
        .map(|telon| {
            let props = vec![
                prop_texto("asset", &telon.asset),
                prop_numero("alto", telon.alto_en_pixeles),
            ];
            json!({
                "id": telon.id_objeto,
                "name": telon.nombre,
                "type": "telon",
                "x": telon.inicio.x,
                "y": telon.inicio.y,
                "width": 0,
                "height": 0,
                "rotation": 0,
                "visible": true,
                "polyline": [
                    { "x": 0, "y": 0 },
                    { "x": telon.fin.x - telon.inicio.x, "y": telon.fin.y - telon.inicio.y }
                ],
                "properties": props
            })
        })
        .collect();
    if !objetos_telones.is_empty() {
        capas.push(capa_de_objetos(id_capa, "telones", objetos_telones));
        id_capa += 1;
    }

    // Capa decorado
    let objetos_decorado: Vec<Value> = mapa
        .decorado
        .iter()
        .map(|obj| {
            let mut props = vec![prop_texto("asset", &obj.asset)];
            if let Some(id_logico) = &obj.id_logico {
                if !id_logico.trim().is_empty() {
                    props.push(prop_texto("id", id_logico));
                }
            }
            if let Some(altura) = obj.altura_en_pixeles {
                props.push(prop_numero("altura", altura));
            }
            if let Some(visible_cuando) = &obj.visible_cuando {
                if !visible_cuando.trim().is_empty() {
                    props.push(prop_texto("visibleCuando", visible_cuando));
                }
            }
            json!({
                "id": obj.id_objeto,
                "name": obj.nombre,
                "type": obj.clase.como_texto(),
                "x": obj.rectangulo.x,
                "y": obj.rectangulo.y,
                "width": obj.rectangulo.ancho,
                "height": obj.rectangulo.alto,
                "rotation": 0,
                "visible": true,
                "properties": props
            })
        })
        .collect();
    if !objetos_decorado.is_empty() {
        capas.push(capa_de_objetos(id_capa, "decorado", objetos_decorado));
        id_capa += 1;
    }

    // Capa npcs
    let objetos_npcs: Vec<Value> = mapa
        .npcs
        .iter()
        .map(|npc| {
            let mut props = vec![
                prop_texto("id", &npc.id_personaje),
                prop_texto("mira", npc.mira.como_texto()),
            ];
            if let Some(anima) = &npc.anima {
                if !anima.trim().is_empty() {
                    props.push(prop_texto("anima", anima));
                }
            }
            json!({
                "id": npc.id_objeto,
                "name": npc.nombre,
                "type": "npc",
                "x": npc.posicion.x,
                "y": npc.posicion.y,
                "width": 0,
                "height": 0,
                "rotation": 0,
                "visible": true,
                "point": true,
                "properties": props
            })
        })
        .collect();
    if !objetos_npcs.is_empty() {
        capas.push(capa_de_objetos(id_capa, "npcs", objetos_npcs));
        id_capa += 1;
    }

    // Capa interaccion
    let mut objetos_interaccion = Vec::new();
    if let Some(inicio) = &mapa.inicio_jugador {
        let mut props = vec![prop_texto("mira", inicio.mira.como_texto())];
        if let Some(anima) = &inicio.anima {
            if !anima.trim().is_empty() {
                props.push(prop_texto("anima", anima));
            }
        }
        objetos_interaccion.push(json!({
            "id": inicio.id_objeto,
            "name": inicio.nombre,
            "type": "inicioJugador",
            "x": inicio.posicion.x,
            "y": inicio.posicion.y,
            "width": 0,
            "height": 0,
            "rotation": 0,
            "visible": true,
            "point": true,
            "properties": props
        }));
    }
    for punto in &mapa.puntos {
        objetos_interaccion.push(json!({
            "id": punto.id_objeto,
            "name": punto.nombre,
            "type": "punto",
            "x": punto.posicion.x,
            "y": punto.posicion.y,
            "width": 0,
            "height": 0,
            "rotation": 0,
            "visible": true,
            "point": true
        }));
    }
    if let Some(salida) = &mapa.salida {
        objetos_interaccion.push(objeto_de_forma(
            salida.id_objeto,
            &salida.nombre,
            "salida",
            &salida.forma,
            Vec::new(),
        ));
    }
    for zona in &mapa.zonas {
        let mut props = Vec::new();
        if let Some(grupo) = &zona.grupo {
            if !grupo.trim().is_empty() {
                props.push(prop_texto("grupo", grupo));
            }
        }
        if let Some(espera) = zona.espera_en_segundos {
            props.push(prop_numero("espera", espera));
        }
        objetos_interaccion.push(objeto_de_forma(
            zona.id_objeto,
            &zona.nombre,
            "zona",
            &zona.forma,
            props,
        ));
    }
    if !objetos_interaccion.is_empty() {
        capas.push(capa_de_objetos(id_capa, "interaccion", objetos_interaccion));
        id_capa += 1;
    }

    // Capa piso (siempre se escribe)
    let objetos_piso: Vec<Value> = mapa
        .piso
        .iter()
        .map(|area| objeto_de_forma(area.id_objeto, &area.nombre, "piso", &area.forma, Vec::new()))
        .collect();
    capas.push(capa_de_objetos(id_capa, "piso", objetos_piso));
    id_capa += 1;

    let documento = json!({
        "compressionlevel": -1,
        "height": mapa.alto_en_cuadros,
        "infinite": false,
        "layers": capas,
        "nextlayerid": id_capa,
        "nextobjectid": mapa.siguiente_id_objeto,
        "orientation": "orthogonal",
        "renderorder": "right-down",
        "tiledversion": "1.11.0",
        "tileheight": mapa.tamano_de_cuadro_en_pixeles,
        "tilesets": [],
        "tilewidth": mapa.tamano_de_cuadro_en_pixeles,
        "type": "map",
        "version": "1.10",
        "width": mapa.ancho_en_cuadros
    });

    serde_json::to_string_pretty(&documento)
        .map_err(|e| format!("no se pudo serializar mapa.tmj: {e}"))
}

fn capa_de_objetos(id: u32, nombre: &str, objetos: Vec<Value>) -> Value {
    json!({
        "id": id,
        "name": nombre,
        "type": "objectgroup",
        "draworder": "index",
        "opacity": 1,
        "visible": true,
        "x": 0,
        "y": 0,
        "objects": objetos
    })
}

fn objeto_de_forma(
    id: u32,
    nombre: &str,
    tipo: &str,
    forma: &FormaDeArea,
    propiedades: Vec<Value>,
) -> Value {
    let mut objeto = Map::new();
    objeto.insert("id".to_string(), json!(id));
    objeto.insert("name".to_string(), json!(nombre));
    objeto.insert("type".to_string(), json!(tipo));
    objeto.insert("rotation".to_string(), json!(0));
    objeto.insert("visible".to_string(), json!(true));

    match forma {
        FormaDeArea::Rectangulo(rect) => {
            objeto.insert("x".to_string(), json!(rect.x));
            objeto.insert("y".to_string(), json!(rect.y));
            objeto.insert("width".to_string(), json!(rect.ancho));
            objeto.insert("height".to_string(), json!(rect.alto));
        }
        FormaDeArea::Poligono(vertices) => {
            let origen = vertices.first().copied().unwrap_or(Punto2D::nuevo(0.0, 0.0));
            objeto.insert("x".to_string(), json!(origen.x));
            objeto.insert("y".to_string(), json!(origen.y));
            objeto.insert("width".to_string(), json!(0));
            objeto.insert("height".to_string(), json!(0));
            let relativos: Vec<Value> = vertices
                .iter()
                .map(|p| json!({ "x": p.x - origen.x, "y": p.y - origen.y }))
                .collect();
            objeto.insert("polygon".to_string(), Value::Array(relativos));
        }
    }

    if !propiedades.is_empty() {
        objeto.insert("properties".to_string(), Value::Array(propiedades));
    }

    Value::Object(objeto)
}

fn leer_forma_de_area(objeto: &Value, x: f64, y: f64, ancho: f64, alto: f64) -> FormaDeArea {
    let vertices = leer_lista_de_puntos(objeto, "polygon", x, y);
    if vertices.len() >= 3 {
        FormaDeArea::Poligono(vertices)
    } else {
        FormaDeArea::Rectangulo(Rectangulo::nuevo(x, y, ancho, alto))
    }
}

fn leer_lista_de_puntos(objeto: &Value, clave: &str, origen_x: f64, origen_y: f64) -> Vec<Punto2D> {
    let Some(lista) = objeto.get(clave).and_then(Value::as_array) else {
        return Vec::new();
    };
    lista
        .iter()
        .map(|punto| {
            let dx = punto.get("x").and_then(Value::as_f64).unwrap_or(0.0);
            let dy = punto.get("y").and_then(Value::as_f64).unwrap_or(0.0);
            Punto2D::nuevo(origen_x + dx, origen_y + dy)
        })
        .collect()
}

fn propiedad_texto(elemento: &Value, nombre: &str) -> Option<String> {
    elemento
        .get("properties")
        .and_then(Value::as_array)?
        .iter()
        .find(|p| p.get("name").and_then(Value::as_str) == Some(nombre))
        .and_then(|p| p.get("value"))
        .and_then(Value::as_str)
        .map(ToString::to_string)
}

fn propiedad_numero(elemento: &Value, nombre: &str) -> Option<f64> {
    elemento
        .get("properties")
        .and_then(Value::as_array)?
        .iter()
        .find(|p| p.get("name").and_then(Value::as_str) == Some(nombre))
        .and_then(|p| p.get("value"))
        .and_then(Value::as_f64)
}

fn propiedad_bool(elemento: &Value, nombre: &str) -> Option<bool> {
    elemento
        .get("properties")
        .and_then(Value::as_array)?
        .iter()
        .find(|p| p.get("name").and_then(Value::as_str) == Some(nombre))
        .and_then(|p| p.get("value"))
        .and_then(Value::as_bool)
}

fn prop_texto(nombre: &str, valor: &str) -> Value {
    json!({
        "name": nombre,
        "type": "string",
        "value": valor
    })
}

fn prop_numero(nombre: &str, valor: f64) -> Value {
    if valor.fract() == 0.0 {
        json!({
            "name": nombre,
            "type": "int",
            "value": valor as i64
        })
    } else {
        json!({
            "name": nombre,
            "type": "float",
            "value": valor
        })
    }
}
