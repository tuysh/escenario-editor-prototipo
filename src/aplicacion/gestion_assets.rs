//! Casos de uso de gestión visual de assets estilo Godot:
//! - Importar archivos externos (`.svg`, audio, `.mp4`) a la carpeta del nivel o `niveles/comun`.
//! - Crear SVGs rápidos desde plantillas integradas.
//! - Eliminar assets del nivel y ajustar FPS de animaciones en `assets.config.json`.
//! - Leer el texto SVG de un asset o cuadro para renderizar miniaturas y sprites.
//! - Colocar assets directamente en el mapa o asignarlos al elemento seleccionado.

use crate::aplicacion::controlador::{unir_raiz, ControladorDelIde};
use crate::dominio::assets::{
    clasificar_archivo_importado, generar_svg_desde_plantilla, normalizar_clave_de_asset,
    ConfiguracionDeAssets, EntradaDeAsset, PlantillaSvgVisual,
};
use crate::dominio::contenido::{Idioma, Personaje};
use crate::dominio::geometria::Punto2D;
use crate::dominio::mapa::{ModoDeColocacionDeAsset, ReferenciaDeElemento};
use crate::dominio::proyecto::unir_ruta_relativa;

impl ControladorDelIde {
    /// Importa un archivo externo (`.svg`, `.mp3`, `.ogg`, `.wav`, `.m4a`, `.mp4`) al nivel
    /// activo o a `niveles/comun`, regenera el manifiesto y devuelve la clave creada.
    pub fn importar_archivo_de_asset(
        &mut self,
        ruta_origen: &str,
        en_carpeta_comun: bool,
    ) -> Result<String, String> {
        let nombre_origen = ruta_origen
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(ruta_origen);
        let (subcarpeta, nombre_archivo) = clasificar_archivo_importado(nombre_origen)?;
        let bytes = self.archivos.leer_bytes(ruta_origen)?;

        if subcarpeta == "img" {
            let texto_svg = std::str::from_utf8(&bytes).map_err(|_| {
                format!("el archivo SVG \"{nombre_origen}\" no es texto UTF-8 válido")
            })?;
            if crate::dominio::assets::leer_dimensiones_svg(texto_svg).is_none() {
                return Err(format!(
                    "\"{nombre_origen}\" no tiene viewBox ni width/height válidos"
                ));
            }
        }

        let (raiz, carpeta_destino, ruta_nivel_json, mut descripcion, nivel_id) = {
            let proyecto = self
                .proyecto
                .as_ref()
                .ok_or_else(|| "no hay ningún proyecto abierto".to_string())?;
            let nivel = self
                .nivel_activo()
                .ok_or_else(|| "no hay ningún nivel activo".to_string())?;
            let carpeta = if en_carpeta_comun {
                "niveles/comun".to_string()
            } else {
                nivel.carpeta_relativa()
            };
            (
                proyecto.raiz.clone(),
                carpeta,
                nivel.ruta_nivel_json.clone(),
                nivel.descripcion.clone(),
                nivel.id.clone(),
            )
        };

        let ruta_destino = unir_raiz(&raiz, &format!("{carpeta_destino}/{subcarpeta}/{nombre_archivo}"));
        if self.archivos.existe(&ruta_destino) {
            return Err(format!("Ya existe el archivo {ruta_destino}. Elige otro nombre."));
        }
        self.archivos.escribir_bytes(&ruta_destino, &bytes)?;

        if en_carpeta_comun && !descripcion.assets.iter().any(|a| a == "../comun") {
            descripcion.assets.push("../comun".to_string());
            let texto_desc = self.formato.escribir_descripcion_de_nivel(&descripcion)?;
            self.archivos
                .escribir_texto(&unir_raiz(&raiz, &ruta_nivel_json), &texto_desc)?;
            if let Some(nivel) = self.proyecto.as_mut().and_then(|p| p.niveles.get_mut(&nivel_id))
            {
                nivel.descripcion = descripcion;
            }
        }

        let res = self.regenerar_assets_nivel_activo()?;
        let clave = nombre_archivo
            .rsplit_once('.')
            .map(|(b, _)| b.to_string())
            .unwrap_or(nombre_archivo);

        if !res.errores.is_empty() {
            return Err(res.errores.join("; "));
        }
        self.registrar_mensaje(format!("Asset \"{clave}\" importado en {carpeta_destino}/{subcarpeta}/."));
        Ok(clave)
    }

    /// Genera un archivo `.svg` desde una plantilla rápida y regenera `assets.json`.
    pub fn crear_asset_svg_rapido(
        &mut self,
        nombre: &str,
        plantilla: PlantillaSvgVisual,
        color_hex: &str,
        en_carpeta_comun: bool,
    ) -> Result<String, String> {
        let clave = normalizar_clave_de_asset(nombre);
        let svg = generar_svg_desde_plantilla(plantilla, color_hex);

        let (raiz, carpeta_destino, ruta_nivel_json, mut descripcion, nivel_id) = {
            let proyecto = self
                .proyecto
                .as_ref()
                .ok_or_else(|| "no hay ningún proyecto abierto".to_string())?;
            let nivel = self
                .nivel_activo()
                .ok_or_else(|| "no hay ningún nivel activo".to_string())?;
            let carpeta = if en_carpeta_comun {
                "niveles/comun".to_string()
            } else {
                nivel.carpeta_relativa()
            };
            (
                proyecto.raiz.clone(),
                carpeta,
                nivel.ruta_nivel_json.clone(),
                nivel.descripcion.clone(),
                nivel.id.clone(),
            )
        };

        let ruta_destino = unir_raiz(&raiz, &format!("{carpeta_destino}/img/{clave}.svg"));
        if self.archivos.existe(&ruta_destino) {
            return Err(format!("Ya existe el archivo {ruta_destino}. Elige otro nombre."));
        }
        self.archivos.escribir_texto(&ruta_destino, &svg)?;

        if en_carpeta_comun && !descripcion.assets.iter().any(|a| a == "../comun") {
            descripcion.assets.push("../comun".to_string());
            let texto_desc = self.formato.escribir_descripcion_de_nivel(&descripcion)?;
            self.archivos
                .escribir_texto(&unir_raiz(&raiz, &ruta_nivel_json), &texto_desc)?;
            if let Some(nivel) = self.proyecto.as_mut().and_then(|p| p.niveles.get_mut(&nivel_id))
            {
                nivel.descripcion = descripcion;
            }
        }

        let res = self.regenerar_assets_nivel_activo()?;
        if !res.errores.is_empty() {
            return Err(res.errores.join("; "));
        }
        self.registrar_mensaje(format!("Asset SVG \"{clave}\" creado desde plantilla."));
        Ok(clave)
    }

    /// Elimina del disco los archivos asociados a `clave` y regenera `assets.json`.
    pub fn eliminar_asset_del_nivel(&mut self, clave: &str) -> Result<(), String> {
        let (raiz, carpeta_origen, entrada) = self
            .resolver_carpeta_y_entrada_de_asset(clave)
            .ok_or_else(|| format!("no se encontró el asset \"{clave}\" en las carpetas del nivel"))?;

        match entrada {
            EntradaDeAsset::Imagen { archivo, .. }
            | EntradaDeAsset::Audio { archivo }
            | EntradaDeAsset::Video { archivo } => {
                self.archivos
                    .eliminar_archivo(&unir_raiz(&raiz, &unir_ruta_relativa(&carpeta_origen, &archivo)))?;
            }
            EntradaDeAsset::Animacion { cuadros, .. } => {
                let mut unicos = cuadros;
                unicos.sort();
                unicos.dedup();
                for cuadro in unicos {
                    self.archivos.eliminar_archivo(&unir_raiz(
                        &raiz,
                        &unir_ruta_relativa(&carpeta_origen, &cuadro),
                    ))?;
                }
            }
        }

        let _ = self.regenerar_assets_nivel_activo()?;
        self.registrar_mensaje(format!("Asset \"{clave}\" eliminado."));
        Ok(())
    }

    /// Actualiza los FPS de una animación en `assets.config.json` y regenera `assets.json`.
    pub fn actualizar_fps_de_animacion(&mut self, clave: &str, fps: f64) -> Result<(), String> {
        let fps_valido = fps.clamp(1.0, 60.0);
        let (raiz, carpeta_origen, entrada) = self
            .resolver_carpeta_y_entrada_de_asset(clave)
            .ok_or_else(|| format!("no se encontró la animación \"{clave}\""))?;

        if !matches!(entrada, EntradaDeAsset::Animacion { .. }) {
            return Err(format!("\"{clave}\" no es una animación"));
        }

        let ruta_config = unir_raiz(&raiz, &unir_ruta_relativa(&carpeta_origen, "assets.config.json"));
        let mut config = if self.archivos.existe(&ruta_config) {
            let texto = self.archivos.leer_texto(&ruta_config)?;
            self.formato.leer_configuracion_de_assets(&texto)?
        } else {
            ConfiguracionDeAssets::default()
        };

        config.fps.insert(clave.to_string(), fps_valido);
        let texto_nuevo = self.formato.escribir_configuracion_de_assets(&config)?;
        self.archivos.escribir_texto(&ruta_config, &texto_nuevo)?;

        let _ = self.regenerar_assets_nivel_activo()?;
        self.registrar_mensaje(format!("FPS de \"{clave}\" actualizado a {fps_valido}."));
        Ok(())
    }

    /// Devuelve el contenido textual del archivo SVG asociado a `clave` (o cuadro `cuadro` en animaciones).
    pub fn leer_svg_de_asset(&self, clave: &str, cuadro: usize) -> Option<String> {
        let (raiz, carpeta_origen, entrada) = self.resolver_carpeta_y_entrada_de_asset(clave)?;
        let archivo_rel = match entrada {
            EntradaDeAsset::Imagen { archivo, .. } => archivo,
            EntradaDeAsset::Animacion { cuadros, .. } => {
                if cuadros.is_empty() {
                    return None;
                }
                cuadros[cuadro % cuadros.len()].clone()
            }
            EntradaDeAsset::Audio { .. } | EntradaDeAsset::Video { .. } => return None,
        };

        let ruta_completa = unir_raiz(&raiz, &unir_ruta_relativa(&carpeta_origen, &archivo_rel));
        self.archivos.leer_texto(&ruta_completa).ok()
    }

    /// Coloca un asset visual del explorador sobre el mapa en `posicion` con sus dimensiones reales.
    pub fn colocar_asset_en_mapa(
        &mut self,
        clave: &str,
        posicion_cruda: Punto2D,
        modo: ModoDeColocacionDeAsset,
    ) -> Result<Option<ReferenciaDeElemento>, String> {
        let paso = self.paso_cuadricula_en_pixeles;
        let posicion = posicion_cruda.ajustar_a_cuadricula(paso);

        let (archivo_rel, ancho, alto, mapa_previo) = {
            let nivel = self
                .nivel_activo()
                .ok_or_else(|| "no hay ningún nivel activo".to_string())?;
            let entrada = nivel
                .assets_combinados
                .entradas
                .get(clave)
                .ok_or_else(|| format!("el asset \"{clave}\" no existe en el nivel"))?;

            match entrada {
                EntradaDeAsset::Imagen {
                    archivo,
                    ancho,
                    alto,
                } => (archivo.clone(), *ancho, *alto, nivel.mapa.clone()),
                EntradaDeAsset::Animacion {
                    cuadros,
                    ancho,
                    alto,
                    ..
                } => (
                    cuadros.first().cloned().unwrap_or_default(),
                    *ancho,
                    *alto,
                    nivel.mapa.clone(),
                ),
                EntradaDeAsset::Audio { .. } | EntradaDeAsset::Video { .. } => {
                    return Err(format!(
                        "\"{clave}\" es audio/video y no se coloca directamente como objeto del mapa"
                    ));
                }
            }
        };

        self.historial_mapa.registrar_antes_de_cambiar(mapa_previo);

        let referencia = {
            let nivel = self
                .nivel_activo_mut()
                .ok_or_else(|| "no hay ningún nivel activo".to_string())?;
            let ref_nueva = nivel
                .mapa
                .colocar_asset_visual(clave, &archivo_rel, ancho, alto, posicion, modo);

            // Si colocó un NPC nuevo desde un sprite, aseguramos que exista su personaje en meta.personajes.
            if let Some(ReferenciaDeElemento::Npc(id_npc)) = ref_nueva {
                if let Some(npc) = nivel.mapa.npcs.iter().find(|n| n.id_objeto == id_npc) {
                    let id_personaje = npc.id_personaje.clone();
                    nivel
                        .contenido
                        .meta
                        .personajes
                        .entry(id_personaje)
                        .or_insert_with(|| Personaje {
                            idioma: Idioma::Es,
                            sprite: clave.to_string(),
                            voz: None,
                        });
                }
            }
            nivel.modificado = true;
            ref_nueva
        };

        if let Some(ref_el) = referencia {
            self.elemento_seleccionado = Some(ref_el);
        }
        self.validar_nivel_activo();
        self.registrar_mensaje(format!(
            "Asset \"{clave}\" colocado en ({:.0}, {:.0}).",
            posicion.x, posicion.y
        ));
        Ok(referencia)
    }

    /// Asigna un asset visual al elemento seleccionado actualmente (decorado, telón, NPC o jugador).
    pub fn asignar_asset_a_seleccion(&mut self, clave: &str) -> Result<(), String> {
        let referencia = self
            .elemento_seleccionado
            .ok_or_else(|| "selecciona primero un elemento del mapa".to_string())?;

        let (es_visual, mapa_previo) = {
            let nivel = self
                .nivel_activo()
                .ok_or_else(|| "no hay ningún nivel activo".to_string())?;
            let ok = nivel
                .assets_combinados
                .entradas
                .get(clave)
                .is_some_and(EntradaDeAsset::es_visual);
            (ok, nivel.mapa.clone())
        };

        if !es_visual {
            return Err(format!("\"{clave}\" no es una imagen o animación visual"));
        }

        self.historial_mapa.registrar_antes_de_cambiar(mapa_previo);

        let nivel = self
            .nivel_activo_mut()
            .ok_or_else(|| "no hay ningún nivel activo".to_string())?;

        match referencia {
            ReferenciaDeElemento::Decorado(id) => {
                if let Some(obj) = nivel.mapa.decorado.iter_mut().find(|o| o.id_objeto == id) {
                    obj.asset = clave.to_string();
                }
            }
            ReferenciaDeElemento::Telon(id) => {
                if let Some(telon) = nivel.mapa.telones.iter_mut().find(|t| t.id_objeto == id) {
                    telon.asset = clave.to_string();
                }
            }
            ReferenciaDeElemento::Npc(id) => {
                if let Some(npc) = nivel.mapa.npcs.iter_mut().find(|n| n.id_objeto == id) {
                    if let Some(personaje) = nivel.contenido.meta.personajes.get_mut(&npc.id_personaje)
                    {
                        personaje.sprite = clave.to_string();
                    } else {
                        npc.anima = Some(clave.to_string());
                    }
                }
            }
            ReferenciaDeElemento::InicioJugador(_) => {
                if let Some(jugador) = &nivel.contenido.jugador {
                    let id_jug = jugador.personaje.clone();
                    if let Some(personaje) = nivel.contenido.meta.personajes.get_mut(&id_jug) {
                        personaje.sprite = clave.to_string();
                    }
                }
            }
            _ => {
                return Err(
                    "el elemento seleccionado no usa una imagen (elige decorado, telón, NPC o jugador)"
                        .to_string(),
                );
            }
        }

        nivel.modificado = true;
        self.validar_nivel_activo();
        self.registrar_mensaje(format!("Asset \"{clave}\" asignado a la selección."));
        Ok(())
    }

    fn resolver_carpeta_y_entrada_de_asset(
        &self,
        clave: &str,
    ) -> Option<(String, String, EntradaDeAsset)> {
        let proyecto = self.proyecto.as_ref()?;
        let nivel = self.nivel_activo()?;
        let carpeta_nivel = nivel.carpeta_relativa();

        for carpeta_rel in &nivel.descripcion.assets {
            let resuelta = unir_ruta_relativa(&carpeta_nivel, carpeta_rel);
            let ruta_manifiesto =
                unir_raiz(&proyecto.raiz, &unir_ruta_relativa(&resuelta, "assets.json"));
            if let Ok(texto) = self.archivos.leer_texto(&ruta_manifiesto) {
                if let Ok(manifiesto) = self.formato.leer_manifiesto(&texto) {
                    if let Some(entrada) = manifiesto.entradas.get(clave) {
                        return Some((proyecto.raiz.clone(), resuelta, entrada.clone()));
                    }
                }
            }
        }
        None
    }
}
