//! Servidor HTTP/1.1 ultraliviano en Rust puro (`std::net::TcpListener`) para probar el juego.
//!
//! No usa Tokio ni frameworks pesados: consume solo unos pocos kilobytes de RAM,
//! bloquea cualquier ruta con `..` y sirve archivos del proyecto y del motor local.

use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::puertos::{ConfiguracionDeServidor, EstadoDelServidor, ServidorDePrueba};

/// Implementación de `ServidorDePrueba` sobre un hilo ligero en segundo plano.
#[derive(Default)]
pub struct ServidorWebLigero {
    detener_senal: Option<Arc<AtomicBool>>,
    hilo: Option<JoinHandle<()>>,
    estado_actual: Option<EstadoDelServidor>,
}

impl ServidorWebLigero {
    pub fn nuevo() -> Self {
        Self::default()
    }
}

impl Drop for ServidorWebLigero {
    fn drop(&mut self) {
        let _ = self.detener();
    }
}

impl ServidorDePrueba for ServidorWebLigero {
    fn iniciar(&mut self, configuracion: ConfiguracionDeServidor) -> Result<EstadoDelServidor, String> {
        self.detener()?;

        let direccion = format!("127.0.0.1:{}", configuracion.puerto_preferido);
        let listener = TcpListener::bind(&direccion)
            .map_err(|e| format!("no se pudo abrir el servidor local en {direccion}: {e}"))?;
        let puerto = listener
            .local_addr()
            .map_err(|e| format!("no se pudo leer el puerto local: {e}"))?
            .port();
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("no se pudo configurar el socket sin bloqueo: {e}"))?;

        let script_compilado = intentar_compilar_host_con_bun(&configuracion)
            .unwrap_or_else(|| configuracion.script_host.clone());

        let raiz_proyecto = PathBuf::from(&configuracion.carpeta_proyecto);
        let raiz_motor = configuracion.carpeta_motor_local.as_ref().map(PathBuf::from);
        let html_inicio = configuracion.html_inicio;
        let bandera = Arc::new(AtomicBool::new(false));
        let bandera_hilo = Arc::clone(&bandera);

        let hilo = thread::Builder::new()
            .name("servidor-prueba-escenario".to_string())
            .spawn(move || {
                while !bandera_hilo.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut flujo, _)) => {
                            let _ = flujo.set_nonblocking(false);
                            let _ = flujo.set_read_timeout(Some(Duration::from_secs(2)));
                            atender_peticion(
                                &mut flujo,
                                &raiz_proyecto,
                                raiz_motor.as_deref(),
                                &html_inicio,
                                &script_compilado,
                            );
                        }
                        Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(25));
                        }
                        Err(_) => break,
                    }
                }
            })
            .map_err(|e| format!("no se pudo crear el hilo del servidor de pruebas: {e}"))?;

        let estado = EstadoDelServidor {
            url_base: format!("http://127.0.0.1:{puerto}"),
            puerto,
        };
        self.detener_senal = Some(bandera);
        self.hilo = Some(hilo);
        self.estado_actual = Some(estado.clone());
        Ok(estado)
    }

    fn detener(&mut self) -> Result<(), String> {
        if let Some(bandera) = self.detener_senal.take() {
            bandera.store(true, Ordering::Relaxed);
        }
        if let Some(hilo) = self.hilo.take() {
            let _ = hilo.join();
        }
        self.estado_actual = None;
        Ok(())
    }

    fn estado(&self) -> Option<EstadoDelServidor> {
        self.estado_actual.clone()
    }
}

/// Si `bun` está disponible y el proyecto apunta a un motor local, empaqueta el host en memoria
/// una sola vez para que el navegador resuelva `three`, `zod` y los minijuegos TypeScript sin
/// mantener un proceso Node/Bun en RAM.
fn intentar_compilar_host_con_bun(config: &ConfiguracionDeServidor) -> Option<String> {
    let ruta_motor = config.carpeta_motor_local.as_ref()?;
    let entrada_motor = Path::new(ruta_motor).join("src/index.ts");
    if !entrada_motor.exists() {
        return None;
    }

    let script_con_motor = config.script_host.replace(
        "/@motor/dist/index.js",
        &entrada_motor.to_string_lossy().replace('\\', "/"),
    );

    let archivo_temporal = Path::new(&config.carpeta_proyecto).join(".escenario_host_tmp.ts");
    fs::write(&archivo_temporal, script_con_motor).ok()?;

    let salida = Command::new("bun")
        .args(["build", ".escenario_host_tmp.ts", "--target=browser"])
        .current_dir(&config.carpeta_proyecto)
        .output()
        .ok();

    let _ = fs::remove_file(&archivo_temporal);

    let salida = salida?;
    if salida.status.success() {
        String::from_utf8(salida.stdout).ok()
    } else {
        None
    }
}

fn atender_peticion(
    flujo: &mut TcpStream,
    raiz_proyecto: &Path,
    raiz_motor: Option<&Path>,
    html_inicio: &str,
    script_host: &str,
) {
    let mut buffer = [0u8; 4096];
    let Ok(leidos) = flujo.read(&mut buffer) else {
        return;
    };
    if leidos == 0 {
        return;
    }

    let solicitud = String::from_utf8_lossy(&buffer[..leidos]);
    let Some(primera_linea) = solicitud.lines().next() else {
        return;
    };
    let mut partes = primera_linea.split_whitespace();
    let metodo = partes.next().unwrap_or("");
    let ruta_cruda = partes.next().unwrap_or("/");

    if metodo != "GET" && metodo != "HEAD" {
        responder(flujo, "405 Method Not Allowed", "text/plain; charset=utf-8", b"Solo GET", metodo == "HEAD");
        return;
    }

    let ruta_sin_query = ruta_cruda.split('?').next().unwrap_or("/");
    let ruta_decodificada = decodificar_porcentaje(ruta_sin_query);

    if ruta_decodificada == "/" || ruta_decodificada == "/index.html" {
        responder(
            flujo,
            "200 OK",
            "text/html; charset=utf-8",
            html_inicio.as_bytes(),
            metodo == "HEAD",
        );
        return;
    }

    if ruta_decodificada == "/__host_prueba.js" {
        responder(
            flujo,
            "200 OK",
            "application/javascript; charset=utf-8",
            script_host.as_bytes(),
            metodo == "HEAD",
        );
        return;
    }

    let (base, relativa) = if let Some(resto) = ruta_decodificada.strip_prefix("/@motor/") {
        match raiz_motor {
            Some(motor) => (motor, resto),
            None => {
                responder(flujo, "404 Not Found", "text/plain; charset=utf-8", b"Motor local no configurado", metodo == "HEAD");
                return;
            }
        }
    } else {
        (raiz_proyecto, ruta_decodificada.trim_start_matches('/'))
    };

    let Some(archivo) = resolver_ruta_segura(base, relativa) else {
        responder(flujo, "400 Bad Request", "text/plain; charset=utf-8", b"Ruta no permitida", metodo == "HEAD");
        return;
    };

    match fs::read(&archivo) {
        Ok(bytes) => {
            let mime = tipo_mime_por_extension(&archivo);
            responder(flujo, "200 OK", mime, &bytes, metodo == "HEAD");
        }
        Err(_) => {
            responder(flujo, "404 Not Found", "text/plain; charset=utf-8", b"No encontrado", metodo == "HEAD");
        }
    }
}

fn responder(flujo: &mut TcpStream, estado: &str, tipo_contenido: &str, cuerpo: &[u8], solo_cabecera: bool) {
    let cabecera = format!(
        "HTTP/1.1 {estado}\r\nContent-Type: {tipo_contenido}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        cuerpo.len()
    );
    let _ = flujo.write_all(cabecera.as_bytes());
    if !solo_cabecera {
        let _ = flujo.write_all(cuerpo);
    }
    let _ = flujo.flush();
}

fn resolver_ruta_segura(base: &Path, relativa: &str) -> Option<PathBuf> {
    let mut salida = base.to_path_buf();
    for componente in Path::new(relativa).components() {
        match componente {
            Component::Normal(seg) => salida.push(seg),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(salida)
}

fn tipo_mime_por_extension(ruta: &Path) -> &'static str {
    match ruta
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "ts" => "application/javascript; charset=utf-8",
        "json" | "tmj" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "css" => "text/css; charset=utf-8",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "wav" => "audio/wav",
        "m4a" => "audio/mp4",
        "mp4" => "video/mp4",
        _ => "application/octet-stream",
    }
}

fn decodificar_porcentaje(texto: &str) -> String {
    let bytes = texto.as_bytes();
    let mut salida = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(valor) = u8::from_str_radix(hex, 16) {
                    salida.push(valor);
                    i += 3;
                    continue;
                }
            }
        }
        salida.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&salida).into_owned()
}
