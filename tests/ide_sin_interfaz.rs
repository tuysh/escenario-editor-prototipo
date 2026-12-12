//! Pruebas completas del IDE sin cargar GTK, sin disco y sin red (usando adaptadores en memoria).

use escenario_editor::adaptadores::formato::FormatoJsonDeEscenario;
use escenario_editor::adaptadores::memoria::{
    ArchivosEnMemoria, EjecutorEnMemoria, MonitorDeMemoriaFijo, NavegadorEnMemoria,
    ServidorEnMemoria,
};
use escenario_editor::aplicacion::controlador::{ControladorDelIde, DependenciasDelIde};
use escenario_editor::aplicacion::empaquetar::OpcionesDeEmpaquetado;
use escenario_editor::dominio::contenido::{Idioma, PlanoDeCamara};
use escenario_editor::dominio::geometria::Punto2D;
use escenario_editor::dominio::mapa::PiezaDePaleta;
use escenario_editor::dominio::minijuego::PlantillaDeMinijuego;

fn crear_ide_en_memoria() -> ControladorDelIde {
    ControladorDelIde::nuevo(DependenciasDelIde {
        archivos: Box::new(ArchivosEnMemoria::nuevo()),
        formato: Box::new(FormatoJsonDeEscenario),
        servidor: Box::new(ServidorEnMemoria::default()),
        comandos: Box::new(EjecutorEnMemoria::default()),
        navegador: Box::new(NavegadorEnMemoria::default()),
        memoria: Box::new(MonitorDeMemoriaFijo { ram_kb: 24_576 }),
    })
}

#[test]
fn flujo_completo_crear_arrastrar_configurar_deshacer_probar_y_empaquetar_sin_gtk() {
    let mut ide = crear_ide_en_memoria();

    // 1. Crear un proyecto nuevo completamente en memoria.
    ide.crear_proyecto_nuevo("/proyecto", "Aventura del Mercado", "mercado", None)
        .expect("debe crear el proyecto inicial");

    assert!(!ide.ultima_validacion().tiene_errores());
    assert_eq!(ide.ram_actual_en_mb(), Some(24.0));

    // 2. Arrastrar y soltar piezas desde la paleta sobre el mapa.
    let ref_arbol = ide
        .soltar_pieza_en_mapa(PiezaDePaleta::DecoradoParado, Punto2D::nuevo(600.0, 420.0))
        .expect("debe insertar decorado");
    assert_eq!(ide.elemento_seleccionado(), Some(ref_arbol));

    // Asignar un asset existente al decorado recién soltado.
    if let Some(nivel) = ide.nivel_activo_mut() {
        nivel.mapa.decorado[0].asset = "arbol_base".to_string();
    }

    // Mover y redimensionar el elemento seleccionado.
    ide.registrar_punto_de_deshacer_del_mapa();
    assert!(ide.mover_elemento_seleccionado(40.0, -20.0));
    assert!(ide.redimensionar_elemento_seleccionado(180.0, 90.0));

    let rect_despues = ide
        .nivel_activo()
        .unwrap()
        .mapa
        .rectangulo_redimensionable(ref_arbol)
        .unwrap();
    assert_eq!(rect_despues.ancho, 180.0);
    assert_eq!(rect_despues.alto, 90.0);

    // Deshacer y rehacer.
    assert!(ide.deshacer_mapa());
    let rect_deshecho = ide
        .nivel_activo()
        .unwrap()
        .mapa
        .rectangulo_redimensionable(ref_arbol)
        .unwrap();
    assert_eq!(rect_deshecho.ancho, 120.0);
    assert!(ide.rehacer_mapa());
    let rect_rehecho = ide
        .nivel_activo()
        .unwrap()
        .mapa
        .rectangulo_redimensionable(ref_arbol)
        .unwrap();
    assert_eq!(rect_rehecho.ancho, 180.0);

    // 3. Configurar personajes, planos de cámara y contenido JSON.
    ide.agregar_o_actualizar_personaje("tortu", Idioma::Es, "spr_jugador", Some(0.8), Some(0.95))
        .expect("debe guardar personaje");
    ide.agregar_o_actualizar_plano(
        "plano_inicio",
        PlanoDeCamara {
            mira: "tortu".to_string(),
            distancia_en_metros: Some(6.0),
            altura_en_metros: Some(2.5),
            giro_en_grados: Some(-10.0),
        },
    )
    .expect("debe guardar plano");

    let json = ide
        .contenido_activo_como_json()
        .expect("debe serializar contenido");
    assert!(json.contains("plano_inicio"));
    ide.aplicar_contenido_desde_json(&json)
        .expect("el JSON serializado debe volver a leerse sin error");

    // 4. Crear y editar un minijuego con plantilla Pardalis.
    let nombre_mini = ide
        .crear_minijuego("fruteria", "frutas", PlantillaDeMinijuego::VoltearObjetos)
        .expect("debe crear minijuego");
    assert_eq!(nombre_mini, "Fruteria");
    assert!(ide.revisar_minijuego_activo().is_empty());

    // 5. Ejecutar prueba local en modo normal y modo depuración.
    let url_normal = ide.ejecutar_prueba(false).expect("debe iniciar servidor");
    assert_eq!(url_normal, "http://127.0.0.1:4173/?nivel=mercado");
    assert!(ide.estado_servidor().is_some());

    let url_depurar = ide
        .ejecutar_prueba(true)
        .expect("debe reiniciar en modo depuración");
    assert_eq!(url_depurar, "http://127.0.0.1:4173/?nivel=mercado&depurar");
    ide.detener_prueba().expect("debe detener el servidor");
    assert!(ide.estado_servidor().is_none());

    // 6. Empaquetar el proyecto para publicar.
    let reporte = ide
        .empaquetar_proyecto(&OpcionesDeEmpaquetado {
            carpeta_salida: "/salida-web".to_string(),
            intentar_compilar_bundle_estatico: false,
            ignorar_errores_de_validacion: false,
        })
        .expect("debe empaquetar sin error");
    assert!(
        reporte.errores.is_empty(),
        "errores inesperados al empaquetar: {:?}",
        reporte.errores
    );
    assert!(reporte.archivos_copiados >= 10);
    assert!(reporte.bytes_totales > 0);
}

#[test]
fn empaquetado_se_detiene_si_el_nivel_tiene_errores_de_validacion() {
    let mut ide = crear_ide_en_memoria();
    ide.crear_proyecto_nuevo("/proyecto_roto", "Prueba", "nivel1", None)
        .expect("crea proyecto");

    // Insertar un decorado sin asset provoca un error de validación.
    ide.soltar_pieza_en_mapa(PiezaDePaleta::DecoradoParado, Punto2D::nuevo(300.0, 300.0));
    assert!(ide.ultima_validacion().tiene_errores());

    let reporte = ide
        .empaquetar_proyecto(&OpcionesDeEmpaquetado {
            carpeta_salida: "/salida-rota".to_string(),
            intentar_compilar_bundle_estatico: false,
            ignorar_errores_de_validacion: false,
        })
        .expect("retorna reporte con errores");

    assert!(!reporte.errores.is_empty());
    assert_eq!(reporte.archivos_copiados, 0);
}

#[test]
fn crear_segundo_nivel_y_cambiar_entre_niveles_actualiza_estado() {
    let mut ide = crear_ide_en_memoria();
    ide.crear_proyecto_nuevo("/multi", "Aventura Multi", "casa", None)
        .unwrap();
    let segundo = ide.crear_nivel("barrio", "El barrio").unwrap();
    assert_eq!(segundo, "barrio");
    assert_eq!(ide.id_nivel_activo(), Some("barrio"));

    ide.seleccionar_nivel("casa").unwrap();
    assert_eq!(ide.id_nivel_activo(), Some("casa"));
}
