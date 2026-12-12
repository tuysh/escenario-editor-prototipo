//! Adaptadores falsos en memoria para probar el IDE completo sin disco, red ni GTK.

use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::puertos::{
    ConfiguracionDeServidor, EjecutorDeComandos, EstadoDelServidor, LanzadorDeNavegador,
    MonitorDeMemoria, RepositorioDeArchivos, SalidaDeComando, ServidorDePrueba,
};

/// Sistema de archivos completamente en memoria (thread-safe vía `RefCell` para pruebas rápidas).
#[derive(Debug, Default)]
pub struct ArchivosEnMemoria {
    archivos: RefCell<BTreeMap<String, Vec<u8>>>,
}

impl ArchivosEnMemoria {
    pub fn nuevo() -> Self {
        Self::default()
    }

    pub fn insertar_texto(&self, ruta: &str, texto: &str) {
        self.archivos
            .borrow_mut()
            .insert(normalizar_ruta(ruta), texto.as_bytes().to_vec());
    }

    pub fn lista_de_rutas(&self) -> Vec<String> {
        self.archivos.borrow().keys().cloned().collect()
    }
}

impl RepositorioDeArchivos for ArchivosEnMemoria {
    fn leer_texto(&self, ruta: &str) -> Result<String, String> {
        let bytes = self.leer_bytes(ruta)?;
        String::from_utf8(bytes).map_err(|e| format!("UTF-8 inválido en \"{ruta}\": {e}"))
    }

    fn leer_bytes(&self, ruta: &str) -> Result<Vec<u8>, String> {
        let clave = normalizar_ruta(ruta);
        self.archivos
            .borrow()
            .get(&clave)
            .cloned()
            .ok_or_else(|| format!("no existe el archivo \"{clave}\""))
    }

    fn escribir_texto(&self, ruta: &str, contenido: &str) -> Result<(), String> {
        self.escribir_bytes(ruta, contenido.as_bytes())
    }

    fn escribir_bytes(&self, ruta: &str, bytes: &[u8]) -> Result<(), String> {
        self.archivos
            .borrow_mut()
            .insert(normalizar_ruta(ruta), bytes.to_vec());
        Ok(())
    }

    fn eliminar_archivo(&self, ruta: &str) -> Result<(), String> {
        self.archivos.borrow_mut().remove(&normalizar_ruta(ruta));
        Ok(())
    }

    fn existe(&self, ruta: &str) -> bool {
        let clave = normalizar_ruta(ruta);
        let mapa = self.archivos.borrow();
        if mapa.contains_key(&clave) {
            return true;
        }
        let prefijo = format!("{clave}/");
        mapa.keys().any(|k| k.starts_with(&prefijo))
    }

    fn crear_carpeta(&self, _ruta: &str) -> Result<(), String> {
        Ok(())
    }

    fn listar_archivos_recursivo(&self, carpeta: &str) -> Result<Vec<String>, String> {
        let base = normalizar_ruta(carpeta);
        let prefijo = if base.is_empty() || base == "." {
            String::new()
        } else {
            format!("{base}/")
        };
        let mapa = self.archivos.borrow();
        let mut salida = Vec::new();
        for clave in mapa.keys() {
            if prefijo.is_empty() {
                salida.push(clave.clone());
            } else if let Some(resto) = clave.strip_prefix(&prefijo) {
                salida.push(resto.to_string());
            }
        }
        Ok(salida)
    }
}

/// Servidor de pruebas simulado en memoria.
#[derive(Debug, Default)]
pub struct ServidorEnMemoria {
    pub activo: Option<EstadoDelServidor>,
    pub ultima_configuracion: Option<ConfiguracionDeServidor>,
}

impl ServidorDePrueba for ServidorEnMemoria {
    fn iniciar(&mut self, configuracion: ConfiguracionDeServidor) -> Result<EstadoDelServidor, String> {
        let puerto = if configuracion.puerto_preferido == 0 {
            4173
        } else {
            configuracion.puerto_preferido
        };
        let estado = EstadoDelServidor {
            url_base: format!("http://127.0.0.1:{puerto}"),
            puerto,
        };
        self.ultima_configuracion = Some(configuracion);
        self.activo = Some(estado.clone());
        Ok(estado)
    }

    fn detener(&mut self) -> Result<(), String> {
        self.activo = None;
        Ok(())
    }

    fn estado(&self) -> Option<EstadoDelServidor> {
        self.activo.clone()
    }
}

/// Ejecutor de comandos simulado para pruebas sin procesos reales.
#[derive(Debug, Default)]
pub struct EjecutorEnMemoria {
    pub comandos_ejecutados: RefCell<Vec<(String, Vec<String>, String)>>,
    pub codigo_a_devolver: i32,
    pub salida_a_devolver: String,
}

impl EjecutorDeComandos for EjecutorEnMemoria {
    fn ejecutar(
        &self,
        programa: &str,
        argumentos: &[String],
        carpeta_trabajo: &str,
    ) -> Result<SalidaDeComando, String> {
        self.comandos_ejecutados.borrow_mut().push((
            programa.to_string(),
            argumentos.to_vec(),
            carpeta_trabajo.to_string(),
        ));
        Ok(SalidaDeComando {
            codigo_salida: self.codigo_a_devolver,
            salida_estandar: self.salida_a_devolver.clone(),
            salida_error: String::new(),
        })
    }
}

/// Lanzador de navegador simulado que guarda las URLs abiertas.
#[derive(Debug, Default)]
pub struct NavegadorEnMemoria {
    pub urls_abiertas: RefCell<Vec<String>>,
}

impl LanzadorDeNavegador for NavegadorEnMemoria {
    fn abrir_url(&self, url: &str) -> Result<(), String> {
        self.urls_abiertas.borrow_mut().push(url.to_string());
        Ok(())
    }
}

/// Monitor de memoria fijo para pruebas.
#[derive(Debug, Clone, Copy)]
pub struct MonitorDeMemoriaFijo {
    pub ram_kb: u64,
}

impl MonitorDeMemoria for MonitorDeMemoriaFijo {
    fn ram_actual_en_kb(&self) -> Option<u64> {
        Some(self.ram_kb)
    }
}

fn normalizar_ruta(ruta: &str) -> String {
    let mut partes: Vec<&str> = Vec::new();
    let es_absoluta = ruta.starts_with('/');
    let normalizada = ruta.replace('\\', "/");
    for segmento in normalizada.split('/') {
        match segmento {
            "" | "." => {}
            ".." => {
                partes.pop();
            }
            otro => partes.push(otro),
        }
    }
    let unida = partes.join("/");
    if es_absoluta {
        format!("/{unida}")
    } else {
        unida
    }
}
