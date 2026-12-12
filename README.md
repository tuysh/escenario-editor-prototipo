# escenario-editor-prototipo

IDE visual liviano escrito en **Rust + GTK4** con **arquitectura hexagonal** para diseñar,
configurar, probar y empaquetar niveles y minijuegos de [`escenario-engine`](https://github.com/PardalisEdu/escenario-engine) (Pardalis 3.0).

## Primer inicio

El paquete de Linux x86_64 necesita GTK 4.12 o posterior y glibc 2.39 o posterior.
Extrae la carpeta completa y ejecuta `./escenario-editor`. Conserva `bun` junto al editor.
Se incluye Bun 1.4.5. Si falta, el editor busca en el PATH y en `~/.bun/bin`.

1. Crea un proyecto o abre la carpeta del juego que contiene `niveles/`. Para Escenario Uno selecciona la raíz del repositorio.
2. En **Nuevo proyecto** o **Recursos y publicación** (Alt+4), elige una opción.
   - **Descargar motor** obtiene de GitHub la revisión `c928af1` de escenario-engine 3.0.0-alfa.0, comprueba SHA-256 e instala las dependencias de ejecución. La primera descarga requiere conexión. Las siguientes reutilizan la copia en la carpeta de configuración del usuario, dentro de `escenario-editor/motores/`.
   - **Examinar** permite elegir una copia local con `package.json` y `src/index.ts`. Si acabas de clonar el motor, pulsa **Instalar dependencias**. Esta acción usa el archivo de bloqueo y omite los scripts de instalación.
3. Pulsa **Crear y abrir proyecto** o **Guardar ruta del motor**. El editor guarda la ruta absoluta en `proyecto.escenario.json`. Si cambias de equipo, vuelve a seleccionar la carpeta.
4. Pulsa **F5** para probar el nivel. El editor guarda los cambios y compila con Bun. El juego se abre en tu navegador y **Detener** cierra el servidor local.
5. Para publicar, elige una carpeta vacía fuera del proyecto y marca **Compilar bundle estático**. Comprueba que el informe indique que se compiló y que exista `dist/juego.js`.

El editor reconoce los minijuegos declarados con `export const Nombre: Minijuego = ...`.
Para proyectos con la estructura de Escenario Uno conserva el HTML que carga `src="./juego.ts"`,
`motor.ts`, `interfaz/` y `minijuegos/`. Al probar y publicar, el IDE añade los niveles y minijuegos del proyecto a los registros de Escenario Uno sin modificar el juego original. Para ejecutar el código fuente por separado, actualiza también los registros de `juego.ts` y `minijuegos/todos.ts`.
La revisión descargada por el editor puede diferir de la que declara el juego en su propio `package.json`.

## Qué incluye este prototipo

- **Ventana de Bienvenida y Proyectos Recientes:**
  - Al iniciar sin proyecto (o desde **⌂ Proyectos**) ofrece buscador de proyectos recientes, verificación de ruta disponible en disco y creación guiada de nuevos proyectos.
  - **Selectores nativos de carpeta (`FileDialog`):** elige visualmente la carpeta de destino al crear un proyecto, la ruta opcional del motor local y la carpeta de salida al empaquetar.
- **Editor visual de mapas (arrastrar y soltar) con SVG en vivo:**
  - Paleta arrastrable de piezas (`parado`, `plano`, `colgado`, `npc`, `inicioJugador`, `punto`, `zona`, `salida`, `telon`, `piso`) y dock lateral de **Assets estilo Godot**.
  - Lienzo 2D vectorial en Cairo que renderiza los `.svg` reales sobre el mapa con zoom, paneo, ajuste a cuadrícula, arrastrar y soltar desde el sistema operativo y deshacer/rehacer acotado.
  - Inspector de propiedades dinámico con miniatura SVG en vivo y selector visual desplegable de claves de `assets.json`.
- **Editor de contenido y configuración (`contenido.json`):**
  - Formularios rápidos para metadatos, jugador, acompañante, fondo, personajes y planos de cámara.
  - Editor JSON completo sincronizado y validado en tiempo real.
- **Editor básico de minijuegos:**
  - Plantillas listas que respetan los principios de Pardalis (*nunca castigar*, *nada requiere leer*, limpieza con `senal` y reloj `enCadaCuadro`).
  - Snippets de la API (`audio.decir`, `assets.animar`, `enCadaCuadro`) y revisión estática de contrato.
- **Probar el juego en vivo y depuración:**
  - Servidor HTTP/1.1 ultraliviano en Rust puro (`std::net::TcpListener`, sin Tokio ni Chromium embebido).
  - Botones **▶ Probar** y **🐞 Depurar** (`?nivel=...&depurar` para encuadrar planos con la cámara libre `C`).
- **Estudio visual de assets y empaquetado para publicar:**
  - Cuadrícula de miniaturas SVG con filtros por categoría, buscador, importación múltiple o por arrastre desde el escritorio, creación rápida de SVGs por plantilla, ajuste de FPS con vista previa animada y regeneración de `assets.json` (rechaza `.png`/`.webp`).
  - Validador completo de niveles sin navegador.
  - Empaquetador de publicación web (`index.html`, `juego.ts`, `package.json`, `servidor.ts`, niveles, assets y bundle estático opcional con Bun).

## Diseño para bajo consumo de RAM

- En Linux GTK usa Cairo por defecto para evitar cargar controladores 3D en el editor. Para preferir aceleración gráfica, inicia con `GSK_RENDERER=gl ./escenario-editor`.
- Bun termina después de compilar. El servidor mantiene el JavaScript minificado y transmite los recursos desde disco. La cuadrícula de publicación libera las miniaturas al ocultarse.
- El indicador mide la memoria residente del proceso del editor en Linux. El navegador y los procesos temporales se contabilizan aparte.
- **Sin runtimes asíncronos pesados** (solo `std::net` y `std::thread`).
- **Dibujo vectorial directo en Cairo** bajo demanda (`queue_draw()`), sin bitmaps descomprimidos permanentes.
- **Historial de deshacer/rehacer acotado** (máximo 40 pasos) y consola acotada (200 líneas).
- Indicador de **RAM actual (MB)** visible en la barra de estado.

## Arquitectura hexagonal

```text
src/
├── dominio/          Reglas puras (mapa, contenido, assets, minijuegos, validación, historial).
│                     Cero dependencias externas (sin GTK, serde, std::fs, std::net ni std::process).
├── puertos/          Contratos (traits): RepositorioDeArchivos, FormatoDeArchivos,
│                     ServidorDePrueba, EjecutorDeComandos, LanzadorDeNavegador, MonitorDeMemoria.
├── aplicacion/       Casos de uso completos (ControladorDelIde, empaquetar, host_web).
│                     Solo importa dominio/ y puertos/.
├── adaptadores/
│   ├── formato/      Lectura/escritura de .tmj y JSON (único lugar con serde/serde_json).
│   ├── archivos/     Sistema de archivos real (std::fs).
│   ├── servidor_web/ Servidor HTTP/1.1 liviano en Rust puro.
│   ├── sistema/      Comandos externos, navegador multiplataforma y monitor de RAM.
│   ├── memoria/      Adaptadores falsos en memoria para pruebas sin GUI ni disco.
│   └── gtk/          Interfaz visual GTK4 (opcional bajo el feature `gui`).
└── main.rs           Raíz de composición (modo GUI GTK4 + modo CLI sin pantalla).
```

Las reglas de dependencia se verifican automáticamente en `tests/arquitectura.rs`.

## Probar sin cargar la interfaz gráfica

Todo el núcleo del IDE (crear proyectos, arrastrar piezas, deshacer, validar, crear minijuegos, iniciar servidor y empaquetar) se prueba en milisegundos **sin GTK ni entorno gráfico**:

```bash
cargo test --no-default-features
```

Con GTK4 instalado (todas las pruebas y compilación completa):

```bash
cargo test
cargo run --release
```

### Modo CLI sin ventana

```bash
cargo run --no-default-features -- nuevo ./mi-juego "Mi Aventura" barrio
cargo run --no-default-features -- validar ./mi-juego
cargo run --no-default-features -- empaquetar ./mi-juego ./publicacion
```

También puedes abrir directamente los niveles de ejemplo de `escenario-engine`:

```bash
cargo run -- ../PardalisEdu/escenario-engine/ejemplo
```

## Interfaz y atajos

- **Mapa** (Alt+1) ajusta la vista al abrir un nivel. Usa la rueda para ampliar y **Ajustar** para volver a ver el mapa completo.
- En el **Inspector** puedes buscar por nombre o tipo, seleccionar un objeto y volver a la lista. Los botones **Paleta** e **Inspector** permiten ocultar estos paneles.
- **Contenido** (Alt+2) y **Minijuegos** (Alt+3) muestran números de línea en el editor de código. Usa **Aplicar JSON** o el botón **Guardar** del minijuego para confirmar cambios.
- **Recursos y publicación** (Alt+4) incluye filtros, configuración del motor y exportación. La búsqueda abarca todo el catálogo. Se muestran hasta 12 miniaturas en la paleta y 24 en la pestaña de recursos por página.
- **Validar** abre la consola. Puedes alternarla con Alt+6 o pulsando el contador de avisos en la barra de estado.
- Pulsa el nombre del tema en la barra inferior para cambiar entre Codely, Codely Dark y Codely Blue.

## Requisitos de GTK4 y fuente por plataforma

- **Linux (Ubuntu / Debian):** `sudo apt-get install libgtk-4-dev pkg-config fonts-jetbrains-mono`
- **macOS (Homebrew):** `brew install gtk4 pkg-config && brew install --cask font-jetbrains-mono`
- **Windows (MSYS2 UCRT64):** `pacman -S mingw-w64-ucrt-x86_64-gtk4 mingw-w64-ucrt-x86_64-pkgconf` (e instalar [JetBrains Mono](https://www.jetbrains.com/lp/mono/))

