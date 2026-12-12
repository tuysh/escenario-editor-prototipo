//! Pruebas completas del IDE sin cargar GTK, sin disco y sin red (usando adaptadores en memoria).

use escenario_editor::adaptadores::formato::FormatoJsonDeEscenario;
use escenario_editor::adaptadores::memoria::{
    ArchivosEnMemoria, EjecutorEnMemoria, MonitorDeMemoriaFijo, NavegadorEnMemoria,
    ServidorEnMemoria,
};
use escenario_editor::aplicacion::controlador::{ControladorDelIde, DependenciasDelIde};
use escenario_editor::aplicacion::empaquetar::OpcionesDeEmpaquetado;
use escenario_editor::dominio::assets::{EntradaDeAsset, PlantillaSvgVisual};
use escenario_editor::dominio::contenido::{Idioma, PlanoDeCamara};
use escenario_editor::dominio::geometria::Punto2D;
use escenario_editor::dominio::mapa::{
    ModoDeColocacionDeAsset, PiezaDePaleta, ReferenciaDeElemento,
};
use escenario_editor::dominio::minijuego::PlantillaDeMinijuego;
use escenario_editor::puertos::RepositorioDeArchivos;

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

#[test]
fn historial_de_proyectos_recientes_registra_filtra_y_quita_entradas() {
    let mut ide = crear_ide_en_memoria();
    ide.configurar_archivo_recientes("/config/recientes.json");

    ide.crear_proyecto_nuevo("/aventuras/mercado", "Mercado Mágico", "mercado", None)
        .expect("debe crear primer proyecto");
    ide.crear_proyecto_nuevo("/aventuras/bosque", "Bosque Parlante", "bosque", None)
        .expect("debe crear segundo proyecto");

    assert_eq!(ide.proyectos_recientes().len(), 2);
    assert_eq!(ide.proyectos_recientes()[0].ruta, "/aventuras/bosque");
    assert_eq!(ide.filtrar_proyectos_recientes("mercado").len(), 1);

    ide.abrir_proyecto("/aventuras/mercado")
        .expect("debe reabrir el primer proyecto");
    assert_eq!(ide.proyectos_recientes().len(), 2);
    assert_eq!(ide.proyectos_recientes()[0].ruta, "/aventuras/mercado");

    ide.quitar_proyecto_reciente("/aventuras/bosque");
    assert_eq!(ide.proyectos_recientes().len(), 1);
    assert_eq!(ide.proyectos_recientes()[0].ruta, "/aventuras/mercado");
}

#[test]
fn flujo_godot_de_assets_crear_importar_animar_colocar_asignar_regenerar_y_eliminar() {
    let archivos = ArchivosEnMemoria::nuevo();
    let svg_ave = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 80 80\"><circle cx=\"40\" cy=\"40\" r=\"30\" fill=\"#fabd2f\"/></svg>";
    archivos
        .escribir_texto("/externos/ave_1.svg", svg_ave)
        .unwrap();
    archivos
        .escribir_texto("/externos/ave_2.svg", svg_ave)
        .unwrap();

    let mut ide = ControladorDelIde::nuevo(DependenciasDelIde {
        archivos: Box::new(archivos),
        formato: Box::new(FormatoJsonDeEscenario),
        servidor: Box::new(ServidorEnMemoria::default()),
        comandos: Box::new(EjecutorEnMemoria::default()),
        navegador: Box::new(NavegadorEnMemoria::default()),
        memoria: Box::new(MonitorDeMemoriaFijo { ram_kb: 24_576 }),
    });

    ide.crear_proyecto_nuevo("/juego", "Juego Visual", "plaza", None)
        .expect("debe crear proyecto");

    let clave_puesto = ide
        .crear_asset_svg_rapido(
            "Puesto Flores",
            PlantillaSvgVisual::ObjetoParado,
            "#b8bb26",
            false,
        )
        .expect("debe crear SVG rápido");
    assert_eq!(clave_puesto, "puesto_flores");

    let referencia = ide
        .colocar_asset_en_mapa(
            "puesto_flores",
            Punto2D::nuevo(420.0, 340.0),
            ModoDeColocacionDeAsset::Automatico,
        )
        .expect("debe colocar asset en mapa")
        .expect("debe devolver referencia del elemento");
    assert!(ide.leer_svg_de_asset("puesto_flores", 0).is_some());
    assert!(!ide.ultima_validacion().tiene_errores());

    ide.importar_archivo_de_asset("/externos/ave_1.svg", true)
        .expect("debe importar primer cuadro");
    ide.importar_archivo_de_asset("/externos/ave_2.svg", true)
        .expect("debe importar segundo cuadro");

    let entrada_ave = ide
        .nivel_activo()
        .unwrap()
        .assets_combinados
        .entradas
        .get("ave")
        .expect("debe existir animación ave");
    assert!(matches!(entrada_ave, EntradaDeAsset::Animacion { .. }));

    ide.actualizar_fps_de_animacion("ave", 12.0)
        .expect("debe actualizar FPS");

    // Regenerar varias veces seguidas debe ser estable y conservar FPS.
    for _ in 0..3 {
        let res = ide
            .regenerar_assets_nivel_activo()
            .expect("regeneración repetida no debe fallar");
        assert!(res.errores.is_empty());
    }
    match ide
        .nivel_activo()
        .unwrap()
        .assets_combinados
        .entradas
        .get("ave")
        .unwrap()
    {
        EntradaDeAsset::Animacion { fps, .. } => assert_eq!(*fps, 12.0),
        otra => panic!("se esperaba Animacion para 'ave', se obtuvo: {otra:?}"),
    }

    ide.asignar_asset_a_seleccion("ave")
        .expect("debe reasignar asset al elemento seleccionado");
    let ReferenciaDeElemento::Decorado(id_dec) = referencia else {
        panic!("se esperaba un Decorado seleccionado, se obtuvo: {referencia:?}");
    };
    let dec = ide
        .nivel_activo()
        .unwrap()
        .mapa
        .decorado
        .iter()
        .find(|d| d.id_objeto == id_dec)
        .expect("debe existir el decorado");
    assert_eq!(dec.asset, "ave");

    let extra = ide
        .crear_asset_svg_rapido("Farol Extra", PlantillaSvgVisual::ObjetoParado, "#fe8019", false)
        .expect("debe crear SVG extra");
    ide.eliminar_asset_del_nivel(&extra)
        .expect("debe eliminar asset del nivel");
    assert!(
        !ide.nivel_activo()
            .unwrap()
            .assets_combinados
            .entradas
            .contains_key(&extra)
    );
}
