//! Herramientas compartidas entre la vista previa, el instalador y la publicación.
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

const REVISION: &str = "c928af134724edd531c09737a92b7dd239869d11";
const SHA256: &str = "da9a4cbf41a190c3bcf5e4f673be22af11eef51cef32f20c055e5cc1b9516dbf";

pub fn bun() -> Result<PathBuf, String> {
    let nombre = if cfg!(windows) { "bun.exe" } else { "bun" };
    let incluido = env::current_exe().ok().map(|p| p.with_file_name(nombre));
    let habitual = env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(|p| PathBuf::from(p).join(".bun/bin").join(nombre));
    let rutas = env::var_os("PATH").unwrap_or_default();
    incluido
        .into_iter()
        .chain(
            env::split_paths(&rutas)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(nombre)),
        )
        .chain(habitual)
        .find(|p| p.is_file())
        .ok_or_else(|| {
            "Instala Bun o coloca su binario junto al editor y vuelve a intentarlo.".into()
        })
}

pub fn validar(ruta: &str) -> Result<String, String> {
    let carpeta = fs::canonicalize(ruta).map_err(|_| "No se encuentra la carpeta del motor.")?;
    let datos =
        fs::read(carpeta.join("package.json")).map_err(|_| "Falta package.json en el motor.")?;
    let paquete: serde_json::Value =
        serde_json::from_slice(&datos).map_err(|_| "package.json inválido.")?;
    if paquete["name"] != "@pardalis/escenario-engine" || !carpeta.join("src/index.ts").is_file() {
        return Err("Selecciona la raíz del repositorio escenario-engine con src/index.ts.".into());
    }
    Ok(carpeta.to_string_lossy().into_owned())
}

fn directorio() -> Result<PathBuf, String> {
    let config = PathBuf::from(super::ruta_archivo_recientes());
    if !config.is_absolute() {
        return Err("No se encontró la carpeta de configuración del usuario.".into());
    }
    Ok(config.with_file_name("motores"))
}

pub fn instalado() -> Option<String> {
    let ruta = directorio()
        .ok()?
        .join(format!("escenario-engine-{REVISION}"));
    validar(ruta.to_str()?).ok()
}

fn ejecutar(comando: &mut Command) -> Result<(), String> {
    let salida = comando
        .output()
        .map_err(|e| format!("No se pudo iniciar Bun: {e}"))?;
    if !salida.status.success() {
        return Err(String::from_utf8_lossy(&salida.stderr)
            .chars()
            .take(600)
            .collect());
    }
    Ok(())
}

pub fn preparar(ruta: &str) -> Result<String, String> {
    let carpeta = validar(ruta)?;
    ejecutar(Command::new(bun()?).current_dir(&carpeta).args([
        "install",
        "--frozen-lockfile",
        "--ignore-scripts",
    ]))?;
    Ok(carpeta)
}

pub fn descargar() -> Result<String, String> {
    // Los dos selectores pueden solicitar el mismo motor al mismo tiempo.
    static INSTALACION: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turno = INSTALACION
        .lock()
        .map_err(|_| "Se interrumpió la descarga anterior.")?;
    if let Some(ruta) = instalado() {
        return Ok(ruta);
    }
    let base = directorio()?;
    fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    let temporal = base.join(format!(".descarga-{}", std::process::id()));
    fs::create_dir(&temporal).map_err(|e| {
        format!(
            "No se pudo iniciar la descarga en {}: {e}",
            temporal.display()
        )
    })?;
    let resultado = instalar_en(&temporal, &base);
    let _ = fs::remove_dir_all(&temporal);
    resultado
}

fn instalar_en(temporal: &Path, base: &Path) -> Result<String, String> {
    let binario = bun()?;
    ejecutar(Command::new(&binario).current_dir(temporal).args([
        "-e",
        include_str!("descargar.js"),
        REVISION,
        SHA256,
    ]))?;
    let nombre = format!("escenario-engine-{REVISION}");
    let origen = temporal.join(&nombre);
    validar(&origen.to_string_lossy())?;
    ejecutar(Command::new(binario).current_dir(&origen).args([
        "install",
        "--production",
        "--frozen-lockfile",
        "--ignore-scripts",
    ]))?;
    let destino = base.join(nombre);
    fs::rename(origen, &destino).map_err(|e| e.to_string())?;
    Ok(destino.to_string_lossy().into_owned())
}
