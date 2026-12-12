//! Validador puro en Rust de niveles de escenario-engine 3.0.
//!
//! Comprueba el mapa, el contenido, el manifiesto de assets, las referencias cruzadas y
//! los principios de Pardalis, sin necesitar navegador ni Bun.

use std::collections::BTreeSet;

use crate::dominio::assets::ManifiestoDeAssets;
use crate::dominio::contenido::{ContenidoDelNivel, RamaDeDialogo};
use crate::dominio::mapa::{ClaseDeDecorado, MapaDelNivel};
use crate::dominio::valor::Valor;

/// Gravedad de un hallazgo de validación.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severidad {
    Error,
    Advertencia,
}

/// Problema detectado con su ubicación exacta y mensaje en español.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProblemaDeValidacion {
    pub severidad: Severidad,
    pub ubicacion: String,
    pub mensaje: String,
}

impl ProblemaDeValidacion {
    pub fn formatear(&self) -> String {
        let simbolo = match self.severidad {
            Severidad::Error => "✗",
            Severidad::Advertencia => "⚠",
        };
        format!("{simbolo} {}: {}", self.ubicacion, self.mensaje)
    }
}

/// Resultado completo de validar un nivel.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResultadoDeValidacion {
    pub problemas: Vec<ProblemaDeValidacion>,
}

impl ResultadoDeValidacion {
    pub fn errores(&self) -> impl Iterator<Item = &ProblemaDeValidacion> {
        self.problemas
            .iter()
            .filter(|p| p.severidad == Severidad::Error)
    }

    pub fn advertencias(&self) -> impl Iterator<Item = &ProblemaDeValidacion> {
        self.problemas
            .iter()
            .filter(|p| p.severidad == Severidad::Advertencia)
    }

    pub fn tiene_errores(&self) -> bool {
        self.errores().next().is_some()
    }

    pub fn agregar_error(&mut self, ubicacion: impl Into<String>, mensaje: impl Into<String>) {
        self.problemas.push(ProblemaDeValidacion {
            severidad: Severidad::Error,
            ubicacion: ubicacion.into(),
            mensaje: mensaje.into(),
        });
    }

    pub fn agregar_advertencia(&mut self, ubicacion: impl Into<String>, mensaje: impl Into<String>) {
        self.problemas.push(ProblemaDeValidacion {
            severidad: Severidad::Advertencia,
            ubicacion: ubicacion.into(),
            mensaje: mensaje.into(),
        });
    }
}

/// Valida un nivel completo comparando mapa, contenido, assets y minijuegos registrados.
pub fn validar_nivel_completo(
    mapa: &MapaDelNivel,
    contenido: &ContenidoDelNivel,
    assets: &ManifiestoDeAssets,
    minijuegos_registrados: &[String],
) -> ResultadoDeValidacion {
    let mut resultado = ResultadoDeValidacion::default();

    validar_piso_e_inicio(mapa, contenido, &mut resultado);
    validar_personajes_y_jugador(mapa, contenido, assets, &mut resultado);
    validar_escenografia_del_mapa(mapa, contenido, assets, &mut resultado);
    validar_planos_y_mundo(mapa, contenido, assets, &mut resultado);
    validar_zonas_y_salida(mapa, contenido, &mut resultado);
    validar_dialogos_y_pasos(mapa, contenido, assets, minijuegos_registrados, &mut resultado);

    resultado
}

fn validar_piso_e_inicio(
    mapa: &MapaDelNivel,
    contenido: &ContenidoDelNivel,
    resultado: &mut ResultadoDeValidacion,
) {
    if mapa.piso.is_empty() {
        resultado.agregar_error(
            "mapa.piso",
            "la capa `piso` es obligatoria y debe tener al menos un área caminable",
        );
    }

    if let Some(jugador) = &contenido.jugador {
        match &mapa.inicio_jugador {
            None => resultado.agregar_error(
                "mapa.interaccion",
                format!(
                    "el nivel define `jugador.personaje` (\"{}\"), pero falta un objeto `inicioJugador` en el mapa",
                    jugador.personaje
                ),
            ),
            Some(inicio) => {
                if !mapa.piso.is_empty() && !mapa.punto_esta_en_piso(inicio.posicion) {
                    resultado.agregar_error(
                        format!("mapa: objeto #{} \"{}\"", inicio.id_objeto, inicio.nombre),
                        "el punto `inicioJugador` está fuera del área caminable de `piso`",
                    );
                }
            }
        }
    }
}

fn validar_personajes_y_jugador(
    mapa: &MapaDelNivel,
    contenido: &ContenidoDelNivel,
    assets: &ManifiestoDeAssets,
    resultado: &mut ResultadoDeValidacion,
) {
    if contenido.meta.id.trim().is_empty() {
        resultado.agregar_error("meta.id", "el identificador del nivel no puede estar vacío");
    }

    for (id, personaje) in &contenido.meta.personajes {
        revisar_clave_visual(
            &format!("meta.personajes.{id}.sprite"),
            &personaje.sprite,
            assets,
            resultado,
        );
        if let Some(voz) = &personaje.voz {
            if let Some(tono) = voz.tono {
                if !(0.5..=2.0).contains(&tono) {
                    resultado.agregar_error(
                        format!("meta.personajes.{id}.voz.tono"),
                        "el tono debe estar entre 0.5 y 2.0",
                    );
                }
            }
            if let Some(velocidad) = voz.velocidad {
                if !(0.5..=2.0).contains(&velocidad) {
                    resultado.agregar_error(
                        format!("meta.personajes.{id}.voz.velocidad"),
                        "la velocidad de voz debe estar entre 0.5 y 2.0",
                    );
                }
            }
        }
    }

    if let Some(jugador) = &contenido.jugador {
        if !contenido.meta.personajes.contains_key(&jugador.personaje) {
            resultado.agregar_error(
                "jugador.personaje",
                format!(
                    "el personaje \"{}\" no existe en meta.personajes",
                    jugador.personaje
                ),
            );
        }
        if let Some(acompanante) = &jugador.acompanante {
            if !contenido.meta.personajes.contains_key(acompanante) {
                resultado.agregar_error(
                    "jugador.acompanante",
                    format!(
                        "el acompañante \"{}\" no existe en meta.personajes",
                        acompanante
                    ),
                );
            }
        }
    }

    for npc in &mapa.npcs {
        if !contenido.meta.personajes.contains_key(&npc.id_personaje) {
            resultado.agregar_error(
                format!("mapa: objeto #{} \"{}\" (npc)", npc.id_objeto, npc.nombre),
                format!(
                    "tiene id \"{}\", que no existe en meta.personajes",
                    npc.id_personaje
                ),
            );
        }
        if let Some(anima) = &npc.anima {
            revisar_clave_visual(
                &format!("mapa: objeto #{} \"{}\" (anima)", npc.id_objeto, npc.nombre),
                anima,
                assets,
                resultado,
            );
        }
    }
}

fn validar_escenografia_del_mapa(
    mapa: &MapaDelNivel,
    contenido: &ContenidoDelNivel,
    assets: &ManifiestoDeAssets,
    resultado: &mut ResultadoDeValidacion,
) {
    if let Some(suelo) = &mapa.suelo {
        if !suelo.asset.trim().is_empty() {
            revisar_clave_visual("mapa.suelo.asset", &suelo.asset, assets, resultado);
        }
    }

    for telon in &mapa.telones {
        revisar_clave_visual(
            &format!("mapa: telón #{} \"{}\"", telon.id_objeto, telon.nombre),
            &telon.asset,
            assets,
            resultado,
        );
        if telon.alto_en_pixeles <= 0.0 {
            resultado.agregar_error(
                format!("mapa: telón #{} \"{}\"", telon.id_objeto, telon.nombre),
                "la propiedad `alto` debe ser mayor que 0",
            );
        }
    }

    let mut ids_decorado = BTreeSet::new();
    for objeto in &mapa.decorado {
        revisar_clave_visual(
            &format!("mapa: decorado #{} \"{}\"", objeto.id_objeto, objeto.nombre),
            &objeto.asset,
            assets,
            resultado,
        );
        if objeto.clase == ClaseDeDecorado::Parado && objeto.visible_cuando.is_some() {
            resultado.agregar_advertencia(
                format!("mapa: decorado #{} \"{}\"", objeto.id_objeto, objeto.nombre),
                "un objeto `parado` con `visibleCuando` seguirá bloqueando el paso aunque esté oculto; usa `plano` o `colgado`",
            );
        }
        if let Some(id_logico) = &objeto.id_logico {
            if !id_logico.trim().is_empty() {
                ids_decorado.insert(id_logico.clone());
            }
        }
    }

    for id_interactivo in contenido.interactivos.keys() {
        if !ids_decorado.contains(id_interactivo) {
            resultado.agregar_error(
                format!("interactivos.{id_interactivo}"),
                format!(
                    "no existe ningún objeto en `mapa.decorado` con propiedad id \"{id_interactivo}\""
                ),
            );
        }
    }

    // Revisar nombres repetidos en `puntos`.
    let mut nombres_puntos = BTreeSet::new();
    for punto in &mapa.puntos {
        if punto.nombre.trim().is_empty() {
            resultado.agregar_error(
                format!("mapa: punto #{}", punto.id_objeto),
                "todo objeto de clase `punto` debe tener un nombre",
            );
        } else if !nombres_puntos.insert(punto.nombre.clone()) {
            resultado.agregar_error(
                format!("mapa: punto #{} \"{}\"", punto.id_objeto, punto.nombre),
                format!("el nombre de punto \"{}\" está repetido", punto.nombre),
            );
        }
    }
}

fn validar_planos_y_mundo(
    mapa: &MapaDelNivel,
    contenido: &ContenidoDelNivel,
    assets: &ManifiestoDeAssets,
    resultado: &mut ResultadoDeValidacion,
) {
    let Some(mundo) = &contenido.mundo else {
        return;
    };

    if let Some(fondo) = &mundo.fondo {
        if !es_color_hex_valido(fondo) {
            resultado.agregar_error(
                "mundo.fondo",
                format!("el color \"{fondo}\" debe tener el formato #rrggbb"),
            );
        }
    }

    if let Some(sonidos) = &mundo.sonidos {
        if let Some(musica) = &sonidos.musica {
            if !musica.trim().is_empty() {
                match assets.entradas.get(musica) {
                    None => resultado.agregar_advertencia(
                        "mundo.sonidos.musica",
                        format!("no existe la música \"{musica}\" en los assets; el nivel se jugará sin música"),
                    ),
                    Some(entrada) if !entrada.es_audio() => resultado.agregar_error(
                        "mundo.sonidos.musica",
                        format!("el asset \"{musica}\" no es de tipo audio"),
                    ),
                    _ => {}
                }
            }
        }
    }

    let nombres_puntos: BTreeSet<&str> = mapa.puntos.iter().map(|p| p.nombre.as_str()).collect();
    let ids_decorado: BTreeSet<&str> = mapa
        .decorado
        .iter()
        .filter_map(|o| o.id_logico.as_deref())
        .collect();

    for (nombre_plano, plano) in &mundo.planos {
        let es_personaje = contenido.meta.personajes.contains_key(&plano.mira);
        let es_punto = nombres_puntos.contains(plano.mira.as_str());
        let es_decorado = ids_decorado.contains(plano.mira.as_str());
        if !es_personaje && !es_punto && !es_decorado {
            resultado.agregar_error(
                format!("mundo.planos.{nombre_plano}.mira"),
                format!(
                    "\"{}\" no es un personaje, ni un punto del mapa, ni un objeto del decorado con id",
                    plano.mira
                ),
            );
        }
    }
}

fn validar_zonas_y_salida(
    mapa: &MapaDelNivel,
    contenido: &ContenidoDelNivel,
    resultado: &mut ResultadoDeValidacion,
) {
    for zona in &mapa.zonas {
        if let Some(grupo) = &zona.grupo {
            if !grupo.trim().is_empty() && !contenido.comentarios.contains_key(grupo) {
                resultado.agregar_error(
                    format!("mapa: zona #{} \"{}\"", zona.id_objeto, zona.nombre),
                    format!("el grupo \"{grupo}\" no existe en `comentarios` del contenido"),
                );
            }
        }
    }

    if let Some(salida) = &contenido.salida {
        if mapa.salida.is_none() {
            resultado.agregar_error(
                "salida",
                "el contenido define `salida`, pero falta un objeto de clase `salida` en el mapa",
            );
        }
        if let Some(Valor::Texto(nombre_secuencia)) = &salida.si_bloqueada {
            if !contenido.secuencias.contains_key(nombre_secuencia) {
                resultado.agregar_error(
                    "salida.siBloqueada",
                    format!(
                        "secuencia \"{nombre_secuencia}\" usada en salida.siBloqueada pero no existe en \"secuencias\""
                    ),
                );
            }
        }
    }
}

fn validar_dialogos_y_pasos(
    mapa: &MapaDelNivel,
    contenido: &ContenidoDelNivel,
    assets: &ManifiestoDeAssets,
    minijuegos_registrados: &[String],
    resultado: &mut ResultadoDeValidacion,
) {
    let puntos_mapa: BTreeSet<&str> = mapa.puntos.iter().map(|p| p.nombre.as_str()).collect();
    let planos_mundo: BTreeSet<&str> = contenido
        .mundo
        .as_ref()
        .map(|m| m.planos.keys().map(String::as_str).collect())
        .unwrap_or_default();
    let registrados: BTreeSet<&str> = minijuegos_registrados.iter().map(String::as_str).collect();

    for (nombre_secuencia, pasos) in &contenido.secuencias {
        validar_lista_de_pasos(
            &format!("secuencias.{nombre_secuencia}"),
            pasos,
            false,
            contenido,
            assets,
            &puntos_mapa,
            &planos_mundo,
            &registrados,
            resultado,
        );
    }

    for (id_npc, npc) in &contenido.npcs {
        validar_ramas_de_dialogo(
            &format!("npcs.{id_npc}.dialogo"),
            &npc.dialogo,
            contenido,
            assets,
            &puntos_mapa,
            &planos_mundo,
            &registrados,
            resultado,
        );
        if let Some(al_volver) = &npc.al_volver {
            validar_bloque_o_secuencia(
                &format!("npcs.{id_npc}.alVolver.siLogrado"),
                al_volver.si_logrado.as_ref(),
                contenido,
                assets,
                &puntos_mapa,
                &planos_mundo,
                &registrados,
                resultado,
            );
            validar_bloque_o_secuencia(
                &format!("npcs.{id_npc}.alVolver.siNo"),
                al_volver.si_no.as_ref(),
                contenido,
                assets,
                &puntos_mapa,
                &planos_mundo,
                &registrados,
                resultado,
            );
        }
    }

    for (id_inter, interactivo) in &contenido.interactivos {
        validar_ramas_de_dialogo(
            &format!("interactivos.{id_inter}.dialogo"),
            &interactivo.dialogo,
            contenido,
            assets,
            &puntos_mapa,
            &planos_mundo,
            &registrados,
            resultado,
        );
    }

    for (id_cine, cinematica) in &contenido.cinematicas {
        if let Some(pasos) = &cinematica.pasos {
            validar_lista_de_pasos(
                &format!("cinematicas.{id_cine}.pasos"),
                pasos,
                true,
                contenido,
                assets,
                &puntos_mapa,
                &planos_mundo,
                &registrados,
                resultado,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn validar_ramas_de_dialogo(
    ruta_base: &str,
    ramas: &[RamaDeDialogo],
    contenido: &ContenidoDelNivel,
    assets: &ManifiestoDeAssets,
    puntos_mapa: &BTreeSet<&str>,
    planos_mundo: &BTreeSet<&str>,
    registrados: &BTreeSet<&str>,
    resultado: &mut ResultadoDeValidacion,
) {
    for (indice, rama) in ramas.iter().enumerate() {
        if rama.cuando.is_none() && indice + 1 < ramas.len() {
            resultado.agregar_advertencia(
                format!("{ruta_base}[{indice}]"),
                "una rama sin `cuando` siempre se cumple; las ramas posteriores son inalcanzables",
            );
        }
        validar_lista_de_pasos(
            &format!("{ruta_base}[{indice}].dice"),
            &rama.dice,
            false,
            contenido,
            assets,
            puntos_mapa,
            planos_mundo,
            registrados,
            resultado,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn validar_bloque_o_secuencia(
    ruta: &str,
    valor: Option<&Valor>,
    contenido: &ContenidoDelNivel,
    assets: &ManifiestoDeAssets,
    puntos_mapa: &BTreeSet<&str>,
    planos_mundo: &BTreeSet<&str>,
    registrados: &BTreeSet<&str>,
    resultado: &mut ResultadoDeValidacion,
) {
    match valor {
        Some(Valor::Texto(nombre_secuencia)) => {
            if !contenido.secuencias.contains_key(nombre_secuencia) {
                resultado.agregar_error(
                    ruta,
                    format!(
                        "secuencia \"{nombre_secuencia}\" usada en {ruta} pero no existe en \"secuencias\""
                    ),
                );
            }
        }
        Some(Valor::Lista(pasos)) => validar_lista_de_pasos(
            ruta,
            pasos,
            false,
            contenido,
            assets,
            puntos_mapa,
            planos_mundo,
            registrados,
            resultado,
        ),
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn validar_lista_de_pasos(
    ruta_base: &str,
    pasos: &[Valor],
    es_cinematica: bool,
    contenido: &ContenidoDelNivel,
    assets: &ManifiestoDeAssets,
    puntos_mapa: &BTreeSet<&str>,
    planos_mundo: &BTreeSet<&str>,
    registrados: &BTreeSet<&str>,
    resultado: &mut ResultadoDeValidacion,
) {
    for (indice, paso) in pasos.iter().enumerate() {
        let ruta = format!("{ruta_base}[{indice}]");
        let Some(objeto) = paso.como_objeto() else {
            continue;
        };

        if let Some(hablante) = objeto.get("dice").and_then(Valor::como_texto) {
            if !contenido.meta.personajes.contains_key(hablante) {
                resultado.agregar_error(
                    &ruta,
                    format!("el hablante \"{hablante}\" no existe en meta.personajes"),
                );
            }
            if let Some(clave_audio) = objeto.get("audio").and_then(Valor::como_texto) {
                match assets.entradas.get(clave_audio) {
                    None => resultado.agregar_advertencia(
                        format!("{ruta}.audio"),
                        format!(
                            "no existe la voz \"{clave_audio}\"; se usará el proveedor de voz si está configurado"
                        ),
                    ),
                    Some(entrada) if !entrada.es_audio() => resultado.agregar_error(
                        format!("{ruta}.audio"),
                        format!("la clave \"{clave_audio}\" no es un audio"),
                    ),
                    _ => {}
                }
            }
            if let Some(con) = objeto.get("con").and_then(Valor::como_texto) {
                revisar_clave_visual(&format!("{ruta}.con"), con, assets, resultado);
            }
        }

        if let Some(destino) = objeto.get("camina").and_then(Valor::como_texto) {
            if !puntos_mapa.contains(destino) {
                resultado.agregar_error(
                    &ruta,
                    format!("camina \"{destino}\": no hay un punto con ese nombre en el mapa"),
                );
            }
        }

        if let Some(camara) = objeto.get("camara").and_then(Valor::como_texto) {
            let es_valida = camara == "jugador"
                || planos_mundo.contains(camara)
                || contenido.meta.personajes.contains_key(camara);
            if !es_valida {
                resultado.agregar_error(
                    &ruta,
                    format!(
                        "\"camara\": \"{camara}\" no es un plano de mundo.planos, ni un personaje, ni \"jugador\""
                    ),
                );
            }
        }

        if let Some(nombre_secuencia) = objeto.get("secuencia").and_then(Valor::como_texto) {
            if !contenido.secuencias.contains_key(nombre_secuencia) {
                resultado.agregar_error(
                    &ruta,
                    format!(
                        "secuencia \"{nombre_secuencia}\" usada en {ruta} pero no existe en \"secuencias\""
                    ),
                );
            }
        }

        if objeto.contains_key("elige") {
            if es_cinematica {
                resultado.agregar_error(
                    &ruta,
                    "una cinemática no puede llevar \"elige\", que necesita al jugador",
                );
            }
            if let Some(Valor::Lista(opciones)) = objeto.get("opciones") {
                for (i_opc, opcion) in opciones.iter().enumerate() {
                    if let Some(mapa_opc) = opcion.como_objeto() {
                        if mapa_opc.get("imagen").and_then(Valor::como_texto).is_none() {
                            resultado.agregar_advertencia(
                                format!("{ruta}.opciones[{i_opc}]"),
                                "opción sin `imagen` (principio de Pardalis: nada debe requerir leer)",
                            );
                        }
                    }
                }
            }
        }

        if let Some(nombre_juego) = objeto.get("juego").and_then(Valor::como_texto) {
            if es_cinematica {
                resultado.agregar_error(
                    &ruta,
                    "una cinemática no puede abrir un minijuego (`juego`)",
                );
            }
            if !registrados.is_empty() && !registrados.contains(nombre_juego) {
                resultado.agregar_error(
                    &ruta,
                    format!(
                        "el minijuego \"{nombre_juego}\" no está registrado en el proyecto"
                    ),
                );
            }
        }

        if let Some(Valor::Lista(subpasos)) = objeto.get("juntos") {
            validar_lista_de_pasos(
                &format!("{ruta}.juntos"),
                subpasos,
                es_cinematica,
                contenido,
                assets,
                puntos_mapa,
                planos_mundo,
                registrados,
                resultado,
            );
        }

        if let Some(Valor::Lista(subpasos)) = objeto.get("dice") {
            validar_lista_de_pasos(
                &format!("{ruta}.dice"),
                subpasos,
                es_cinematica,
                contenido,
                assets,
                puntos_mapa,
                planos_mundo,
                registrados,
                resultado,
            );
        }
    }
}

fn revisar_clave_visual(
    ubicacion: &str,
    clave: &str,
    assets: &ManifiestoDeAssets,
    resultado: &mut ResultadoDeValidacion,
) {
    if clave.trim().is_empty() {
        resultado.agregar_error(ubicacion, "falta indicar la clave de imagen en `asset`/`sprite`");
        return;
    }
    if clave.contains("..") || clave.starts_with("http://") || clave.starts_with("https://") {
        resultado.agregar_error(
            ubicacion,
            format!("clave \"{clave}\" no permitida: usa solo claves relativas de assets.json"),
        );
        return;
    }
    match assets.entradas.get(clave) {
        None => resultado.agregar_error(
            ubicacion,
            format!("no existe la imagen o animación \"{clave}\" en los assets del nivel"),
        ),
        Some(entrada) if !entrada.es_visual() => resultado.agregar_error(
            ubicacion,
            format!("el asset \"{clave}\" no es una imagen ni una animación"),
        ),
        _ => {}
    }
}

fn es_color_hex_valido(color: &str) -> bool {
    let bytes = color.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(u8::is_ascii_hexdigit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dominio::assets::EntradaDeAsset;
    use crate::dominio::geometria::Punto2D;
    use crate::dominio::mapa::PiezaDePaleta;

    #[test]
    fn detecta_inicio_de_jugador_fuera_del_piso_y_sprite_faltante() {
        let mut mapa = MapaDelNivel::nuevo_base();
        mapa.insertar_pieza(PiezaDePaleta::InicioJugador, Punto2D::nuevo(10.0, 10.0));
        let contenido = ContenidoDelNivel::nuevo_base("prueba", "Nivel de prueba");
        let assets = ManifiestoDeAssets::default();

        let resultado = validar_nivel_completo(&mapa, &contenido, &assets, &[]);
        assert!(resultado.tiene_errores());
        assert!(resultado
            .errores()
            .any(|p| p.mensaje.contains("fuera del área caminable")));
        assert!(resultado
            .errores()
            .any(|p| p.mensaje.contains("spr_jugador")));
    }

    #[test]
    fn nivel_base_con_sprite_y_inicio_en_piso_valida_sin_errores() {
        let mapa = MapaDelNivel::nuevo_base();
        let contenido = ContenidoDelNivel::nuevo_base("prueba", "Nivel de prueba");
        let mut assets = ManifiestoDeAssets::default();
        assets.entradas.insert(
            "spr_jugador".to_string(),
            EntradaDeAsset::Imagen {
                archivo: "img/spr_jugador.svg".to_string(),
                ancho: 100.0,
                alto: 160.0,
            },
        );

        let resultado = validar_nivel_completo(&mapa, &contenido, &assets, &[]);
        assert!(
            !resultado.tiene_errores(),
            "errores inesperados: {:?}",
            resultado.problemas
        );
    }
}
