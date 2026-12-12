//! Caso de uso de empaquetado para publicar un proyecto de escenario-engine.
//!
//! Valida niveles y minijuegos, copia únicamente los archivos necesarios (omitiendo `.bocetos/`
//! y archivos ocultos), genera el host web (`index.html`, `juego.ts`, `package.json`, `servidor.ts`)
//! y, si el usuario lo solicita y Bun está disponible, compila un bundle estático listo para subir.

use std::collections::BTreeSet;

use crate::aplicacion::host_web::{
    generar_index_html, generar_package_json_publicacion, generar_script_host,
    generar_servidor_bun_publicacion,
};
use crate::dominio::minijuego::revisar_minijuego;
use crate::dominio::proyecto::{unir_ruta_relativa, Proyecto};
use crate::dominio::validacion::{validar_nivel_completo, ProblemaDeValidacion, Severidad};
use crate::puertos::{EjecutorDeComandos, FormatoDeArchivos, RepositorioDeArchivos};

/// Opciones del proceso de empaquetado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpcionesDeEmpaquetado {
    pub carpeta_salida: String,
    pub intentar_compilar_bundle_estatico: bool,
    pub ignorar_errores_de_validacion: bool,
}

/// Resumen devuelto al finalizar el empaquetado.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReporteDeEmpaquetado {
    pub carpeta_salida: String,
    pub archivos_copiados: usize,
    pub bytes_totales: usize,
    pub bundle_estatico_generado: bool,
    pub errores: Vec<String>,
    pub advertencias: Vec<String>,
}

/// Empaqueta el proyecto completo en `opciones.carpeta_salida`.
pub fn empaquetar_para_publicar(
    proyecto: &Proyecto,
    opciones: &OpcionesDeEmpaquetado,
    archivos: &dyn RepositorioDeArchivos,
    formato: &dyn FormatoDeArchivos,
    comandos: &dyn EjecutorDeComandos,
) -> Result<ReporteDeEmpaquetado, String> {
    let mut reporte = ReporteDeEmpaquetado {
        carpeta_salida: opciones.carpeta_salida.clone(),
        ..ReporteDeEmpaquetado::default()
    };

    let nombres_minijuegos: Vec<String> = proyecto.minijuegos.keys().cloned().collect();

    // 1. Validar todos los niveles y minijuegos antes de exportar.
    for (id_nivel, nivel) in &proyecto.niveles {
        let validacion = validar_nivel_completo(
            &nivel.mapa,
            &nivel.contenido,
            &nivel.assets_combinados,
            &nombres_minijuegos,
        );
        for problema in validacion.problemas {
            clasificar_problema(id_nivel, &problema, &mut reporte);
        }
    }

    for minijuego in proyecto.minijuegos.values() {
        for problema in revisar_minijuego(minijuego) {
            clasificar_problema(&minijuego.nombre, &problema, &mut reporte);
        }
    }

    if !reporte.errores.is_empty() && !opciones.ignorar_errores_de_validacion {
        return Ok(reporte);
    }

    if opciones.carpeta_salida.trim_end_matches('/') == proyecto.raiz.trim_end_matches('/') {
        return Err("Elige una carpeta de publicación distinta del proyecto.".into());
    }
    let html_propio = super::host_web::html_propio(archivos, &proyecto.raiz);

    // 2. Crear carpeta de salida y copiar niveles + carpetas de assets compartidas.
    archivos.crear_carpeta(&opciones.carpeta_salida)?;

    let mut carpetas_a_copiar: BTreeSet<String> = BTreeSet::new();
    for nivel in proyecto.niveles.values() {
        let carpeta_nivel = nivel.carpeta_relativa();
        carpetas_a_copiar.insert(carpeta_nivel.clone());
        for carpeta_assets in &nivel.descripcion.assets {
            let resuelta = unir_ruta_relativa(&carpeta_nivel, carpeta_assets);
            carpetas_a_copiar.insert(resuelta);
        }
    }

    if html_propio.is_some() {
        for carpeta in ["interfaz", "minijuegos"] {
            if archivos.existe(&unir_con_raiz(&proyecto.raiz, carpeta)) {
                carpetas_a_copiar.insert(carpeta.to_string());
            }
        }
    }

    let mut rutas_ya_escritas: BTreeSet<String> = BTreeSet::new();

    // Escribir primero el estado actual en memoria de los niveles (nivel.json, mapa.tmj, contenido.json).
    for nivel in proyecto.niveles.values() {
        // Conservar campos de Tiled y del motor que el editor aún no representa.
        if !nivel.modificado && nivel.carpeta_relativa() != "." {
            continue;
        }
        let texto_desc = formato.escribir_descripcion_de_nivel(&nivel.descripcion)?;
        escribir_archivo_en_paquete(
            archivos,
            &opciones.carpeta_salida,
            &nivel.ruta_nivel_json,
            texto_desc.as_bytes(),
            &mut rutas_ya_escritas,
            &mut reporte,
        )?;

        let texto_mapa = formato.escribir_mapa(&nivel.mapa)?;
        escribir_archivo_en_paquete(
            archivos,
            &opciones.carpeta_salida,
            &nivel.ruta_mapa(),
            texto_mapa.as_bytes(),
            &mut rutas_ya_escritas,
            &mut reporte,
        )?;

        let texto_contenido = formato.escribir_contenido(&nivel.contenido)?;
        escribir_archivo_en_paquete(
            archivos,
            &opciones.carpeta_salida,
            &nivel.ruta_contenido(),
            texto_contenido.as_bytes(),
            &mut rutas_ya_escritas,
            &mut reporte,
        )?;
    }

    // Copiar assets y manifiestos de cada carpeta sin incluir archivos ocultos ni bocetos.
    for carpeta_relativa in &carpetas_a_copiar {
        let origen_carpeta = unir_con_raiz(&proyecto.raiz, carpeta_relativa);
        let encontrados = archivos.listar_archivos_recursivo(&origen_carpeta)?;
        for archivo_rel in encontrados {
            if contiene_segmento_oculto(&archivo_rel) {
                continue;
            }
            let ruta_relativa_proyecto = unir_ruta_relativa(carpeta_relativa, &archivo_rel);
            if rutas_ya_escritas.contains(&ruta_relativa_proyecto) {
                continue;
            }
            let ruta_origen = unir_con_raiz(&proyecto.raiz, &ruta_relativa_proyecto);
            let bytes = archivos.leer_bytes(&ruta_origen)?;
            escribir_archivo_en_paquete(
                archivos,
                &opciones.carpeta_salida,
                &ruta_relativa_proyecto,
                &bytes,
                &mut rutas_ya_escritas,
                &mut reporte,
            )?;
        }
    }

    // 3. Escribir minijuegos del proyecto.
    for minijuego in proyecto.minijuegos.values() {
        if rutas_ya_escritas.contains(&minijuego.ruta_relativa) {
            continue;
        }
        escribir_archivo_en_paquete(
            archivos,
            &opciones.carpeta_salida,
            &minijuego.ruta_relativa,
            minijuego.codigo_fuente.as_bytes(),
            &mut rutas_ya_escritas,
            &mut reporte,
        )?;
    }

    // 4. Generar archivos web del host.
    let import_motor = "@pardalis/escenario-engine";
    let script_host = if html_propio.is_some() {
        let motor_ts = unir_con_raiz(&proyecto.raiz, "motor.ts");
        if archivos.existe(&motor_ts) {
            escribir_archivo_en_paquete(
                archivos, &opciones.carpeta_salida, "motor.ts", &archivos.leer_bytes(&motor_ts)?,
                &mut rutas_ya_escritas, &mut reporte,
            )?;
        }
        super::host_web::script_propio(archivos, proyecto)?
    } else {
        generar_script_host(proyecto, import_motor, true)
    };
    let package_json = generar_package_json_publicacion(proyecto);
    let servidor_bun = generar_servidor_bun_publicacion();

    escribir_archivo_en_paquete(
        archivos,
        &opciones.carpeta_salida,
        "juego.ts",
        script_host.as_bytes(),
        &mut rutas_ya_escritas,
        &mut reporte,
    )?;
    escribir_archivo_en_paquete(
        archivos,
        &opciones.carpeta_salida,
        "package.json",
        package_json.as_bytes(),
        &mut rutas_ya_escritas,
        &mut reporte,
    )?;
    escribir_archivo_en_paquete(
        archivos,
        &opciones.carpeta_salida,
        "servidor.ts",
        servidor_bun.as_bytes(),
        &mut rutas_ya_escritas,
        &mut reporte,
    )?;

    // 5. Intentar generar un bundle JS estático si se pidió y existe un motor local o Bun.
    let mut ruta_script_html = "./juego.ts".to_string();
    if opciones.intentar_compilar_bundle_estatico {
        if let Some(ruta_motor) = &proyecto.configuracion.ruta_motor_local {
            let args = vec![
                "-e".to_string(),
                super::host_web::COMPILADOR.to_string(),
                ruta_motor.clone(),
                "dist/juego.js".to_string(),
            ];
            match comandos.ejecutar("bun", &args, &opciones.carpeta_salida) {
                Ok(salida) if salida.codigo_salida == 0 => {
                    reporte.bundle_estatico_generado = true;
                    ruta_script_html = "./dist/juego.js".to_string();
                }
                Ok(salida) => {
                    reporte.advertencias.push(format!(
                        "No se pudo compilar bundle estático con Bun (código {}): {}",
                        salida.codigo_salida,
                        salida.salida_error.trim()
                    ));
                }
                Err(err) => {
                    reporte.advertencias.push(format!(
                        "No se pudo ejecutar Bun para compilar bundle estático ({err}); el paquete fuente quedó listo."
                    ));
                }
            }
        } else {
            reporte.advertencias.push(
                "No se configuró `rutaMotorLocal`; se exportó el paquete fuente listo para `bun install`.".to_string(),
            );
        }
    }

    let index_html = match html_propio {
        Some(html) => html.replace("./juego.ts", &ruta_script_html),
        None => generar_index_html(&proyecto.configuracion.titulo, &ruta_script_html),
    };
    escribir_archivo_en_paquete(
        archivos,
        &opciones.carpeta_salida,
        "index.html",
        index_html.as_bytes(),
        &mut rutas_ya_escritas,
        &mut reporte,
    )?;

    let readme = format!(
        "# {}\n\nPaquete generado por `escenario-editor` para publicar en web.\n\n## Cómo ejecutarlo\n\n- Si el paquete incluye `dist/juego.js`, sube toda esta carpeta a GitHub Pages, Netlify, Cloudflare Pages o cualquier servidor estático.\n- Si deseas compilarlo desde fuente:\n  ```bash\n  bun install\n  bun run dev\n  ```\n",
        proyecto.configuracion.titulo
    );
    escribir_archivo_en_paquete(
        archivos,
        &opciones.carpeta_salida,
        "README.md",
        readme.as_bytes(),
        &mut rutas_ya_escritas,
        &mut reporte,
    )?;

    Ok(reporte)
}

fn clasificar_problema(
    contexto: &str,
    problema: &ProblemaDeValidacion,
    reporte: &mut ReporteDeEmpaquetado,
) {
    let texto = format!("[{contexto}] {}", problema.formatear());
    match problema.severidad {
        Severidad::Error => reporte.errores.push(texto),
        Severidad::Advertencia => reporte.advertencias.push(texto),
    }
}

fn escribir_archivo_en_paquete(
    archivos: &dyn RepositorioDeArchivos,
    carpeta_salida: &str,
    ruta_relativa: &str,
    bytes: &[u8],
    ya_escritas: &mut BTreeSet<String>,
    reporte: &mut ReporteDeEmpaquetado,
) -> Result<(), String> {
    let destino = unir_con_raiz(carpeta_salida, ruta_relativa);
    archivos.escribir_bytes(&destino, bytes)?;
    ya_escritas.insert(ruta_relativa.to_string());
    reporte.archivos_copiados += 1;
    reporte.bytes_totales += bytes.len();
    Ok(())
}

fn unir_con_raiz(raiz: &str, relativa: &str) -> String {
    let r = raiz.trim_end_matches('/');
    let rel = relativa.trim_start_matches("./").trim_start_matches('/');
    if r.is_empty() || r == "." {
        rel.to_string()
    } else if rel.is_empty() || rel == "." {
        r.to_string()
    } else {
        format!("{r}/{rel}")
    }
}

fn contiene_segmento_oculto(ruta: &str) -> bool {
    ruta.split('/').any(|s| s.starts_with('.'))
}
