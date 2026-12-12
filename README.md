# escenario-editor-prototipo

IDE visual liviano escrito en **Rust + GTK4** con **arquitectura hexagonal** para diseñar,
configurar, probar y empaquetar niveles y minijuegos de [`escenario-engine`](https://github.com/PardalisEdu/escenario-engine) (Pardalis 3.0).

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

- **GTK4 nativo** en lugar de Electron o WebView embebido (el juego se prueba en el navegador del sistema a través de un servidor HTTP local de pocos KB).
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

## Interfaz inspirada en IntelliJ IDEA + Codely Theme

- Layout estilo **IntelliJ IDEA New UI**: barra superior con *Run Widget* (`▶ Probar`, `🐞 Depurar`, `■`), rieles laterales colapsables (*Tool Window Stripes*), paneles redimensionables (`Paned`), pestañas de editor con subrayado Codely (`#83a598`), atajos de teclado (`Ctrl+S`, `Ctrl+Z`, `Alt+1..4`, `Alt+6`, `F5`) y medidor de RAM en la barra de estado.
- **Tema Codely** (`Codely`, `Codely Dark` y `Codely Blue` intercambiables desde la barra de estado con cero impacto en RAM).
- **Fuente predeterminada:** `JetBrains Mono` (con respaldo automático a fuente monoespaciada del sistema si no está instalada).

## Requisitos de GTK4 y fuente por plataforma

- **Linux (Ubuntu / Debian):** `sudo apt-get install libgtk-4-dev pkg-config fonts-jetbrains-mono`
- **macOS (Homebrew):** `brew install gtk4 pkg-config && brew install --cask font-jetbrains-mono`
- **Windows (MSYS2 UCRT64):** `pacman -S mingw-w64-ucrt-x86_64-gtk4 mingw-w64-ucrt-x86_64-pkgconf` (e instalar [JetBrains Mono](https://www.jetbrains.com/lp/mono/))

