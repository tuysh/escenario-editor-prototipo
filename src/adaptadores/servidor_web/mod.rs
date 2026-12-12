//! Servidor HTTP/1.1 ultraliviano en Rust puro (`std::net::TcpListener`) para probar el juego.
//!
//! Conserva el JavaScript compilado durante la prueba y transmite los recursos desde disco.

use crate::adaptadores::sistema::motor;
use crate::aplicacion::host_web::COMPILADOR;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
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
    fn iniciar(
        &mut self,
        configuracion: ConfiguracionDeServidor,
    ) -> Result<EstadoDelServidor, String> {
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

        let script_compilado = if configuracion.carpeta_motor_local.is_some() {
            compilar(&configuracion)?
        } else if configuracion.script_host.is_empty()
            || configuracion
                .script_host
                .contains("@pardalis/escenario-engine")
        {
            return Err("En Recursos y publicación, elige o descarga el motor y guarda su ruta antes de probar.".into());
        } else {
            configuracion.script_host
        };

        let raiz_proyecto = PathBuf::from(&configuracion.carpeta_proyecto);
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
                            let _ = flujo.set_write_timeout(Some(Duration::from_secs(2)));
                            let _ = flujo.set_read_timeout(Some(Duration::from_secs(2)));
                            atender_peticion(
                                &mut flujo,
                                &raiz_proyecto,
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

fn compilar(config: &ConfiguracionDeServidor) -> Result<String, String> {
    let ruta = motor::validar(config.carpeta_motor_local.as_deref().unwrap_or_default())?;
    let mut proceso = Command::new(motor::bun()?)
        .args(["-e", COMPILADOR, &ruta])
        .current_dir(&config.carpeta_proyecto)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("No se pudo ejecutar Bun: {e}"))?;
    let escritura = proceso
        .stdin
        .take()
        .unwrap()
        .write_all(config.script_host.as_bytes());
    let salida = proceso.wait_with_output().map_err(|e| e.to_string())?;
    if !salida.status.success() {
        return Err(format!(
            "No se pudo compilar. Comprueba las dependencias del motor.\n{}",
            String::from_utf8_lossy(&salida.stderr)
        ));
    }
    escritura.map_err(|e| e.to_string())?;
    String::from_utf8(salida.stdout).map_err(|e| e.to_string())
}

fn atender_peticion(
    flujo: &mut TcpStream,
    raiz_proyecto: &Path,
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
        responder(
            flujo,
            "405 Method Not Allowed",
            "text/plain; charset=utf-8",
            b"Solo GET",
            metodo == "HEAD",
        );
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

    let relativa = ruta_decodificada.trim_start_matches('/');
    let Some(archivo) = resolver_ruta_segura(raiz_proyecto, relativa) else {
        responder(
            flujo,
            "400 Bad Request",
            "text/plain",
            b"Ruta no permitida",
            metodo == "HEAD",
        );
        return;
    };

    // Transmitir audio y vídeo con memoria acotada, incluso para archivos grandes.
    let recurso = fs::File::open(&archivo).and_then(|f| Ok((f.metadata()?, f)));
    if let Ok((meta, mut fichero)) = recurso {
        if meta.is_file() {
            let mime = tipo_mime_por_extension(&archivo);
            let cabecera = format!("HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", meta.len());
            if flujo.write_all(cabecera.as_bytes()).is_ok() && metodo == "GET" {
                let _ = std::io::copy(&mut fichero, flujo);
            }
            return;
        }
    }
    responder(
        flujo,
        "404 Not Found",
        "text/plain",
        b"No encontrado",
        metodo == "HEAD",
    );
}

fn responder(
    flujo: &mut TcpStream,
    estado: &str,
    tipo_contenido: &str,
    cuerpo: &[u8],
    solo_cabecera: bool,
) {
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
    if salida.exists()
        && !salida
            .canonicalize()
            .ok()?
            .starts_with(base.canonicalize().ok()?)
    {
        return None;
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
        "css" => "text/css; charset=utf-8",
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "ts" => "application/javascript; charset=utf-8",
        "json" | "tmj" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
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
