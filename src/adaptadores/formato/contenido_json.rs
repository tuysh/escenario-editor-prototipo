//! Lector y escritor de `contenido.json` compatible con escenario-engine 3.0.

use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

use crate::adaptadores::formato::valor_json::{desde_json, hacia_json};
use crate::dominio::contenido::{
    AjusteDeVoz, AlVolverDeMinijuego, CamaraDeMundo, Cinematica, ConfiguracionDeJugador,
    ConfiguracionDeMundo, ContenidoDelNivel, EstadoDelNivel, EstiloDeFranjas, FlechaDeSalida,
    Idioma, InteractivoDeContenido, MetaDelNivel, NpcDeContenido, Personaje, PlanoDeCamara,
    RamaDeDialogo, SalidaDelNivel, SenalDePendiente, SonidosDeMundo,
};
use crate::dominio::valor::Valor;

pub fn leer_contenido_json(texto: &str) -> Result<ContenidoDelNivel, String> {
    let raiz: Value =
        serde_json::from_str(texto).map_err(|e| format!("contenido.json inválido: {e}"))?;

    let meta_val = raiz
        .get("meta")
        .ok_or_else(|| "contenido.json: falta la sección obligatoria `meta`".to_string())?;

    let id = meta_val
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let titulo = meta_val
        .get("titulo")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    let mut personajes = BTreeMap::new();
    if let Some(mapa_personajes) = meta_val.get("personajes").and_then(Value::as_object) {
        for (clave, val) in mapa_personajes {
            let idioma = val
                .get("idioma")
                .and_then(Value::as_str)
                .and_then(Idioma::desde_texto)
                .unwrap_or(Idioma::Es);
            let sprite = val
                .get("sprite")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let voz = val.get("voz").and_then(Value::as_object).map(|v| AjusteDeVoz {
                tono: v.get("tono").and_then(Value::as_f64),
                velocidad: v.get("velocidad").and_then(Value::as_f64),
            });
            personajes.insert(
                clave.clone(),
                Personaje {
                    idioma,
                    sprite,
                    voz,
                },
            );
        }
    }

    let jugador = raiz.get("jugador").and_then(Value::as_object).map(|j| {
        ConfiguracionDeJugador {
            personaje: j
                .get("personaje")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            velocidad_en_metros_por_segundo: j.get("velocidad").and_then(Value::as_f64),
            acompanante: j
                .get("acompanante")
                .and_then(Value::as_str)
                .map(ToString::to_string),
            distancia_del_acompanante_en_metros: j
                .get("distanciaDelAcompanante")
                .and_then(Value::as_f64),
        }
    });

    let mundo = raiz.get("mundo").and_then(Value::as_object).map(|m| {
        let camara = m.get("camara").and_then(Value::as_object).map(|c| CamaraDeMundo {
            distancia_en_metros: c.get("distancia").and_then(Value::as_f64),
            altura_en_metros: c.get("altura").and_then(Value::as_f64),
            giro_en_grados: c.get("giro").and_then(Value::as_f64),
        });
        let sonidos = m
            .get("sonidos")
            .and_then(Value::as_object)
            .map(|s| SonidosDeMundo {
                musica: s.get("musica").and_then(Value::as_str).map(ToString::to_string),
            });
        let mut planos = BTreeMap::new();
        if let Some(mapa_planos) = m.get("planos").and_then(Value::as_object) {
            for (nombre, p) in mapa_planos {
                planos.insert(
                    nombre.clone(),
                    PlanoDeCamara {
                        mira: p
                            .get("mira")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                        distancia_en_metros: p.get("distancia").and_then(Value::as_f64),
                        altura_en_metros: p.get("altura").and_then(Value::as_f64),
                        giro_en_grados: p.get("giro").and_then(Value::as_f64),
                    },
                );
            }
        }
        ConfiguracionDeMundo {
            pixeles_por_metro: m.get("pixelesPorMetro").and_then(Value::as_f64),
            camara,
            fondo: m.get("fondo").and_then(Value::as_str).map(ToString::to_string),
            sonidos,
            planos,
            franjas: m
                .get("franjas")
                .and_then(Value::as_str)
                .and_then(EstiloDeFranjas::desde_texto),
        }
    });

    let estado = raiz.get("estado").and_then(Value::as_object).map(|e| {
        let mut lista = BTreeMap::new();
        if let Some(mapa_lista) = e.get("lista").and_then(Value::as_object) {
            for (k, v) in mapa_lista {
                if let Some(texto) = v.as_str() {
                    lista.insert(k.clone(), texto.to_string());
                }
            }
        }
        EstadoDelNivel {
            objetivos: leer_lista_textos(e.get("objetivos")),
            variables: leer_lista_textos(e.get("variables")),
            compartidas: leer_lista_textos(e.get("compartidas")),
            lista,
            dinero: e.get("dinero").and_then(Value::as_f64),
        }
    });

    let mut secuencias = BTreeMap::new();
    if let Some(mapa_sec) = raiz.get("secuencias").and_then(Value::as_object) {
        for (clave, val) in mapa_sec {
            secuencias.insert(clave.clone(), leer_lista_valores(val));
        }
    }

    let mut npcs = BTreeMap::new();
    if let Some(mapa_npcs) = raiz.get("npcs").and_then(Value::as_object) {
        for (clave, val) in mapa_npcs {
            npcs.insert(clave.clone(), leer_npc(val));
        }
    }

    let mut interactivos = BTreeMap::new();
    if let Some(mapa_inter) = raiz.get("interactivos").and_then(Value::as_object) {
        for (clave, val) in mapa_inter {
            let base = leer_npc(val);
            interactivos.insert(
                clave.clone(),
                InteractivoDeContenido {
                    senal: base.senal,
                    dialogo: base.dialogo,
                    al_volver: base.al_volver,
                },
            );
        }
    }

    let mut comentarios = BTreeMap::new();
    if let Some(mapa_com) = raiz.get("comentarios").and_then(Value::as_object) {
        for (clave, val) in mapa_com {
            comentarios.insert(clave.clone(), leer_lista_valores(val));
        }
    }

    let mut cinematicas = BTreeMap::new();
    if let Some(mapa_cines) = raiz.get("cinematicas").and_then(Value::as_object) {
        for (clave, val) in mapa_cines {
            let inicia = val
                .get("inicia")
                .map(desde_json)
                .unwrap_or(Valor::Texto("manual".to_string()));
            let cuando = val.get("cuando").map(desde_json);
            let saltable = val.get("saltable").and_then(Value::as_bool);
            let pasos = val.get("pasos").map(leer_lista_valores);
            let codigo = val
                .get("codigo")
                .and_then(Value::as_str)
                .map(ToString::to_string);
            cinematicas.insert(
                clave.clone(),
                Cinematica {
                    inicia,
                    cuando,
                    saltable,
                    pasos,
                    codigo,
                },
            );
        }
    }

    let salida = raiz.get("salida").and_then(Value::as_object).map(|s| {
        let flecha = s.get("flecha").and_then(Value::as_object).map(|f| FlechaDeSalida {
            visible_cuando: f.get("visibleCuando").map(desde_json),
            texto: f.get("texto").and_then(Value::as_str).map(ToString::to_string),
        });
        SalidaDelNivel {
            destino: s
                .get("destino")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            requiere: s.get("requiere").map(desde_json),
            si_bloqueada: s.get("siBloqueada").map(desde_json),
            flecha,
        }
    });

    Ok(ContenidoDelNivel {
        meta: MetaDelNivel {
            id,
            titulo,
            personajes,
        },
        jugador,
        mundo,
        estado,
        secuencias,
        npcs,
        interactivos,
        comentarios,
        cinematicas,
        salida,
    })
}

pub fn escribir_contenido_json(contenido: &ContenidoDelNivel) -> Result<String, String> {
    let mut raiz = Map::new();

    let mut personajes_json = Map::new();
    for (id, p) in &contenido.meta.personajes {
        let mut obj = Map::new();
        obj.insert("idioma".to_string(), json!(p.idioma.como_texto()));
        obj.insert("sprite".to_string(), json!(p.sprite));
        if let Some(voz) = &p.voz {
            let mut voz_obj = Map::new();
            if let Some(tono) = voz.tono {
                voz_obj.insert("tono".to_string(), json!(tono));
            }
            if let Some(vel) = voz.velocidad {
                voz_obj.insert("velocidad".to_string(), json!(vel));
            }
            if !voz_obj.is_empty() {
                obj.insert("voz".to_string(), Value::Object(voz_obj));
            }
        }
        personajes_json.insert(id.clone(), Value::Object(obj));
    }

    let mut meta_obj = Map::new();
    meta_obj.insert("id".to_string(), json!(contenido.meta.id));
    if !contenido.meta.titulo.is_empty() {
        meta_obj.insert("titulo".to_string(), json!(contenido.meta.titulo));
    }
    meta_obj.insert("personajes".to_string(), Value::Object(personajes_json));
    raiz.insert("meta".to_string(), Value::Object(meta_obj));

    if let Some(jugador) = &contenido.jugador {
        let mut obj = Map::new();
        obj.insert("personaje".to_string(), json!(jugador.personaje));
        if let Some(vel) = jugador.velocidad_en_metros_por_segundo {
            obj.insert("velocidad".to_string(), json!(vel));
        }
        if let Some(acomp) = &jugador.acompanante {
            if !acomp.trim().is_empty() {
                obj.insert("acompanante".to_string(), json!(acomp));
            }
        }
        if let Some(dist) = jugador.distancia_del_acompanante_en_metros {
            obj.insert("distanciaDelAcompanante".to_string(), json!(dist));
        }
        raiz.insert("jugador".to_string(), Value::Object(obj));
    }

    if let Some(mundo) = &contenido.mundo {
        let mut obj = Map::new();
        if let Some(ppm) = mundo.pixeles_por_metro {
            obj.insert("pixelesPorMetro".to_string(), json!(ppm));
        }
        if let Some(camara) = &mundo.camara {
            let mut cam = Map::new();
            if let Some(d) = camara.distancia_en_metros {
                cam.insert("distancia".to_string(), json!(d));
            }
            if let Some(a) = camara.altura_en_metros {
                cam.insert("altura".to_string(), json!(a));
            }
            if let Some(g) = camara.giro_en_grados {
                cam.insert("giro".to_string(), json!(g));
            }
            if !cam.is_empty() {
                obj.insert("camara".to_string(), Value::Object(cam));
            }
        }
        if let Some(fondo) = &mundo.fondo {
            if !fondo.trim().is_empty() {
                obj.insert("fondo".to_string(), json!(fondo));
            }
        }
        if let Some(sonidos) = &mundo.sonidos {
            if let Some(musica) = &sonidos.musica {
                if !musica.trim().is_empty() {
                    obj.insert("sonidos".to_string(), json!({ "musica": musica }));
                }
            }
        }
        if !mundo.planos.is_empty() {
            let mut planos_json = Map::new();
            for (nombre, plano) in &mundo.planos {
                let mut p_obj = Map::new();
                p_obj.insert("mira".to_string(), json!(plano.mira));
                if let Some(d) = plano.distancia_en_metros {
                    p_obj.insert("distancia".to_string(), json!(d));
                }
                if let Some(a) = plano.altura_en_metros {
                    p_obj.insert("altura".to_string(), json!(a));
                }
                if let Some(g) = plano.giro_en_grados {
                    p_obj.insert("giro".to_string(), json!(g));
                }
                planos_json.insert(nombre.clone(), Value::Object(p_obj));
            }
            obj.insert("planos".to_string(), Value::Object(planos_json));
        }
        if let Some(franjas) = mundo.franjas {
            obj.insert("franjas".to_string(), json!(franjas.como_texto()));
        }
        if !obj.is_empty() {
            raiz.insert("mundo".to_string(), Value::Object(obj));
        }
    }

    if let Some(estado) = &contenido.estado {
        let mut obj = Map::new();
        if !estado.objetivos.is_empty() {
            obj.insert("objetivos".to_string(), json!(estado.objetivos));
        }
        if !estado.variables.is_empty() {
            obj.insert("variables".to_string(), json!(estado.variables));
        }
        if !estado.compartidas.is_empty() {
            obj.insert("compartidas".to_string(), json!(estado.compartidas));
        }
        if !estado.lista.is_empty() {
            obj.insert("lista".to_string(), json!(estado.lista));
        }
        if let Some(dinero) = estado.dinero {
            obj.insert("dinero".to_string(), json!(dinero));
        }
        if !obj.is_empty() {
            raiz.insert("estado".to_string(), Value::Object(obj));
        }
    }

    if !contenido.secuencias.is_empty() {
        let mut sec_json = Map::new();
        for (clave, pasos) in &contenido.secuencias {
            sec_json.insert(
                clave.clone(),
                Value::Array(pasos.iter().map(hacia_json).collect()),
            );
        }
        raiz.insert("secuencias".to_string(), Value::Object(sec_json));
    }

    if !contenido.npcs.is_empty() {
        let mut npcs_json = Map::new();
        for (clave, npc) in &contenido.npcs {
            npcs_json.insert(clave.clone(), escribir_npc(npc));
        }
        raiz.insert("npcs".to_string(), Value::Object(npcs_json));
    }

    if !contenido.interactivos.is_empty() {
        let mut inter_json = Map::new();
        for (clave, inter) in &contenido.interactivos {
            let como_npc = NpcDeContenido {
                senal: inter.senal.clone(),
                dialogo: inter.dialogo.clone(),
                al_volver: inter.al_volver.clone(),
            };
            inter_json.insert(clave.clone(), escribir_npc(&como_npc));
        }
        raiz.insert("interactivos".to_string(), Value::Object(inter_json));
    }

    if !contenido.comentarios.is_empty() {
        let mut com_json = Map::new();
        for (clave, lineas) in &contenido.comentarios {
            com_json.insert(
                clave.clone(),
                Value::Array(lineas.iter().map(hacia_json).collect()),
            );
        }
        raiz.insert("comentarios".to_string(), Value::Object(com_json));
    }

    if !contenido.cinematicas.is_empty() {
        let mut cines_json = Map::new();
        for (clave, cine) in &contenido.cinematicas {
            let mut obj = Map::new();
            obj.insert("inicia".to_string(), hacia_json(&cine.inicia));
            if let Some(cuando) = &cine.cuando {
                obj.insert("cuando".to_string(), hacia_json(cuando));
            }
            if let Some(saltable) = cine.saltable {
                obj.insert("saltable".to_string(), json!(saltable));
            }
            if let Some(pasos) = &cine.pasos {
                obj.insert(
                    "pasos".to_string(),
                    Value::Array(pasos.iter().map(hacia_json).collect()),
                );
            }
            if let Some(codigo) = &cine.codigo {
                obj.insert("codigo".to_string(), json!(codigo));
            }
            cines_json.insert(clave.clone(), Value::Object(obj));
        }
        raiz.insert("cinematicas".to_string(), Value::Object(cines_json));
    }

    if let Some(salida) = &contenido.salida {
        let mut obj = Map::new();
        obj.insert("destino".to_string(), json!(salida.destino));
        if let Some(req) = &salida.requiere {
            obj.insert("requiere".to_string(), hacia_json(req));
        }
        if let Some(bloq) = &salida.si_bloqueada {
            obj.insert("siBloqueada".to_string(), hacia_json(bloq));
        }
        if let Some(flecha) = &salida.flecha {
            let mut f_obj = Map::new();
            if let Some(vc) = &flecha.visible_cuando {
                f_obj.insert("visibleCuando".to_string(), hacia_json(vc));
            }
            if let Some(texto) = &flecha.texto {
                f_obj.insert("texto".to_string(), json!(texto));
            }
            obj.insert("flecha".to_string(), Value::Object(f_obj));
        }
        raiz.insert("salida".to_string(), Value::Object(obj));
    }

    serde_json::to_string_pretty(&Value::Object(raiz))
        .map_err(|e| format!("no se pudo serializar contenido.json: {e}"))
}

fn leer_npc(val: &Value) -> NpcDeContenido {
    let senal = val
        .get("senal")
        .and_then(Value::as_object)
        .map(|s| SenalDePendiente {
            visible_cuando: s.get("visibleCuando").map(desde_json),
        });

    let mut dialogo = Vec::new();
    if let Some(ramas) = val.get("dialogo").and_then(Value::as_array) {
        for rama in ramas {
            let cuando = rama.get("cuando").map(desde_json);
            let dice = rama
                .get("dice")
                .map(leer_lista_valores)
                .unwrap_or_default();
            dialogo.push(RamaDeDialogo { cuando, dice });
        }
    }

    let al_volver = val
        .get("alVolver")
        .and_then(Value::as_object)
        .map(|av| AlVolverDeMinijuego {
            si_logrado: av.get("siLogrado").map(desde_json),
            si_no: av.get("siNo").map(desde_json),
        });

    NpcDeContenido {
        senal,
        dialogo,
        al_volver,
    }
}

fn escribir_npc(npc: &NpcDeContenido) -> Value {
    let mut obj = Map::new();
    if let Some(senal) = &npc.senal {
        let mut s_obj = Map::new();
        if let Some(vc) = &senal.visible_cuando {
            s_obj.insert("visibleCuando".to_string(), hacia_json(vc));
        }
        obj.insert("senal".to_string(), Value::Object(s_obj));
    }
    let ramas: Vec<Value> = npc
        .dialogo
        .iter()
        .map(|rama| {
            let mut r_obj = Map::new();
            if let Some(cuando) = &rama.cuando {
                r_obj.insert("cuando".to_string(), hacia_json(cuando));
            }
            r_obj.insert(
                "dice".to_string(),
                Value::Array(rama.dice.iter().map(hacia_json).collect()),
            );
            Value::Object(r_obj)
        })
        .collect();
    obj.insert("dialogo".to_string(), Value::Array(ramas));

    if let Some(al_volver) = &npc.al_volver {
        let mut av = Map::new();
        if let Some(si_logrado) = &al_volver.si_logrado {
            av.insert("siLogrado".to_string(), hacia_json(si_logrado));
        }
        if let Some(si_no) = &al_volver.si_no {
            av.insert("siNo".to_string(), hacia_json(si_no));
        }
        if !av.is_empty() {
            obj.insert("alVolver".to_string(), Value::Object(av));
        }
    }
    Value::Object(obj)
}

fn leer_lista_textos(valor: Option<&Value>) -> Vec<String> {
    valor
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(ToString::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn leer_lista_valores(valor: &Value) -> Vec<Valor> {
    valor
        .as_array()
        .map(|items| items.iter().map(desde_json).collect())
        .unwrap_or_default()
}
