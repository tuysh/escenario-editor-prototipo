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
    let ruta_ejemplo = concat!(env!("CARGO_MANIFEST_DIR"), "/../escenario-engine/ejemplo");
    if !Path::new(ruta_ejemplo).exists() {
        return;
    }

    let mut ide = ide_con_disco();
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
    let respuesta_inicio =
        peticion_http(estado.puerto, "GET / HTTP/1.1\r\nHost: localhost\r\n\r\n");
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
    flujo
        .write_all(solicitud.as_bytes())
        .expect("envía petición");
    let mut salida = String::new();
    let _ = flujo.read_to_string(&mut salida);
    salida
}

fn ide_con_disco() -> ControladorDelIde {
    ControladorDelIde::nuevo(DependenciasDelIde {
        archivos: Box::new(ArchivosDelDisco),
        formato: Box::new(FormatoJsonDeEscenario),
        servidor: Box::new(ServidorWebLigero::nuevo()),
        comandos: Box::new(EjecutorEnMemoria::default()),
        navegador: Box::new(NavegadorEnMemoria::default()),
        memoria: Box::new(MonitorDeMemoriaFijo { ram_kb: 16_384 }),
    })
}

#[test]
fn escenario_uno_distingue_los_siete_minijuegos_de_la_interfaz() {
    let ruta = concat!(env!("CARGO_MANIFEST_DIR"), "/../escenario-uno");
    if !Path::new(ruta).exists() {
        return;
    }
    let mut ide = ide_con_disco();
    ide.abrir_proyecto(ruta).unwrap();
    let proyecto = ide.proyecto().unwrap();
    assert_eq!(proyecto.niveles.len(), 3);
    assert_eq!(proyecto.minijuegos.len(), 7);
    assert!(proyecto.minijuegos.contains_key("Verduleria"));
    for nivel in ["casa", "mercado", "comedor"] {
        ide.seleccionar_nivel(nivel).unwrap();
        assert_eq!(ide.validar_nivel_activo().errores().count(), 0);
    }
}

#[test]
fn probar_sin_motor_informa_el_error_y_respeta_archivos_sin_cambios() {
    let carpeta = std::env::temp_dir().join(format!("ide-sin-motor-{}", std::process::id()));
    std::fs::create_dir(&carpeta).unwrap();
    let mut ide = ide_con_disco();
    ide.crear_proyecto_nuevo(carpeta.to_str().unwrap(), "Prueba", "casa", None)
        .unwrap();
    let nivel = carpeta.join("niveles/casa/nivel.json");
    let original = format!("{}\n", std::fs::read_to_string(&nivel).unwrap());
    std::fs::write(&nivel, &original).unwrap();
    assert!(ide.ejecutar_prueba(false).unwrap_err().contains("motor"));
    assert!(ide.estado_servidor().is_none());
    assert_eq!(std::fs::read_to_string(nivel).unwrap(), original);
    std::fs::remove_dir_all(carpeta).unwrap();
}

#[test]
#[ignore = "requiere Bun 1.4.5, red y una carpeta de configuración de prueba"]
fn descarga_el_motor_y_compila_el_proyecto_inicial() {
    use escenario_editor::adaptadores::sistema::motor;
    let ruta = motor::descargar().unwrap();
    assert_eq!(motor::instalado(), Some(ruta.clone()));
    let carpeta = std::env::temp_dir().join(format!("ide con motor-{}", std::process::id()));
    std::fs::create_dir(&carpeta).unwrap();
    let mut ide = ide_con_disco();
    ide.crear_proyecto_nuevo(carpeta.to_str().unwrap(), "Prueba", "casa", Some(ruta))
        .unwrap();
    ide.ejecutar_prueba(true).unwrap();
    let puerto = ide.estado_servidor().unwrap().puerto;
    let js = peticion_http(
        puerto,
        "GET /__host_prueba.js HTTP/1.1\r\nHost: localhost\r\n\r\n",
    );
    assert!(js.contains("200 OK"));
    assert!(js.len() > 100_000);
    ide.detener_prueba().unwrap();
    std::fs::remove_dir_all(carpeta).unwrap();
}

#[test]
#[ignore = "requiere Bun, motor descargable y el repositorio hermano escenario-uno"]
fn vista_previa_de_escenario_uno_sirve_la_interfaz_y_el_codigo_compilado() {
    use escenario_editor::adaptadores::sistema::motor;
    use escenario_editor::aplicacion::host_web::html_propio;

    let raiz = concat!(env!("CARGO_MANIFEST_DIR"), "/../escenario-uno");
    let html = html_propio(&ArchivosDelDisco, raiz).unwrap();
    let mut ide = ide_con_disco();
    ide.abrir_proyecto(raiz).unwrap();
    let proyecto = ide.proyecto_mut().unwrap();
    proyecto
        .configuracion
        .niveles
        .insert("extra".into(), "niveles/extra/nivel.json".into());
    let script_host =
        escenario_editor::aplicacion::host_web::script_propio(&ArchivosDelDisco, proyecto).unwrap();
    let mut servidor = ServidorWebLigero::nuevo();
    let estado = servidor
        .iniciar(ConfiguracionDeServidor {
            carpeta_proyecto: raiz.to_string(),
            carpeta_motor_local: Some(motor::descargar().unwrap()),
            html_inicio: html.replace("./juego.ts", "/__host_prueba.js"),
            script_host,
            puerto_preferido: 0,
        })
        .unwrap();
    let pedir = |ruta: &str| {
        peticion_http(
            estado.puerto,
            &format!("GET {ruta} HTTP/1.1\r\nHost: localhost\r\n\r\n"),
        )
    };
    assert!(pedir("/?nivel=mercado").contains("interfaz/estilos.css"));
    assert!(pedir("/interfaz/estilos.css").contains("Content-Type: text/css"));
    let script = pedir("/__host_prueba.js");
    assert!(script.contains("Verduleria"));
    assert!(script.contains("niveles/extra/nivel.json"));
    assert!(pedir("/niveles/mercado/nivel.json").contains("mapa.tmj"));
    servidor.detener().unwrap();
}

#[test]
fn editar_escenario_uno_conserva_tiled_y_actualiza_recursos_compartidos() {
    use escenario_editor::dominio::assets::PlantillaSvgVisual;
    use escenario_editor::dominio::minijuego::PlantillaDeMinijuego;
    use std::fs;

    fn copiar(origen: &Path, destino: &Path) {
        fs::create_dir(destino).unwrap();
        for entrada in fs::read_dir(origen).unwrap() {
            let entrada = entrada.unwrap();
            let ruta = destino.join(entrada.file_name());
            if entrada.file_type().unwrap().is_dir() {
                copiar(&entrada.path(), &ruta);
            } else {
                fs::copy(entrada.path(), ruta).unwrap();
            }
        }
    }

    let raiz = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../escenario-uno"));
    if !raiz.exists() {
        return;
    }
    let copia = std::env::temp_dir().join(format!("ide-uno-{}", std::process::id()));
    fs::create_dir(&copia).unwrap();
    for carpeta in ["niveles", "minijuegos"] {
        copiar(&raiz.join(carpeta), &copia.join(carpeta));
    }
    let mut ide = ide_con_disco();
    ide.abrir_proyecto(copia.to_str().unwrap()).unwrap();
    for id in ["mercado", "comedor", "casa"] {
        ide.seleccionar_nivel(id).unwrap();
        let ruta = format!("niveles/{id}/mapa.tmj");
        let original = fs::read(raiz.join(&ruta)).unwrap();
        let nivel = ide.nivel_activo_mut().unwrap();
        nivel.modificado = true;
        ide.guardar_todo().unwrap();
        assert_eq!(fs::read(copia.join(&ruta)).unwrap(), original);
        let mut esperado: serde_json::Value = serde_json::from_slice(&original).unwrap();
        let nivel = ide.nivel_activo_mut().unwrap();
        let objeto = &mut nivel.mapa.decorado[0];
        objeto.rectangulo.x += 10.0;
        let capa = esperado["layers"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|c| c["name"] == "decorado")
            .unwrap();
        let cambio = capa["objects"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|o| o["id"] == objeto.id_objeto)
            .unwrap();
        cambio["x"] = objeto.rectangulo.x.into();
        nivel.modificado = true;
        ide.guardar_todo().unwrap();
        let real: serde_json::Value =
            serde_json::from_slice(&fs::read(copia.join(ruta)).unwrap()).unwrap();
        assert!(real == esperado, "se alteraron otros campos en {id}");
    }
    let crear = |ide: &mut ControladorDelIde| {
        ide.crear_asset_svg_rapido(
            "pruebaeditor",
            PlantillaSvgVisual::ObjetoParado,
            "#668833",
            true,
        )
    };
    let clave = crear(&mut ide).unwrap();
    assert!(crear(&mut ide).is_err());
    for nivel in ide.proyecto().unwrap().niveles.values() {
        assert!(nivel.assets_combinados.entradas.contains_key(&clave));
    }
    assert!(ide
        .crear_minijuego("Balero", "", PlantillaDeMinijuego::EnBlanco)
        .is_err());
    fs::remove_dir_all(copia).unwrap();
}
