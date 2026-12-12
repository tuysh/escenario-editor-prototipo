//! Controlador principal del IDE (capa de aplicación hexagonal).
//!
//! Concentra todos los casos de uso del editor:
//! - Crear y abrir proyectos (incluyendo importar directamente `escenario-engine/ejemplo`).
//! - Arrastrar, soltar, mover, redimensionar, inspeccionar y deshacer/rehacer elementos del mapa.
//! - Editar configuración del nivel, personajes, estado, planos y contenido JSON.
//! - Crear, editar y revisar minijuegos con plantillas de Pardalis.
//! - Generar manifiestos `assets.json`, validar niveles, correr el juego de prueba y empaquetar.
//!
//! No importa GTK ni `std::fs`: se prueba al 100% con los adaptadores en memoria.

use std::collections::BTreeMap;

use crate::aplicacion::empaquetar::{
    empaquetar_para_publicar, OpcionesDeEmpaquetado, ReporteDeEmpaquetado,
};
use crate::aplicacion::host_web::{generar_index_html, generar_script_host};
use crate::dominio::assets::{
    construir_manifiesto, ArchivoDeAsset, ConfiguracionDeAssets, ManifiestoDeAssets,
    ResultadoDeManifiesto,
};
use crate::dominio::contenido::{ContenidoDelNivel, Idioma, Personaje, PlanoDeCamara};
use crate::dominio::geometria::Punto2D;
use crate::dominio::historial::HistorialDeCambios;
use crate::dominio::mapa::{
    MapaDelNivel, PiezaDePaleta, ReferenciaDeElemento, VisibilidadDeCapas,
};
use crate::dominio::minijuego::{
    generar_codigo_de_plantilla, nombre_de_archivo_de_minijuego, normalizar_nombre_de_minijuego,
    revisar_minijuego, MinijuegoDelProyecto, PlantillaDeMinijuego,
};
use crate::dominio::proyecto::{
    unir_ruta_relativa, ConfiguracionDelProyecto, DescripcionDeNivel, NivelAbierto, Proyecto,
};
use crate::dominio::recientes::{ListaDeRecientes, ProyectoReciente};
use crate::dominio::validacion::{
    validar_nivel_completo, ProblemaDeValidacion, ResultadoDeValidacion,
};
use crate::puertos::{
    ConfiguracionDeServidor, EjecutorDeComandos, EstadoDelServidor, FormatoDeArchivos,
    LanzadorDeNavegador, MonitorDeMemoria, RepositorioDeArchivos, ServidorDePrueba,
};

const LIMITE_DE_HISTORIAL_DEL_MAPA: usize = 40;
const LIMITE_DE_MENSAJES_EN_CONSOLA: usize = 200;
pub(super) const ARCHIVO_DE_PROYECTO: &str = "proyecto.escenario.json";

/// Dependencias inyectadas en el controlador desde la raíz de composición.
pub struct DependenciasDelIde {
    pub archivos: Box<dyn RepositorioDeArchivos>,
    pub formato: Box<dyn FormatoDeArchivos>,
    pub servidor: Box<dyn ServidorDePrueba>,
    pub comandos: Box<dyn EjecutorDeComandos>,
    pub navegador: Box<dyn LanzadorDeNavegador>,
    pub memoria: Box<dyn MonitorDeMemoria>,
}

/// Estado y operaciones del IDE, desacoplados de cualquier librería de ventanas.
pub struct ControladorDelIde {
    pub(super) archivos: Box<dyn RepositorioDeArchivos>,
    pub(super) formato: Box<dyn FormatoDeArchivos>,
    pub(super) servidor: Box<dyn ServidorDePrueba>,
    pub(super) comandos: Box<dyn EjecutorDeComandos>,
    pub(super) navegador: Box<dyn LanzadorDeNavegador>,
    pub(super) memoria: Box<dyn MonitorDeMemoria>,

    pub(super) proyecto: Option<Proyecto>,
    pub(super) nivel_activo: Option<String>,
    pub(super) elemento_seleccionado: Option<ReferenciaDeElemento>,
    pub(super) minijuego_activo: Option<String>,
    pub(super) visibilidad_capas: VisibilidadDeCapas,
    pub(super) paso_cuadricula_en_pixeles: f64,
    pub(super) historial_mapa: HistorialDeCambios<MapaDelNivel>,
    pub(super) ultima_validacion: ResultadoDeValidacion,
    pub(super) consola: Vec<String>,
    pub(super) recientes: ListaDeRecientes,
    pub(super) ruta_archivo_recientes: Option<String>,
}

impl ControladorDelIde {
    pub fn nuevo(deps: DependenciasDelIde) -> Self {
        Self {
            archivos: deps.archivos,
            formato: deps.formato,
            servidor: deps.servidor,
            comandos: deps.comandos,
            navegador: deps.navegador,
            memoria: deps.memoria,
            proyecto: None,
            nivel_activo: None,
            elemento_seleccionado: None,
            minijuego_activo: None,
            visibilidad_capas: VisibilidadDeCapas::default(),
            paso_cuadricula_en_pixeles: 10.0,
            historial_mapa: HistorialDeCambios::nuevo(LIMITE_DE_HISTORIAL_DEL_MAPA),
            ultima_validacion: ResultadoDeValidacion::default(),
            consola: Vec::new(),
            recientes: ListaDeRecientes::default(),
            ruta_archivo_recientes: None,
        }
    }

    pub fn proyecto(&self) -> Option<&Proyecto> {
        self.proyecto.as_ref()
    }

    pub fn proyecto_mut(&mut self) -> Option<&mut Proyecto> {
        self.proyecto.as_mut()
    }

    pub fn id_nivel_activo(&self) -> Option<&str> {
        self.nivel_activo.as_deref()
    }

    pub fn nivel_activo(&self) -> Option<&NivelAbierto> {
        let id = self.nivel_activo.as_deref()?;
        self.proyecto.as_ref()?.niveles.get(id)
    }

    pub fn nivel_activo_mut(&mut self) -> Option<&mut NivelAbierto> {
        let id = self.nivel_activo.clone()?;
        self.proyecto.as_mut()?.niveles.get_mut(&id)
    }

    pub fn elemento_seleccionado(&self) -> Option<ReferenciaDeElemento> {
        self.elemento_seleccionado
    }

    pub fn seleccionar_elemento(&mut self, referencia: Option<ReferenciaDeElemento>) {
        self.elemento_seleccionado = referencia;
    }

    pub fn visibilidad_capas(&self) -> VisibilidadDeCapas {
        self.visibilidad_capas
    }

    pub fn establecer_visibilidad_capas(&mut self, visibilidad: VisibilidadDeCapas) {
        self.visibilidad_capas = visibilidad;
    }

    pub fn paso_cuadricula(&self) -> f64 {
        self.paso_cuadricula_en_pixeles
    }

    pub fn establecer_paso_cuadricula(&mut self, paso: f64) {
        self.paso_cuadricula_en_pixeles = paso.max(0.0);
    }

    pub fn ultima_validacion(&self) -> &ResultadoDeValidacion {
        &self.ultima_validacion
    }

    pub fn mensajes_de_consola(&self) -> &[String] {
        &self.consola
    }

    pub fn registrar_mensaje(&mut self, mensaje: impl Into<String>) {
        if self.consola.len() >= LIMITE_DE_MENSAJES_EN_CONSOLA {
            self.consola.remove(0);
        }
        self.consola.push(mensaje.into());
    }

    pub fn ram_actual_en_mb(&self) -> Option<f64> {
        self.memoria
            .ram_actual_en_kb()
            .map(|kb| (kb as f64) / 1024.0)
    }

    pub fn puede_deshacer_mapa(&self) -> bool {
        self.historial_mapa.puede_deshacer()
    }

    pub fn puede_rehacer_mapa(&self) -> bool {
        self.historial_mapa.puede_rehacer()
    }

    /// Configura la ruta donde se guardan los proyectos recientes y los carga si el archivo existe.
    pub fn configurar_archivo_recientes(&mut self, ruta: impl Into<String>) {
        let ruta_str = ruta.into();
        self.ruta_archivo_recientes = Some(ruta_str.clone());
        if !self.archivos.existe(&ruta_str) {
            return;
        }
        match self.archivos.leer_texto(&ruta_str) {
            Ok(texto) => match self.formato.leer_recientes(&texto) {
                Ok(lista) => self.recientes = ListaDeRecientes::desde_lista(lista),
                Err(err) => self.registrar_mensaje(format!(
                    "Aviso: se ignoró el historial de recientes por formato inválido ({err})."
                )),
            },
            Err(err) => self.registrar_mensaje(format!(
                "Aviso: no se pudo leer la lista de recientes ({err})."
            )),
        }
    }

    pub fn proyectos_recientes(&self) -> &[ProyectoReciente] {
        self.recientes.proyectos()
    }

    pub fn filtrar_proyectos_recientes(&self, consulta: &str) -> Vec<ProyectoReciente> {
        self.recientes.filtrar(consulta)
    }

    pub fn quitar_proyecto_reciente(&mut self, ruta: &str) {
        if self.recientes.quitar(ruta) {
            self.guardar_recientes();
        }
    }

    pub fn limpiar_proyectos_recientes(&mut self) {
        self.recientes.limpiar();
        self.guardar_recientes();
    }

    pub fn ruta_proyecto_existe(&self, ruta: &str) -> bool {
        self.archivos.existe(ruta)
    }

    /// Cierra el proyecto actual y libera estado en memoria (deteniendo el servidor si corría).
    pub fn cerrar_proyecto(&mut self) {
        let _ = self.servidor.detener();
        self.proyecto = None;
        self.nivel_activo = None;
        self.elemento_seleccionado = None;
        self.minijuego_activo = None;
        self.historial_mapa.limpiar();
        self.ultima_validacion = ResultadoDeValidacion::default();
    }

    pub(super) fn registrar_proyecto_actual_en_recientes(&mut self) {
        let Some(proyecto) = &self.proyecto else {
            return;
        };
        let titulo = proyecto.configuracion.titulo.clone();
        let raiz = proyecto.raiz.clone();
        let ultimo_nivel = self.nivel_activo.clone();
        self.recientes
            .registrar(&titulo, &raiz, ultimo_nivel.as_deref());
        self.guardar_recientes();
    }

    fn guardar_recientes(&mut self) {
        let Some(ruta) = self.ruta_archivo_recientes.clone() else {
            return;
        };
        match self.formato.escribir_recientes(self.recientes.proyectos()) {
            Ok(texto) => {
                if let Err(err) = self.archivos.escribir_texto(&ruta, &texto) {
                    self.registrar_mensaje(format!(
                        "Aviso: no se pudo guardar la lista de recientes ({err})."
                    ));
                }
            }
            Err(err) => self.registrar_mensaje(format!(
                "Aviso: no se pudo serializar la lista de recientes ({err})."
            )),
        }
    }

    /// Crea un proyecto inicial completo listo para arrastrar piezas, probar y empaquetar.
    pub fn crear_proyecto_nuevo(
        &mut self,
        raiz: &str,
        titulo: &str,
        id_nivel_inicial: &str,
        ruta_motor_local: Option<String>,
    ) -> Result<(), String> {
        let id_limpio = normalizar_id(id_nivel_inicial);
        if self.archivos.existe(&unir_raiz(raiz, ARCHIVO_DE_PROYECTO))
            || self.archivos.existe(&unir_raiz(raiz, &format!("niveles/{id_limpio}/nivel.json"))) {
            return Err("Ya existe un proyecto o nivel en el destino. Elige otra carpeta.".into());
        }
        self.archivos.crear_carpeta(raiz)?;

        let mut config = ConfiguracionDelProyecto::nuevo(titulo, &id_limpio);
        config.ruta_motor_local = ruta_motor_local;

        let carpeta_nivel = format!("niveles/{id_limpio}");
        let ruta_nivel_json = format!("{carpeta_nivel}/nivel.json");

        // Crear SVGs base livianos para que el nivel nuevo arranque sin errores de validación.
        self.archivos.escribir_texto(
            &unir_raiz(raiz, &format!("{carpeta_nivel}/img/spr_jugador.svg")),
            SVG_JUGADOR_BASE,
        )?;
        self.archivos.escribir_texto(
            &unir_raiz(raiz, &format!("{carpeta_nivel}/img/suelo_base.svg")),
            SVG_SUELO_BASE,
        )?;
        self.archivos.escribir_texto(
            &unir_raiz(raiz, &format!("{carpeta_nivel}/img/arbol_base.svg")),
            SVG_ARBOL_BASE,
        )?;

        let descripcion = DescripcionDeNivel::default();
        let mut mapa = MapaDelNivel::nuevo_base();
        mapa.suelo = Some(crate::dominio::mapa::CapaDeSuelo {
            imagen: "img/suelo_base.svg".to_string(),
            asset: "suelo_base".to_string(),
            desplazamiento: Punto2D::nuevo(0.0, 0.0),
        });
        let contenido = ContenidoDelNivel::nuevo_base(&id_limpio, titulo);

        self.archivos.escribir_texto(
            &unir_raiz(raiz, &ruta_nivel_json),
            &self.formato.escribir_descripcion_de_nivel(&descripcion)?,
        )?;
        self.archivos.escribir_texto(
            &unir_raiz(raiz, &format!("{carpeta_nivel}/mapa.tmj")),
            &self.formato.escribir_mapa(&mapa)?,
        )?;
        self.archivos.escribir_texto(
            &unir_raiz(raiz, &format!("{carpeta_nivel}/contenido.json")),
            &self.formato.escribir_contenido(&contenido)?,
        )?;

        // Generar assets.json automáticamente para el nivel inicial.
        let resultado_assets = self.generar_y_guardar_manifiesto(raiz, &carpeta_nivel)?;

        // Crear un minijuego de ejemplo en el proyecto.
        let nombre_mini = "PalabrasDelBarrio".to_string();
        let ruta_mini = "minijuegos/palabras-del-barrio.ts".to_string();
        let codigo_mini = generar_codigo_de_plantilla(
            &nombre_mini,
            "reto_completado",
            PlantillaDeMinijuego::TocarYEscuchar,
        );
        self.archivos
            .escribir_texto(&unir_raiz(raiz, &ruta_mini), &codigo_mini)?;
        config.minijuegos.insert(nombre_mini.clone(), ruta_mini.clone());

        self.archivos.escribir_texto(
            &unir_raiz(raiz, ARCHIVO_DE_PROYECTO),
            &self.formato.escribir_proyecto(&config)?,
        )?;

        let mut niveles = BTreeMap::new();
        niveles.insert(
            id_limpio.clone(),
            NivelAbierto {
                id: id_limpio.clone(),
                ruta_nivel_json,
                descripcion,
                mapa,
                contenido,
                assets_combinados: resultado_assets.manifiesto,
                modificado: false,
            },
        );

        let mut minijuegos = BTreeMap::new();
        minijuegos.insert(
            nombre_mini.clone(),
            MinijuegoDelProyecto {
                nombre: nombre_mini.clone(),
                ruta_relativa: ruta_mini,
                codigo_fuente: codigo_mini,
                objetivo_por_defecto: "reto_completado".to_string(),
            },
        );

        self.servidor.detener()?;
        self.proyecto = Some(Proyecto {
            raiz: raiz.to_string(),
            configuracion: config,
            niveles,
            minijuegos,
        });
        self.nivel_activo = Some(id_limpio);
        self.minijuego_activo = Some(nombre_mini);
        self.elemento_seleccionado = None;
        self.historial_mapa.limpiar();
        self.validar_nivel_activo();
        self.registrar_proyecto_actual_en_recientes();
        self.registrar_mensaje(format!("Proyecto \"{titulo}\" creado en {raiz}"));
        Ok(())
    }

    /// Abre un proyecto desde `proyecto.escenario.json`, o importa automáticamente una carpeta
    /// que contenga `niveles/*/nivel.json` (como `escenario-engine/ejemplo`).
    pub fn abrir_proyecto(&mut self, raiz: &str) -> Result<(), String> {
        let ruta_proyecto = unir_raiz(raiz, ARCHIVO_DE_PROYECTO);
        let configuracion = if self.archivos.existe(&ruta_proyecto) {
            let texto = self.archivos.leer_texto(&ruta_proyecto)?;
            self.formato.leer_proyecto(&texto)?
        } else {
            self.descubrir_proyecto_desde_carpeta(raiz)?
        };

        let mut niveles = BTreeMap::new();
        for (id, ruta_nivel_json) in &configuracion.niveles {
            let nivel = self.cargar_nivel_desde_disco(raiz, id, ruta_nivel_json)?;
            niveles.insert(id.clone(), nivel);
        }

        let mut minijuegos = BTreeMap::new();
        for (nombre, ruta_relativa) in &configuracion.minijuegos {
            let ruta_abs = unir_raiz(raiz, ruta_relativa);
            if let Ok(codigo_fuente) = self.archivos.leer_texto(&ruta_abs) {
                minijuegos.insert(
                    nombre.clone(),
                    MinijuegoDelProyecto {
                        nombre: nombre.clone(),
                        ruta_relativa: ruta_relativa.clone(),
                        codigo_fuente,
                        objetivo_por_defecto: String::new(),
                    },
                );
            }
        }

        let nivel_inicial = if niveles.contains_key(&configuracion.nivel_inicial) {
            Some(configuracion.nivel_inicial.clone())
        } else {
            niveles.keys().next().cloned()
        };
        let minijuego_inicial = minijuegos.keys().next().cloned();
        let titulo = configuracion.titulo.clone();

        self.servidor.detener()?;
        self.proyecto = Some(Proyecto {
            raiz: raiz.to_string(),
            configuracion,
            niveles,
            minijuegos,
        });
        self.nivel_activo = nivel_inicial;
        self.minijuego_activo = minijuego_inicial;
        self.elemento_seleccionado = None;
        self.historial_mapa.limpiar();
        self.validar_nivel_activo();
        self.registrar_proyecto_actual_en_recientes();
        self.registrar_mensaje(format!("Proyecto \"{titulo}\" abierto desde {raiz}"));
        Ok(())
    }

    /// Agrega un nuevo nivel al proyecto abierto y lo selecciona.
    pub fn crear_nivel(&mut self, id: &str, titulo: &str) -> Result<String, String> {
        let id_limpio = normalizar_id(id);
        let raiz = self
            .proyecto
            .as_ref()
            .ok_or_else(|| "no hay ningún proyecto abierto".to_string())?
            .raiz
            .clone();

        if self
            .proyecto
            .as_ref()
            .is_some_and(|p| p.niveles.contains_key(&id_limpio))
        {
            return Err(format!("ya existe un nivel con id \"{id_limpio}\""));
        }

        let carpeta_nivel = format!("niveles/{id_limpio}");
        let ruta_nivel_json = format!("{carpeta_nivel}/nivel.json");
        self.archivos.escribir_texto(
            &unir_raiz(&raiz, &format!("{carpeta_nivel}/img/spr_jugador.svg")),
            SVG_JUGADOR_BASE,
        )?;
        let descripcion = DescripcionDeNivel::default();
        let mapa = MapaDelNivel::nuevo_base();
        let contenido = ContenidoDelNivel::nuevo_base(&id_limpio, titulo);

        self.archivos.escribir_texto(
            &unir_raiz(&raiz, &ruta_nivel_json),
            &self.formato.escribir_descripcion_de_nivel(&descripcion)?,
        )?;
        self.archivos.escribir_texto(
            &unir_raiz(&raiz, &format!("{carpeta_nivel}/mapa.tmj")),
            &self.formato.escribir_mapa(&mapa)?,
        )?;
        self.archivos.escribir_texto(
            &unir_raiz(&raiz, &format!("{carpeta_nivel}/contenido.json")),
            &self.formato.escribir_contenido(&contenido)?,
        )?;
        let resultado_assets = self.generar_y_guardar_manifiesto(&raiz, &carpeta_nivel)?;

        if let Some(proyecto) = &mut self.proyecto {
            proyecto
                .configuracion
                .niveles
                .insert(id_limpio.clone(), ruta_nivel_json.clone());
            proyecto.niveles.insert(
                id_limpio.clone(),
                NivelAbierto {
                    id: id_limpio.clone(),
                    ruta_nivel_json,
                    descripcion,
                    mapa,
                    contenido,
                    assets_combinados: resultado_assets.manifiesto,
                    modificado: false,
                },
            );
            self.archivos.escribir_texto(
                &unir_raiz(&raiz, ARCHIVO_DE_PROYECTO),
                &self.formato.escribir_proyecto(&proyecto.configuracion)?,
            )?;
        }

        self.nivel_activo = Some(id_limpio.clone());
        self.elemento_seleccionado = None;
        self.historial_mapa.limpiar();
        self.validar_nivel_activo();
        self.registrar_mensaje(format!("Nivel \"{id_limpio}\" creado"));
        Ok(id_limpio)
    }

    pub fn seleccionar_nivel(&mut self, id: &str) -> Result<(), String> {
        let existe = self
            .proyecto
            .as_ref()
            .is_some_and(|p| p.niveles.contains_key(id));
        if !existe {
            return Err(format!("no existe el nivel \"{id}\" en el proyecto"));
        }
        self.nivel_activo = Some(id.to_string());
        self.elemento_seleccionado = None;
        self.historial_mapa.limpiar();
        self.validar_nivel_activo();
        Ok(())
    }

    /// Guarda los niveles modificados y `proyecto.escenario.json`.
    pub fn guardar_todo(&mut self) -> Result<(), String> {
        let Some(proyecto) = &mut self.proyecto else {
            return Err("no hay ningún proyecto abierto".to_string());
        };
        let raiz = proyecto.raiz.clone();

        self.archivos.escribir_texto(
            &unir_raiz(&raiz, ARCHIVO_DE_PROYECTO),
            &self.formato.escribir_proyecto(&proyecto.configuracion)?,
        )?;

        for nivel in proyecto.niveles.values_mut().filter(|n| n.modificado) {
            let ruta_mapa = unir_raiz(&raiz, &nivel.ruta_mapa());
            let ruta_contenido = unir_raiz(&raiz, &nivel.ruta_contenido());
            let original = self.archivos.leer_texto(&ruta_mapa)?;
            let mapa = self.formato.actualizar_mapa(&original, &nivel.mapa)?;
            let contenido = self.archivos.leer_texto(&ruta_contenido)?;
            if self.formato.leer_contenido(&contenido)? != nivel.contenido {
                let texto = self.formato.escribir_contenido(&nivel.contenido)?;
                self.archivos.escribir_texto(&ruta_contenido, &texto)?;
            }
            if let Some(texto) = mapa {
                self.archivos.escribir_texto(&ruta_mapa, &texto)?;
            }
            nivel.modificado = false;
        }

        // Los minijuegos se escriben al crearlos o editar su código.
        self.registrar_mensaje("Proyecto guardado correctamente.");
        Ok(())
    }

    // ---------------------------------------------------------------------
    // Edición visual del mapa (arrastrar, soltar, mover, redimensionar)
    // ---------------------------------------------------------------------

    /// Suelta una pieza desde la paleta en la coordenada del mapa y la selecciona.
    pub fn soltar_pieza_en_mapa(
        &mut self,
        pieza: PiezaDePaleta,
        posicion_cruda: Punto2D,
    ) -> Option<ReferenciaDeElemento> {
        let paso = self.paso_cuadricula_en_pixeles;
        let posicion = posicion_cruda.ajustar_a_cuadricula(paso);
        let mapa_previo = self.nivel_activo()?.mapa.clone();
        self.historial_mapa.registrar_antes_de_cambiar(mapa_previo);

        let referencia = {
            let nivel = self.nivel_activo_mut()?;
            let ref_nueva = nivel.mapa.insertar_pieza(pieza, posicion);
            nivel.modificado = true;
            ref_nueva
        };

        self.elemento_seleccionado = Some(referencia);
        self.validar_nivel_activo();
        self.registrar_mensaje(format!(
            "Elemento agregado: {} en ({:.0}, {:.0})",
            pieza.etiqueta(),
            posicion.x,
            posicion.y
        ));
        Some(referencia)
    }

    /// Selecciona el elemento visible que está bajo `punto` en el mapa.
    pub fn seleccionar_en_mapa(
        &mut self,
        punto: Punto2D,
        radio_de_punto_en_pixeles: f64,
    ) -> Option<ReferenciaDeElemento> {
        let visibilidad = self.visibilidad_capas;
        let encontrado = self
            .nivel_activo()?
            .mapa
            .buscar_elemento_en(punto, radio_de_punto_en_pixeles, visibilidad);
        self.elemento_seleccionado = encontrado;
        encontrado
    }

    /// Guarda una instantánea del mapa antes de iniciar un arrastre continuo con el ratón.
    pub fn registrar_punto_de_deshacer_del_mapa(&mut self) {
        if let Some(nivel) = self.nivel_activo() {
            self.historial_mapa
                .registrar_antes_de_cambiar(nivel.mapa.clone());
        }
    }

    /// Traslada el elemento seleccionado actualmente por `(dx, dy)` píxeles.
    pub fn mover_elemento_seleccionado(&mut self, dx: f64, dy: f64) -> bool {
        let Some(referencia) = self.elemento_seleccionado else {
            return false;
        };
        let Some(nivel) = self.nivel_activo_mut() else {
            return false;
        };
        if nivel.mapa.trasladar_elemento(referencia, dx, dy) {
            nivel.modificado = true;
            true
        } else {
            false
        }
    }

    /// Redimensiona el elemento rectangular seleccionado.
    pub fn redimensionar_elemento_seleccionado(&mut self, nuevo_ancho: f64, nuevo_alto: f64) -> bool {
        let Some(referencia) = self.elemento_seleccionado else {
            return false;
        };
        let Some(nivel) = self.nivel_activo_mut() else {
            return false;
        };
        if nivel
            .mapa
            .redimensionar_elemento(referencia, nuevo_ancho, nuevo_alto)
        {
            nivel.modificado = true;
            true
        } else {
            false
        }
    }

    /// Elimina el elemento actualmente seleccionado en el mapa.
    pub fn eliminar_elemento_seleccionado(&mut self) -> bool {
        let Some(referencia) = self.elemento_seleccionado else {
            return false;
        };
        let Some(mapa_previo) = self.nivel_activo().map(|n| n.mapa.clone()) else {
            return false;
        };
        self.historial_mapa.registrar_antes_de_cambiar(mapa_previo);
        let eliminado = if let Some(nivel) = self.nivel_activo_mut() {
            let ok = nivel.mapa.eliminar_elemento(referencia);
            if ok {
                nivel.modificado = true;
            }
            ok
        } else {
            false
        };
        if eliminado {
            self.elemento_seleccionado = None;
            self.validar_nivel_activo();
            self.registrar_mensaje("Elemento eliminado del mapa.");
        }
        eliminado
    }

    pub fn deshacer_mapa(&mut self) -> bool {
        let Some(actual) = self.nivel_activo().map(|n| n.mapa.clone()) else {
            return false;
        };
        let Some(anterior) = self.historial_mapa.deshacer(actual) else {
            return false;
        };
        if let Some(nivel) = self.nivel_activo_mut() {
            nivel.mapa = anterior;
            nivel.modificado = true;
        }
        self.elemento_seleccionado = None;
        self.validar_nivel_activo();
        true
    }

    pub fn rehacer_mapa(&mut self) -> bool {
        let Some(actual) = self.nivel_activo().map(|n| n.mapa.clone()) else {
            return false;
        };
        let Some(siguiente) = self.historial_mapa.rehacer(actual) else {
            return false;
        };
        if let Some(nivel) = self.nivel_activo_mut() {
            nivel.mapa = siguiente;
            nivel.modificado = true;
            self.elemento_seleccionado = None;
        }
        self.validar_nivel_activo();
        true
    }

    // ---------------------------------------------------------------------
    // Edición de contenido narrativo y personajes
    // ---------------------------------------------------------------------

    pub fn agregar_o_actualizar_personaje(
        &mut self,
        id: &str,
        idioma: Idioma,
        sprite: &str,
        tono: Option<f64>,
        velocidad: Option<f64>,
    ) -> Result<(), String> {
        let id_limpio = normalizar_id(id);
        let nivel = self
            .nivel_activo_mut()
            .ok_or_else(|| "no hay un nivel activo".to_string())?;
        let voz = if tono.is_some() || velocidad.is_some() {
            Some(crate::dominio::contenido::AjusteDeVoz { tono, velocidad })
        } else {
            None
        };
        nivel.contenido.meta.personajes.insert(
            id_limpio,
            Personaje {
                idioma,
                sprite: sprite.trim().to_string(),
                voz,
            },
        );
        nivel.modificado = true;
        self.validar_nivel_activo();
        Ok(())
    }

    pub fn agregar_o_actualizar_plano(
        &mut self,
        nombre: &str,
        plano: PlanoDeCamara,
    ) -> Result<(), String> {
        let nombre_limpio = normalizar_id(nombre);
        let nivel = self
            .nivel_activo_mut()
            .ok_or_else(|| "no hay un nivel activo".to_string())?;
        let mundo = nivel.contenido.mundo.get_or_insert_with(Default::default);
        mundo.planos.insert(nombre_limpio, plano);
        nivel.modificado = true;
        self.validar_nivel_activo();
        Ok(())
    }

    pub fn contenido_activo_como_json(&self) -> Result<String, String> {
        let nivel = self
            .nivel_activo()
            .ok_or_else(|| "no hay un nivel activo".to_string())?;
        self.formato.escribir_contenido(&nivel.contenido)
    }

    pub fn aplicar_contenido_desde_json(&mut self, texto_json: &str) -> Result<(), String> {
        let nuevo_contenido = self.formato.leer_contenido(texto_json)?;
        let nivel = self
            .nivel_activo_mut()
            .ok_or_else(|| "no hay un nivel activo".to_string())?;
        nivel.contenido = nuevo_contenido;
        nivel.modificado = true;
        self.validar_nivel_activo();
        self.registrar_mensaje("Contenido JSON actualizado y validado.");
        Ok(())
    }

    // ---------------------------------------------------------------------
    // Editor básico de minijuegos
    // ---------------------------------------------------------------------

    pub fn nombre_minijuego_activo(&self) -> Option<&str> {
        self.minijuego_activo.as_deref()
    }

    pub fn minijuego_activo(&self) -> Option<&MinijuegoDelProyecto> {
        let nombre = self.minijuego_activo.as_deref()?;
        self.proyecto.as_ref()?.minijuegos.get(nombre)
    }

    pub fn seleccionar_minijuego(&mut self, nombre: &str) -> bool {
        let existe = self
            .proyecto
            .as_ref()
            .is_some_and(|p| p.minijuegos.contains_key(nombre));
        if existe {
            self.minijuego_activo = Some(nombre.to_string());
        }
        existe
    }

    pub fn crear_minijuego(
        &mut self,
        nombre: &str,
        objetivo_otorgado: &str,
        plantilla: PlantillaDeMinijuego,
    ) -> Result<String, String> {
        let nombre_norm = normalizar_nombre_de_minijuego(nombre);
        let archivo = nombre_de_archivo_de_minijuego(&nombre_norm);
        let ruta_relativa = format!("minijuegos/{archivo}");
        let codigo = generar_codigo_de_plantilla(&nombre_norm, objetivo_otorgado, plantilla);

        let raiz = self
            .proyecto
            .as_ref()
            .ok_or_else(|| "no hay ningún proyecto abierto".to_string())?
            .raiz
            .clone();

        let destino = unir_raiz(&raiz, &ruta_relativa);
        if self.archivos.existe(&destino) || self.proyecto().is_some_and(|p| p.minijuegos.contains_key(&nombre_norm)) {
            return Err(format!("Ya existe el minijuego {nombre_norm} o el archivo {ruta_relativa}."));
        }
        self.archivos.escribir_texto(&destino, &codigo)?;

        if let Some(proyecto) = &mut self.proyecto {
            proyecto
                .configuracion
                .minijuegos
                .insert(nombre_norm.clone(), ruta_relativa.clone());
            proyecto.minijuegos.insert(
                nombre_norm.clone(),
                MinijuegoDelProyecto {
                    nombre: nombre_norm.clone(),
                    ruta_relativa,
                    codigo_fuente: codigo,
                    objetivo_por_defecto: objetivo_otorgado.to_string(),
                },
            );
            self.archivos.escribir_texto(
                &unir_raiz(&raiz, ARCHIVO_DE_PROYECTO),
                &self.formato.escribir_proyecto(&proyecto.configuracion)?,
            )?;
        }

        self.minijuego_activo = Some(nombre_norm.clone());
        self.validar_nivel_activo();
        self.registrar_mensaje(format!("Minijuego \"{nombre_norm}\" creado."));
        Ok(nombre_norm)
    }

    pub fn actualizar_codigo_minijuego_activo(&mut self, nuevo_codigo: String) -> Result<(), String> {
        let nombre = self
            .minijuego_activo
            .clone()
            .ok_or_else(|| "no hay un minijuego seleccionado".to_string())?;
        let proyecto = self
            .proyecto
            .as_mut()
            .ok_or_else(|| "no hay ningún proyecto abierto".to_string())?;
        let raiz = proyecto.raiz.clone();
        let minijuego = proyecto
            .minijuegos
            .get_mut(&nombre)
            .ok_or_else(|| format!("minijuego \"{nombre}\" no encontrado"))?;
        self.archivos.escribir_texto(
            &unir_raiz(&raiz, &minijuego.ruta_relativa),
            &nuevo_codigo,
        )?;
        minijuego.codigo_fuente = nuevo_codigo;
        self.validar_nivel_activo();
        self.registrar_mensaje(format!("Minijuego \"{nombre}\" guardado."));
        Ok(())
    }

    pub fn revisar_minijuego_activo(&self) -> Vec<ProblemaDeValidacion> {
        match self.minijuego_activo() {
            Some(minijuego) => revisar_minijuego(minijuego),
            None => Vec::new(),
        }
    }

    // ---------------------------------------------------------------------
    // Assets, Validación, Pruebas en vivo y Empaquetado
    // ---------------------------------------------------------------------

    /// Escanea las carpetas de assets del nivel activo, escribe cada `assets.json` y recarga las claves.
    pub fn regenerar_assets_nivel_activo(&mut self) -> Result<ResultadoDeManifiesto, String> {
        let (raiz, carpeta_nivel, carpetas_assets) = {
            let proyecto = self
                .proyecto
                .as_ref()
                .ok_or_else(|| "no hay ningún proyecto abierto".to_string())?;
            let nivel = self
                .nivel_activo()
                .ok_or_else(|| "no hay ningún nivel activo".to_string())?;
            (
                proyecto.raiz.clone(),
                nivel.carpeta_relativa(),
                nivel.descripcion.assets.clone(),
            )
        };

        let mut combinado = ManifiestoDeAssets::default();
        let mut acumulado = ResultadoDeManifiesto::default();

        for carpeta_rel in &carpetas_assets {
            let resuelta = unir_ruta_relativa(&carpeta_nivel, carpeta_rel);
            let res = self.generar_y_guardar_manifiesto(&raiz, &resuelta)?;
            for (clave, entrada) in res.manifiesto.entradas {
                // La primera carpeta de la lista tiene prioridad (igual que escenario-engine).
                if combinado.entradas.contains_key(&clave) {
                    acumulado.advertencias.push(format!(
                        "la clave \"{clave}\" aparece en más de una carpeta de assets; se conserva la primera"
                    ));
                } else {
                    combinado.entradas.insert(clave, entrada);
                }
            }
            acumulado.errores.extend(res.errores);
            acumulado.advertencias.extend(res.advertencias);
            acumulado.resumen_animaciones.extend(res.resumen_animaciones);
        }

        if let Some(nivel) = self.nivel_activo_mut() {
            nivel.assets_combinados = combinado.clone();
        }
        // Recargar solo los manifiestos compartidos sin sustituir mapas en edición.
        let actualizadas: Vec<_> = carpetas_assets.iter()
            .map(|c| unir_ruta_relativa(&carpeta_nivel, c)).collect();
        let afectados: Vec<_> = self.proyecto().unwrap().niveles.values()
            .filter(|n| Some(n.id.as_str()) != self.id_nivel_activo())
            .filter(|n| n.descripcion.assets.iter().any(|c|
                actualizadas.contains(&unir_ruta_relativa(&n.carpeta_relativa(), c))))
            .map(|n| (n.id.clone(), n.carpeta_relativa(), n.descripcion.assets.clone()))
            .collect();
        for (id, carpeta, rutas) in afectados {
            let assets = self.leer_assets(&raiz, &carpeta, &rutas);
            if let Some(nivel) = self.proyecto_mut().and_then(|p| p.niveles.get_mut(&id)) {
                nivel.assets_combinados = assets;
            }
        }
        acumulado.manifiesto = combinado;
        self.validar_nivel_activo();
        self.registrar_mensaje(format!(
            "Manifiestos de assets regenerados ({} claves).",
            acumulado.manifiesto.entradas.len()
        ));
        Ok(acumulado)
    }

    /// Ejecuta el validador puro de Rust sobre el nivel activo y los minijuegos registrados.
    pub fn validar_nivel_activo(&mut self) -> ResultadoDeValidacion {
        let Some(proyecto) = &self.proyecto else {
            self.ultima_validacion = ResultadoDeValidacion::default();
            return self.ultima_validacion.clone();
        };
        let Some(id_nivel) = &self.nivel_activo else {
            self.ultima_validacion = ResultadoDeValidacion::default();
            return self.ultima_validacion.clone();
        };
        let Some(nivel) = proyecto.niveles.get(id_nivel) else {
            self.ultima_validacion = ResultadoDeValidacion::default();
            return self.ultima_validacion.clone();
        };

        let registrados: Vec<String> = proyecto.minijuegos.keys().cloned().collect();
        let mut resultado = validar_nivel_completo(
            &nivel.mapa,
            &nivel.contenido,
            &nivel.assets_combinados,
            &registrados,
        );
        for minijuego in proyecto.minijuegos.values() {
            resultado.problemas.extend(revisar_minijuego(minijuego));
        }

        self.ultima_validacion = resultado.clone();
        resultado
    }

    /// Inicia el servidor HTTP ligero para probar el nivel actual en el navegador.
    pub fn ejecutar_prueba(&mut self, con_depuracion: bool) -> Result<String, String> {
        self.guardar_todo()?;
        let proyecto = self
            .proyecto
            .as_ref()
            .ok_or_else(|| "no hay ningún proyecto abierto".to_string())?;
        let nivel_id = self
            .nivel_activo
            .clone()
            .unwrap_or_else(|| proyecto.configuracion.nivel_inicial.clone());

        let (html_inicio, script_host) = match super::host_web::html_propio(self.archivos.as_ref(), &proyecto.raiz) {
            Some(html) => (html.replace("./juego.ts", "/__host_prueba.js"), super::host_web::script_propio(self.archivos.as_ref(), proyecto)?),
            None => (
                generar_index_html(&proyecto.configuracion.titulo, "/__host_prueba.js"),
                generar_script_host(proyecto, "@pardalis/escenario-engine", true),
            ),
        };

        let config_servidor = ConfiguracionDeServidor {
            carpeta_proyecto: proyecto.raiz.clone(),
            carpeta_motor_local: proyecto.configuracion.ruta_motor_local.clone(),
            html_inicio,
            script_host,
            puerto_preferido: 0,
        };

        // Si ya había un servidor activo, lo reiniciamos con la configuración fresca.
        let _ = self.servidor.detener();
        let estado = self.servidor.iniciar(config_servidor)?;

        let url = if con_depuracion {
            format!("{}/?nivel={nivel_id}&depurar", estado.url_base)
        } else {
            format!("{}/?nivel={nivel_id}", estado.url_base)
        };

        let _ = self.navegador.abrir_url(&url);
        self.registrar_mensaje(format!("Servidor de pruebas activo en {url}"));
        Ok(url)
    }

    pub fn detener_prueba(&mut self) -> Result<(), String> {
        self.servidor.detener()?;
        self.registrar_mensaje("Servidor de pruebas detenido.");
        Ok(())
    }

    pub fn estado_servidor(&self) -> Option<EstadoDelServidor> {
        self.servidor.estado()
    }

    /// Empaqueta el proyecto completo listo para publicar.
    pub fn empaquetar_proyecto(
        &mut self,
        opciones: &OpcionesDeEmpaquetado,
    ) -> Result<ReporteDeEmpaquetado, String> {
        self.guardar_todo()?;
        let proyecto = self
            .proyecto
            .as_ref()
            .ok_or_else(|| "no hay ningún proyecto abierto".to_string())?;
        let reporte = empaquetar_para_publicar(
            proyecto,
            opciones,
            self.archivos.as_ref(),
            self.formato.as_ref(),
            self.comandos.as_ref(),
        )?;
        if reporte.errores.is_empty() {
            self.registrar_mensaje(format!(
                "Paquete generado en {} ({} archivos, {:.1} KB).",
                reporte.carpeta_salida,
                reporte.archivos_copiados,
                (reporte.bytes_totales as f64) / 1024.0
            ));
        } else {
            self.registrar_mensaje(format!(
                "Empaquetado detenido por {} error(es) de validación.",
                reporte.errores.len()
            ));
        }
        Ok(reporte)
    }

    /// Configura la ruta local del motor `escenario-engine` (útil para previsualizar y empaquetar).
    pub fn establecer_ruta_motor_local(&mut self, ruta: Option<String>) {
        if let Some(proyecto) = &mut self.proyecto {
            proyecto.configuracion.ruta_motor_local = ruta.filter(|r| !r.trim().is_empty());
        }
    }

    // ---------------------------------------------------------------------
    // Ayudantes internos de carga
    // ---------------------------------------------------------------------

    fn descubrir_proyecto_desde_carpeta(
        &self,
        raiz: &str,
    ) -> Result<ConfiguracionDelProyecto, String> {
        let archivos = self.archivos.listar_archivos_recursivo(raiz)?;
        let mut niveles = BTreeMap::new();
        let mut minijuegos = BTreeMap::new();

        for ruta in &archivos {
            if ruta.ends_with("/nivel.json") || ruta == "nivel.json" {
                let id = ruta
                    .strip_suffix("/nivel.json")
                    .and_then(|s| s.rsplit('/').next())
                    .unwrap_or("principal")
                    .to_string();
                niveles.insert(id, ruta.clone());
            } else if ruta.ends_with(".ts")
                && !ruta.ends_with("servidor.ts")
                && !ruta.ends_with("demo.ts")
            {
                // Detectar archivos de minijuegos (como `tortilleria.ts` en `escenario-engine/ejemplo`).
                let abs = unir_raiz(raiz, ruta);
                if let Ok(texto) = self.archivos.leer_texto(&abs) {
                    for linea in texto.lines() {
                        let Some(declaracion) = linea.trim().strip_prefix("export const ") else { continue };
                        let Some((nombre, tipo)) = declaracion.split_once(':') else { continue };
                        if tipo.split('=').next().map(str::trim) == Some("Minijuego") {
                            minijuegos.insert(nombre.trim().to_string(), ruta.clone());
                        }
                    }
                }
            }
        }

        if niveles.is_empty() {
            return Err(format!(
                "no se encontró `proyecto.escenario.json` ni ningún `nivel.json` dentro de \"{raiz}\""
            ));
        }

        let nivel_inicial = niveles.keys().next().cloned().unwrap_or_default();
        let titulo = raiz
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or("Proyecto Pardalis")
            .to_string();

        Ok(ConfiguracionDelProyecto {
            titulo,
            nivel_inicial,
            niveles,
            minijuegos,
            ruta_motor_local: None,
        })
    }

    fn cargar_nivel_desde_disco(
        &self,
        raiz: &str,
        id: &str,
        ruta_nivel_json: &str,
    ) -> Result<NivelAbierto, String> {
        let texto_desc = self
            .archivos
            .leer_texto(&unir_raiz(raiz, ruta_nivel_json))?;
        let descripcion = self.formato.leer_descripcion_de_nivel(&texto_desc)?;

        let carpeta_nivel = match ruta_nivel_json.rsplit_once('/') {
            Some((carpeta, _)) => carpeta.to_string(),
            None => ".".to_string(),
        };
        let ruta_mapa = unir_ruta_relativa(&carpeta_nivel, &descripcion.mapa);
        let ruta_contenido = unir_ruta_relativa(&carpeta_nivel, &descripcion.contenido);

        let mapa = self
            .formato
            .leer_mapa(&self.archivos.leer_texto(&unir_raiz(raiz, &ruta_mapa))?)?;
        let contenido = self
            .formato
            .leer_contenido(&self.archivos.leer_texto(&unir_raiz(raiz, &ruta_contenido))?)?;

        let assets_combinados = self.leer_assets(raiz, &carpeta_nivel, &descripcion.assets);

        Ok(NivelAbierto {
            id: id.to_string(),
            ruta_nivel_json: ruta_nivel_json.to_string(),
            descripcion,
            mapa,
            contenido,
            assets_combinados,
            modificado: false,
        })
    }

    fn leer_assets(&self, raiz: &str, carpeta_nivel: &str, carpetas: &[String]) -> ManifiestoDeAssets {
        let mut assets_combinados = ManifiestoDeAssets::default();
        for carpeta_assets in carpetas {
            let resuelta = unir_ruta_relativa(carpeta_nivel, carpeta_assets);
            let ruta_manifiesto = unir_raiz(raiz, &unir_ruta_relativa(&resuelta, "assets.json"));
            if let Ok(texto) = self.archivos.leer_texto(&ruta_manifiesto) {
                if let Ok(manifiesto) = self.formato.leer_manifiesto(&texto) {
                    for (clave, entrada) in manifiesto.entradas {
                        assets_combinados.entradas.entry(clave).or_insert(entrada);
                    }
                }
            }
        }

        assets_combinados
    }

    pub(super) fn generar_y_guardar_manifiesto(
        &self,
        raiz: &str,
        carpeta_relativa: &str,
    ) -> Result<ResultadoDeManifiesto, String> {
        let carpeta_abs = unir_raiz(raiz, carpeta_relativa);
        let encontrados = self.archivos.listar_archivos_recursivo(&carpeta_abs)?;
        let mut lista_assets = Vec::new();
        for ruta_rel in encontrados {
            let contenido_svg = if ruta_rel.to_ascii_lowercase().ends_with(".svg") {
                self.archivos
                    .leer_texto(&unir_raiz(&carpeta_abs, &ruta_rel))
                    .ok()
            } else {
                None
            };
            lista_assets.push(ArchivoDeAsset {
                ruta_relativa: ruta_rel,
                contenido_svg,
            });
        }

        let ruta_config = unir_raiz(&carpeta_abs, "assets.config.json");
        let configuracion = if self.archivos.existe(&ruta_config) {
            let texto = self.archivos.leer_texto(&ruta_config)?;
            self.formato.leer_configuracion_de_assets(&texto)?
        } else {
            ConfiguracionDeAssets::default()
        };

        let resultado = construir_manifiesto(&lista_assets, &configuracion);
        if resultado.errores.is_empty() {
            let texto_manifiesto = self.formato.escribir_manifiesto(&resultado.manifiesto)?;
            self.archivos
                .escribir_texto(&unir_raiz(&carpeta_abs, "assets.json"), &texto_manifiesto)?;
        }
        Ok(resultado)
    }
}

pub(super) fn unir_raiz(raiz: &str, relativa: &str) -> String {
    let r = raiz.trim_end_matches('/');
    let rel = relativa.trim_start_matches("./").trim_start_matches('/');
    if r.is_empty() || r == "." {
        rel.to_string()
    } else if rel.is_empty() || rel == "." {
        r.to_string()
    } else {
        format!("{r}/{rel}")
    }
}

pub(super) fn normalizar_id(texto: &str) -> String {
    let mut salida = String::new();
    for c in texto.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            salida.push(c.to_ascii_lowercase());
        } else if (c == ' ' || c == '-') && !salida.ends_with('_') && !salida.is_empty() {
            salida.push('_');
        }
    }
    let limpio = salida.trim_matches('_');
    if limpio.is_empty() {
        "nivel_1".to_string()
    } else {
        limpio.to_string()
    }
}

const SVG_JUGADOR_BASE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 110 170">
  <ellipse cx="55" cy="158" rx="34" ry="8" fill="#00000033"/>
  <rect x="30" y="75" width="50" height="72" rx="18" fill="#3b82f6"/>
  <circle cx="55" cy="46" r="28" fill="#fde68a"/>
  <circle cx="64" cy="42" r="4" fill="#1f2937"/>
  <path d="M52 56 Q62 64 70 56" stroke="#1f2937" stroke-width="3" fill="none" stroke-linecap="round"/>
</svg>
"##;

const SVG_SUELO_BASE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 2048 768">
  <rect width="2048" height="768" fill="#d8e9c8"/>
  <rect x="40" y="200" width="1960" height="520" rx="24" fill="#e9dcc2"/>
</svg>
"##;

const SVG_ARBOL_BASE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 180 260">
  <rect x="75" y="150" width="30" height="105" rx="8" fill="#8b5a2b"/>
  <circle cx="90" cy="105" r="72" fill="#4caf50"/>
  <circle cx="55" cy="120" r="42" fill="#43a047"/>
  <circle cx="128" cy="118" r="44" fill="#388e3c"/>
</svg>
"##;
