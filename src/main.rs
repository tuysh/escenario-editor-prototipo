//! Raíz de composición del IDE `escenario-editor`.
//!
//! Es el único archivo que instancia los adaptadores reales (`ArchivosDelDisco`,
//! `FormatoJsonDeEscenario`, `ServidorWebLigero`, `EjecutorDelSistema`,
//! `NavegadorDelSistema`, `MonitorDeMemoriaDelSistema`) y los conecta a `ControladorDelIde`.
//!
//! Soporta tanto interfaz gráfica GTK4 como subcomandos sin pantalla (`validar`, `empaquetar`, `nuevo`).

use std::env;
use std::process::ExitCode;

use escenario_editor::adaptadores::archivos::ArchivosDelDisco;
use escenario_editor::adaptadores::formato::FormatoJsonDeEscenario;
use escenario_editor::adaptadores::servidor_web::ServidorWebLigero;
use escenario_editor::adaptadores::sistema::{
    ruta_archivo_recientes, EjecutorDelSistema, MonitorDeMemoriaDelSistema, NavegadorDelSistema,
};
use escenario_editor::aplicacion::controlador::{ControladorDelIde, DependenciasDelIde};
use escenario_editor::aplicacion::empaquetar::OpcionesDeEmpaquetado;

fn construir_controlador_real() -> ControladorDelIde {
    let mut ctrl = ControladorDelIde::nuevo(DependenciasDelIde {
        archivos: Box::new(ArchivosDelDisco),
        formato: Box::new(FormatoJsonDeEscenario),
        servidor: Box::new(ServidorWebLigero::nuevo()),
        comandos: Box::new(EjecutorDelSistema),
        navegador: Box::new(NavegadorDelSistema),
        memoria: Box::new(MonitorDeMemoriaDelSistema),
    });
    ctrl.configurar_archivo_recientes(ruta_archivo_recientes());
    ctrl
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();

    if let Some(subcomando) = args.first().map(String::as_str) {
        match subcomando {
            "--ayuda" | "-h" | "ayuda" => {
                imprimir_ayuda();
                return ExitCode::SUCCESS;
            }
            "validar" => return ejecutar_validar(&args[1..]),
            "empaquetar" => return ejecutar_empaquetar(&args[1..]),
            "nuevo" => return ejecutar_nuevo(&args[1..]),
            _ => {}
        }
    }

    #[cfg(feature = "gui")]
    {
        // En Linux, inicializar GL o Vulkan puede cargar un controlador 3D entero
        // incluso para el lienzo 2D. Respetamos la elección explícita del usuario.
        #[cfg(target_os = "linux")]
        if env::var_os("GSK_RENDERER").is_none() && env::var_os("GDK_DISABLE").is_none() {
            env::set_var("GSK_RENDERER", "cairo");
            env::set_var("GDK_DISABLE", "gl,vulkan");
        }
        let mut controlador = construir_controlador_real();
        if let Some(carpeta_inicial) = args.first() {
            if let Err(err) = controlador.abrir_proyecto(carpeta_inicial) {
                eprintln!("[escenario-editor] No se pudo abrir \"{carpeta_inicial}\": {err}");
            }
        }
        let codigo = escenario_editor::adaptadores::gtk::ejecutar_aplicacion_gtk(controlador);
        if codigo == 0 {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    }

    #[cfg(not(feature = "gui"))]
    {
        eprintln!("[escenario-editor] Compilado sin interfaz GTK (feature `gui` desactivado).");
        imprimir_ayuda();
        ExitCode::SUCCESS
    }
}

fn ejecutar_validar(args: &[String]) -> ExitCode {
    let Some(carpeta) = args.first() else {
        eprintln!("Uso: escenario-editor validar <carpeta-del-proyecto>");
        return ExitCode::FAILURE;
    };
    let mut ctrl = construir_controlador_real();
    if let Err(err) = ctrl.abrir_proyecto(carpeta) {
        eprintln!("✗ Error al abrir \"{carpeta}\": {err}");
        return ExitCode::FAILURE;
    }

    let ids: Vec<String> = ctrl
        .proyecto()
        .map(|p| p.niveles.keys().cloned().collect())
        .unwrap_or_default();
    let mut hubo_errores = false;

    for id in ids {
        let _ = ctrl.seleccionar_nivel(&id);
        let res = ctrl.validar_nivel_activo();
        println!("=== Nivel: {id} ===");
        if res.problemas.is_empty() {
            println!("✓ Sin errores ni advertencias");
        } else {
            for problema in &res.problemas {
                println!("{}", problema.formatear());
            }
        }
        if res.tiene_errores() {
            hubo_errores = true;
        }
    }

    if hubo_errores {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn ejecutar_empaquetar(args: &[String]) -> ExitCode {
    if args.len() < 2 {
        eprintln!("Uso: escenario-editor empaquetar <carpeta-proyecto> <carpeta-salida>");
        return ExitCode::FAILURE;
    }
    let mut ctrl = construir_controlador_real();
    if let Err(err) = ctrl.abrir_proyecto(&args[0]) {
        eprintln!("✗ Error al abrir \"{}\": {err}", args[0]);
        return ExitCode::FAILURE;
    }

    let opciones = OpcionesDeEmpaquetado {
        carpeta_salida: args[1].clone(),
        intentar_compilar_bundle_estatico: true,
        ignorar_errores_de_validacion: false,
    };
    match ctrl.empaquetar_proyecto(&opciones) {
        Ok(reporte) if reporte.errores.is_empty() => {
            println!(
                "✓ Paquete listo en {} ({} archivos, {:.1} KB)",
                reporte.carpeta_salida,
                reporte.archivos_copiados,
                (reporte.bytes_totales as f64) / 1024.0
            );
            for adv in reporte.advertencias {
                println!("⚠ {adv}");
            }
            ExitCode::SUCCESS
        }
        Ok(reporte) => {
            for err in reporte.errores {
                eprintln!("{err}");
            }
            ExitCode::FAILURE
        }
        Err(err) => {
            eprintln!("✗ Error al empaquetar: {err}");
            ExitCode::FAILURE
        }
    }
}

fn ejecutar_nuevo(args: &[String]) -> ExitCode {
    if args.len() < 2 {
        eprintln!("Uso: escenario-editor nuevo <carpeta-destino> <titulo> [id-nivel]");
        return ExitCode::FAILURE;
    }
    let nivel = args.get(2).map(String::as_str).unwrap_or("barrio");
    let mut ctrl = construir_controlador_real();
    match ctrl.crear_proyecto_nuevo(&args[0], &args[1], nivel, None) {
        Ok(()) => {
            println!("✓ Proyecto creado en {}", args[0]);
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("✗ Error al crear proyecto: {err}");
            ExitCode::FAILURE
        }
    }
}

fn imprimir_ayuda() {
    println!(
        "escenario-editor — IDE visual liviano en Rust + GTK4 para escenario-engine (Pardalis 3.0)\n\
         \n\
         Uso:\n\
         \x20 escenario-editor [carpeta-del-proyecto]          Abre la interfaz visual GTK4\n\
         \x20 escenario-editor nuevo <carpeta> <titulo> [id]   Crea un proyecto inicial sin abrir GUI\n\
         \x20 escenario-editor validar <carpeta>               Valida todos los niveles del proyecto\n\
         \x20 escenario-editor empaquetar <proyecto> <salida>  Empaqueta el juego listo para publicar"
    );
}
