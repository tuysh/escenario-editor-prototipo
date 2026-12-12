//! Pruebas de compatibilidad con los niveles reales de `escenario-engine` y el servidor HTTP ligero.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;

use escenario_editor::adaptadores::archivos::ArchivosDelDisco;
use escenario_editor::adaptadores::formato::FormatoJsonDeEscenario;
use escenario_editor::adaptadores::memoria::{
    EjecutorEnMemoria, MonitorDeMemoriaFijo, NavegadorEnMemoria,
};
use escenario_editor::adaptadores::servidor_web::ServidorWebLigero;
use escenario_editor::aplicacion::controlador::{ControladorDelIde, DependenciasDelIde};
use escenario_editor::puertos::{ConfiguracionDeServidor, ServidorDePrueba};

#[test]
fn abre_y_valida_los_niveles_reales_de_ejemplo_del_motor_si_estan_disponibles() {
    let ruta_ejemplo = "/home/antigravity/PardalisEdu/escenario-engine/ejemplo";
    if !Path::new(ruta_ejemplo).exists() {
        return;
    }

    let mut ide = ControladorDelIde::nuevo(DependenciasDelIde {
        archivos: Box::new(ArchivosDelDisco),
        formato: Box::new(FormatoJsonDeEscenario),
        servidor: Box::new(ServidorWebLigero::nuevo()),
        comandos: Box::new(EjecutorEnMemoria::default()),
        navegador: Box::new(NavegadorEnMemoria::default()),
        memoria: Box::new(MonitorDeMemoriaFijo { ram_kb: 16_384 }),
    });

    ide.abrir_proyecto(ruta_ejemplo)
        .expect("debe descubrir casa, barrio y Tortilleria desde ejemplo/");

    let proyecto = ide.proyecto().expect("proyecto abierto");
    assert!(proyecto.niveles.contains_key("casa"));
    assert!(proyecto.niveles.contains_key("barrio"));
    assert!(proyecto.minijuegos.contains_key("Tortilleria"));

    for id in ["casa", "barrio"] {
        ide.seleccionar_nivel(id).expect("selecciona nivel real");
        let validacion = ide.validar_nivel_activo();
        let errores: Vec<String> = validacion.errores().map(|e| e.formatear()).collect();
        assert!(
            errores.is_empty(),
            "errores inesperados al validar el nivel real `{id}`: {errores:?}"
        );
    }
}

#[test]
fn servidor_web_ligero_sirve_inicio_y_bloquea_rutas_con_doble_punto() {
    let mut servidor = ServidorWebLigero::nuevo();
    let estado = servidor
        .iniciar(ConfiguracionDeServidor {
            carpeta_proyecto: env!("CARGO_MANIFEST_DIR").to_string(),
            carpeta_motor_local: None,
            html_inicio: "<html><body>OK-PARDALIS</body></html>".to_string(),
            script_host: "console.log('host');".to_string(),
            puerto_preferido: 0,
        })
        .expect("debe iniciar el servidor HTTP en un puerto libre");

    // Petición a `/`
    let respuesta_inicio = peticion_http(estado.puerto, "GET / HTTP/1.1\r\nHost: localhost\r\n\r\n");
    assert!(respuesta_inicio.contains("200 OK"));
    assert!(respuesta_inicio.contains("OK-PARDALIS"));

    // Petición a `/__host_prueba.js`
    let respuesta_js = peticion_http(
        estado.puerto,
        "GET /__host_prueba.js HTTP/1.1\r\nHost: localhost\r\n\r\n",
    );
    assert!(respuesta_js.contains("200 OK"));
    assert!(respuesta_js.contains("console.log('host');"));

    // Bloqueo de path traversal `..`
    let respuesta_traversal = peticion_http(
        estado.puerto,
        "GET /../etc/passwd HTTP/1.1\r\nHost: localhost\r\n\r\n",
    );
    assert!(respuesta_traversal.contains("400 Bad Request"));

    servidor.detener().expect("debe detenerse limpiamente");
    assert!(servidor.estado().is_none());
}

fn peticion_http(puerto: u16, solicitud: &str) -> String {
    let mut flujo = TcpStream::connect(("127.0.0.1", puerto)).expect("conecta al servidor local");
    flujo.write_all(solicitud.as_bytes()).expect("envía petición");
    let mut salida = String::new();
    let _ = flujo.read_to_string(&mut salida);
    salida
}
