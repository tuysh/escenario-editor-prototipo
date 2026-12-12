//! Adaptadores de sistema operativo (Linux, Windows y macOS):
//! - Ejecución de comandos externos (`EjecutorDelSistema`).
//! - Apertura del navegador del sistema (`NavegadorDelSistema`).
//! - Lectura liviana de memoria RAM usada (`MonitorDeMemoriaDelSistema`).

pub mod motor;

use std::process::Command;

use crate::puertos::{
    EjecutorDeComandos, LanzadorDeNavegador, MonitorDeMemoria, SalidaDeComando,
};

/// Ejecuta comandos externos del sistema (como `bun`).
#[derive(Debug, Default, Clone, Copy)]
pub struct EjecutorDelSistema;

impl EjecutorDeComandos for EjecutorDelSistema {
    fn ejecutar(
        &self,
        programa: &str,
        argumentos: &[String],
        carpeta_trabajo: &str,
    ) -> Result<SalidaDeComando, String> {
        let binario = if programa == "bun" { motor::bun()? } else { programa.into() };
        let salida = Command::new(binario)
            .args(argumentos)
            .current_dir(carpeta_trabajo)
            .output()
            .map_err(|e| format!("no se pudo ejecutar \"{programa}\": {e}"))?;

        Ok(SalidaDeComando {
            codigo_salida: salida.status.code().unwrap_or(-1),
            salida_estandar: String::from_utf8_lossy(&salida.stdout).into_owned(),
            salida_error: String::from_utf8_lossy(&salida.stderr).into_owned(),
        })
    }
}

/// Abre una URL en el navegador predeterminado en Linux, macOS y Windows.
#[derive(Debug, Default, Clone, Copy)]
pub struct NavegadorDelSistema;

impl LanzadorDeNavegador for NavegadorDelSistema {
    fn abrir_url(&self, url: &str) -> Result<(), String> {
        #[cfg(target_os = "linux")]
        let resultado = Command::new("xdg-open").arg(url).spawn();

        #[cfg(target_os = "macos")]
        let resultado = Command::new("open").arg(url).spawn();

        #[cfg(target_os = "windows")]
        let resultado = Command::new("cmd").args(["/C", "start", "", url]).spawn();

        resultado
            .map(|_| ())
            .map_err(|e| format!("no se pudo abrir el navegador en {url}: {e}"))
    }
}

/// Lee la memoria RSS actual del proceso sin asignar recursos extra.
#[derive(Debug, Default, Clone, Copy)]
pub struct MonitorDeMemoriaDelSistema;

impl MonitorDeMemoria for MonitorDeMemoriaDelSistema {
    fn ram_actual_en_kb(&self) -> Option<u64> {
        #[cfg(target_os = "linux")]
        {
            let texto = std::fs::read_to_string("/proc/self/status").ok()?;
            for linea in texto.lines() {
                if let Some(resto) = linea.strip_prefix("VmRSS:") {
                    let numero = resto.split_whitespace().next()?;
                    return numero.parse::<u64>().ok();
                }
            }
            None
        }
        #[cfg(not(target_os = "linux"))]
        {
            None
        }
    }
}

/// Ruta multiplataforma donde se guarda la lista de proyectos recientes (`recientes.json`).
pub fn ruta_archivo_recientes() -> String {
    let base = {
        #[cfg(target_os = "windows")]
        {
            std::env::var("APPDATA").ok().or_else(|| std::env::var("USERPROFILE").ok())
        }
        #[cfg(target_os = "macos")]
        {
            std::env::var("HOME")
                .ok()
                .map(|h| format!("{h}/Library/Application Support"))
        }
        #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
        {
            std::env::var("XDG_CONFIG_HOME")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .or_else(|| std::env::var("HOME").ok().map(|h| format!("{h}/.config")))
        }
    }
    .unwrap_or_else(|| ".".to_string());

    format!(
        "{}/escenario-editor/recientes.json",
        base.trim_end_matches(['/', '\\'])
    )
}

/// Carpeta sugerida por defecto al elegir destino para un proyecto nuevo.
pub fn carpeta_proyectos_predeterminada() -> String {
    if let Ok(actual) = std::env::current_dir() {
        return actual.to_string_lossy().into_owned();
    }
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string())
}

