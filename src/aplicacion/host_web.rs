//! Generación de los archivos web del host (`index.html`, `juego.js`, `package.json`)
//! tanto para vista previa local como para empaquetado de publicación.

use crate::dominio::proyecto::Proyecto;

/// Genera el `index.html` responsivo y ligero compatible con tabletas y navegadores de escritorio.
pub fn generar_index_html(titulo: &str, ruta_script: &str) -> String {
    let titulo_escapado = escapar_html(titulo);
    format!(
        r#"<!doctype html>
<html lang="es">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>{titulo_escapado}</title>
    <link rel="icon" href="data:," />
    <style>
      html, body {{
        margin: 0;
        height: 100%;
        background: #20232a;
        overflow: hidden;
      }}
      #juego {{
        width: 100%;
        height: 100%;
      }}
      #bocina {{
        position: fixed;
        right: 16px;
        bottom: 16px;
        width: 56px;
        height: 56px;
        border: none;
        border-radius: 50%;
        background: #fffdf5;
        box-shadow: 0 2px 8px rgba(0, 0, 0, 0.25);
        font-size: 28px;
        cursor: pointer;
        z-index: 20;
      }}
      #aviso {{
        position: fixed;
        inset: 16px;
        margin: 0;
        padding: 16px;
        overflow: auto;
        border-radius: 8px;
        background: #fff4f4;
        color: #7a1f1f;
        font: 16px/1.5 system-ui, sans-serif;
        white-space: pre-wrap;
        z-index: 30;
      }}
    </style>
  </head>
  <body>
    <div id="juego"></div>
    <button id="bocina" type="button" hidden></button>
    <pre id="aviso" hidden></pre>
    <script type="module" src="{ruta_script}"></script>
  </body>
</html>
"#
    )
}

/// Genera el punto de entrada `juego.ts` / `juego.js` que conecta todos los niveles y minijuegos
/// del proyecto con `crearEscenario` de `@pardalis/escenario-engine`.
pub fn generar_script_host(proyecto: &Proyecto, import_motor: &str, es_typescript: bool) -> String {
    let mut importaciones = String::new();
    importaciones.push_str(&format!(
        "import {{ crearEscenario }} from '{import_motor}';\n"
    ));

    let mut nombres_minijuegos = Vec::new();
    for minijuego in proyecto.minijuegos.values() {
        let ruta = if minijuego.ruta_relativa.starts_with("./")
            || minijuego.ruta_relativa.starts_with('/')
        {
            minijuego.ruta_relativa.clone()
        } else {
            format!("./{}", minijuego.ruta_relativa)
        };
        importaciones.push_str(&format!(
            "import {{ {} }} from '{}';\n",
            minijuego.nombre, ruta
        ));
        nombres_minijuegos.push(minijuego.nombre.clone());
    }

    let mut mapa_niveles = String::from("const NIVELES = {\n");
    for (id, ruta) in &proyecto.configuracion.niveles {
        let ruta_web = if ruta.starts_with('/') {
            ruta.clone()
        } else {
            format!("./{ruta}")
        };
        mapa_niveles.push_str(&format!("  {}: '{}',\n", escapar_clave_js(id), ruta_web));
    }
    mapa_niveles.push_str("};\n");

    let mapa_minijuegos = if nombres_minijuegos.is_empty() {
        "{}".to_string()
    } else {
        format!("{{ {} }}", nombres_minijuegos.join(", "))
    };

    let clave_guardado = format!(
        "pardalis:partida:{}",
        proyecto
            .configuracion
            .titulo
            .to_ascii_lowercase()
            .replace(' ', "_")
    );

    let tipo_elemento = if es_typescript {
        "document.querySelector<HTMLElement>('#juego')"
    } else {
        "document.querySelector('#juego')"
    };
    let tipo_aviso = if es_typescript {
        "document.querySelector<HTMLElement>('#aviso')"
    } else {
        "document.querySelector('#aviso')"
    };
    let tipo_bocina = if es_typescript {
        "document.querySelector<HTMLButtonElement>('#bocina')"
    } else {
        "document.querySelector('#bocina')"
    };

    format!(
        r#"// Host generado automáticamente por escenario-editor (Pardalis 3.0).
{importaciones}
{mapa_niveles}const NIVEL_INICIAL = '{nivel_inicial}';
const CLAVE_PARTIDA = '{clave_guardado}';

const elemento = {tipo_elemento};
const aviso = {tipo_aviso};
const bocina = {tipo_bocina};

if (!elemento || !aviso) {{
  throw new Error('Falta el contenedor #juego o #aviso en index.html');
}}

function leerNivelDeUrl() {{
  const pedido = new URLSearchParams(location.search).get('nivel');
  if (pedido && Object.hasOwn(NIVELES, pedido)) return pedido;
  return NIVEL_INICIAL;
}}

function leerPartidaGuardada() {{
  try {{
    const crudo = localStorage.getItem(CLAVE_PARTIDA);
    return crudo ? JSON.parse(crudo) : undefined;
  }} catch {{
    return undefined;
  }}
}}

try {{
  const depurar = new URLSearchParams(location.search).has('depurar');
  const juego = await crearEscenario(elemento, {{
    niveles: NIVELES,
    nivel: leerNivelDeUrl(),
    proveedorDeVoz: 'navegador',
    minijuegos: {mapa_minijuegos},
    partida: depurar ? undefined : leerPartidaGuardada(),
    depurar,
  }});

  juego.on('guardar', (partida) => {{
    try {{
      localStorage.setItem(CLAVE_PARTIDA, JSON.stringify(partida));
    }} catch (err) {{
      console.warn('[host] no se pudo guardar en localStorage:', err);
    }}
  }});

  juego.on('salida', (destino) => {{
    console.log('[host] salida hacia:', destino);
  }});

  juego.on('error', (error) => {{
    console.error('[host] error del motor:', error.problemas);
  }});

  if (bocina) {{
    const pintarBocina = () => {{
      bocina.textContent = juego.silenciado ? '🔇' : '🔊';
      bocina.setAttribute('aria-label', juego.silenciado ? 'Poner el sonido' : 'Quitar el sonido');
    }};
    bocina.hidden = false;
    pintarBocina();
    bocina.addEventListener('click', () => {{
      juego.silenciado = !juego.silenciado;
      pintarBocina();
    }});
  }}

  addEventListener('pagehide', () => juego.destruir());
}} catch (error) {{
  const problemas = error instanceof Error && 'problemas' in error ? error.problemas : undefined;
  aviso.hidden = false;
  aviso.textContent = Array.isArray(problemas) ? problemas.join('\n') : String(error);
  console.error(error);
}}
"#,
        nivel_inicial = proyecto.configuracion.nivel_inicial,
    )
}

/// Genera un `package.json` listo para construir o publicar el juego con Bun o npm.
pub fn generar_package_json_publicacion(proyecto: &Proyecto) -> String {
    let nombre_paquete = normalizar_slug(&proyecto.configuracion.titulo);
    format!(
        r#"{{
  "name": "{nombre_paquete}",
  "version": "1.0.0",
  "private": true,
  "type": "module",
  "scripts": {{
    "dev": "bun run servidor.ts",
    "build": "bun build ./juego.ts --outdir ./dist --target browser --minify"
  }},
  "dependencies": {{
    "@pardalis/escenario-engine": "github:PardalisEdu/escenario-engine#c928af134724edd531c09737a92b7dd239869d11",
    "three": "^0.187.0"
  }},
  "trustedDependencies": [
    "@pardalis/escenario-engine"
  ]
}}
"#
    )
}

/// Genera un pequeño servidor `servidor.ts` (Bun) dentro del paquete exportado para probarlo fuera del IDE.
pub fn generar_servidor_bun_publicacion() -> String {
    r#"// Servidor local de pruebas para este paquete exportado. Uso: `bun run servidor.ts`
import { join } from 'node:path';
import pagina from './index.html';

const RAIZ = import.meta.dir;
const PUERTO = Number(process.env.PUERTO ?? 3000);

const servidor = Bun.serve({
  port: PUERTO,
  routes: { '/': pagina },
  async fetch(peticion) {
    const ruta = decodeURIComponent(new URL(peticion.url).pathname);
    if (ruta.split('/').includes('..')) {
      return new Response('ruta no permitida', { status: 400 });
    }
    const archivo = Bun.file(join(RAIZ, ruta));
    if (!(await archivo.exists())) {
      return new Response(`no existe ${ruta}`, { status: 404 });
    }
    return new Response(archivo);
  },
});

console.log(`Juego listo en ${servidor.url}`);
"#
    .to_string()
}

fn escapar_html(texto: &str) -> String {
    texto
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn escapar_clave_js(clave: &str) -> String {
    if clave.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && clave
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
    {
        clave.to_string()
    } else {
        format!("'{}'", clave.replace('\'', "\\'"))
    }
}

fn normalizar_slug(texto: &str) -> String {
    let mut slug = String::new();
    let mut previo_guion = false;
    for c in texto.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
            previo_guion = false;
        } else if !previo_guion && !slug.is_empty() {
            slug.push('-');
            previo_guion = true;
        }
    }
    let limpio = slug.trim_end_matches('-');
    if limpio.is_empty() {
        "aventura-pardalis".to_string()
    } else {
        limpio.to_string()
    }
}

pub const COMPILADOR: &str = include_str!("compilar.js");

/// Convención de Escenario Uno. Conserva el HTML y sus hojas de estilo.
pub fn html_propio(
    archivos: &dyn crate::puertos::RepositorioDeArchivos,
    raiz: &str,
) -> Option<String> {
    let html = archivos.leer_texto(&format!("{raiz}/index.html")).ok()?;
    (html.contains("src=\"./juego.ts\"") && archivos.existe(&format!("{raiz}/juego.ts")))
        .then_some(html)
}

/// Extiende el registro de Escenario Uno solo en la entrada de prueba o publicación.
/// El juego conserva sus rutas, configuraciones y minijuegos personalizados.
pub fn script_propio(
    archivos: &dyn crate::puertos::RepositorioDeArchivos,
    proyecto: &Proyecto,
) -> Result<String, String> {
    let mut juego = archivos.leer_texto(&format!("{}/juego.ts", proyecto.raiz))?;
    let marca = "\nconst NIVEL_INICIAL =";
    if !juego.contains("import { MINIJUEGOS } from './minijuegos/todos.ts';")
        || !juego.contains("const NIVELES = {")
    {
        return Ok(juego);
    }
    let Some(posicion) = juego.find(marca) else {
        return Ok(juego);
    };
    let literal = |s: &str| {
        format!(
            "'{}'",
            s.replace('\\', "\\\\")
                .replace('\'', "\\'")
                .replace('\r', "\\r")
                .replace('\n', "\\n")
        )
    };
    let mut registro = String::new();
    for (id, ruta) in &proyecto.configuracion.niveles {
        let clave = literal(id);
        let url = literal(&format!("./{}", ruta.trim_start_matches("./")));
        registro.push_str(&format!(
            "\nif (!Object.hasOwn(NIVELES, {clave})) Object.assign(NIVELES, {{[{clave}]: {url}}});"
        ));
    }
    for (i, mini) in proyecto.minijuegos.values().enumerate() {
        let clave = literal(&mini.nombre);
        let ruta = literal(&format!(
            "./{}",
            mini.ruta_relativa.trim_start_matches("./")
        ));
        registro.push_str(&format!("\nimport * as __ideMini{i} from {ruta};\nif (!Object.hasOwn(MINIJUEGOS, {clave})) Object.assign(MINIJUEGOS, {{[{clave}]: __ideMini{i}[{clave}]}});"));
    }
    juego.insert_str(posicion, &registro);
    Ok(juego)
}
