//! Selectores nativos de carpetas y archivos con `gtk4::FileDialog` (GTK 4.10+).
//!
//! Permiten elegir visualmente la carpeta de destino al crear o empaquetar proyectos,
//! la carpeta local del motor e importar múltiples archivos de assets de forma segura.

use std::path::Path;

use gtk4::gio;
use gtk4::prelude::*;
use gtk4::{Box as GtkBox, Button, Entry, FileDialog, FileFilter, Orientation, Window};

/// Construye una fila `[ Entry (hexpand) ][ 📂 Examinar… ]` enlazada a un `FileDialog::select_folder`.
pub fn crear_selector_de_carpeta(
    ventana: &Window,
    valor_inicial: &str,
    placeholder: &str,
    titulo_dialogo: &str,
) -> (GtkBox, Entry) {
    let fila = GtkBox::new(Orientation::Horizontal, 6);

    let entrada = Entry::new();
    entrada.set_hexpand(true);
    entrada.set_text(valor_inicial);
    entrada.set_placeholder_text(Some(placeholder));

    let boton = Button::with_label("📂 Examinar…");
    boton.set_tooltip_text(Some(titulo_dialogo));

    let ventana_ref = ventana.clone();
    let entrada_ref = entrada.clone();
    let titulo = titulo_dialogo.to_string();

    boton.connect_clicked(move |_| {
        let dialogo = FileDialog::builder().title(&titulo).modal(true).build();
        let texto_actual = entrada_ref.text().trim().to_string();
        if !texto_actual.is_empty() {
            let ruta = Path::new(&texto_actual);
            if ruta.exists() {
                let carpeta_inicial = gio::File::for_path(ruta);
                dialogo.set_initial_folder(Some(&carpeta_inicial));
            } else if let Some(padre) = ruta.parent().filter(|p| p.exists()) {
                let carpeta_inicial = gio::File::for_path(padre);
                dialogo.set_initial_folder(Some(&carpeta_inicial));
            }
        }

        let entrada_dest = entrada_ref.clone();
        dialogo.select_folder(Some(&ventana_ref), None::<&gio::Cancellable>, move |res| {
            if let Ok(archivo) = res {
                if let Some(ruta) = archivo.path() {
                    entrada_dest.set_text(&ruta.to_string_lossy());
                }
            }
        });
    });

    fila.append(&entrada);
    fila.append(&boton);
    (fila, entrada)
}

/// Abre un selector múltiple de archivos filtrado para assets válidos de `escenario-engine`.
pub fn abrir_dialogo_importar_assets<F>(ventana: &Window, al_seleccionar: F)
where
    F: Fn(Vec<String>) + 'static,
{
    let filtro = FileFilter::new();
    filtro.set_name(Some("Assets de escenario-engine (.svg, audio, .mp4)"));
    for patron in [
        "*.svg", "*.SVG", "*.mp3", "*.MP3", "*.ogg", "*.OGG", "*.wav", "*.WAV", "*.m4a", "*.M4A",
        "*.mp4", "*.MP4",
    ] {
        filtro.add_pattern(patron);
    }

    let filtro_todos = FileFilter::new();
    filtro_todos.set_name(Some("Todos los archivos"));
    filtro_todos.add_pattern("*");

    let filtros = gio::ListStore::new::<FileFilter>();
    filtros.append(&filtro);
    filtros.append(&filtro_todos);

    let dialogo = FileDialog::builder()
        .title("Importar assets al proyecto")
        .modal(true)
        .filters(&filtros)
        .default_filter(&filtro)
        .build();

    dialogo.open_multiple(Some(ventana), None::<&gio::Cancellable>, move |res| {
        if let Ok(lista) = res {
            let mut rutas = Vec::new();
            for i in 0..lista.n_items() {
                if let Some(obj) = lista.item(i) {
                    if let Ok(archivo) = obj.downcast::<gio::File>() {
                        if let Some(ruta) = archivo.path() {
                            rutas.push(ruta.to_string_lossy().into_owned());
                        }
                    }
                }
            }
            if !rutas.is_empty() {
                al_seleccionar(rutas);
            }
        }
    });
}

/// El instalador trabaja fuera del hilo de GTK y termina antes de habilitar el guardado.
pub fn selector_motor(ventana: &Window, guardar: &Button) -> (GtkBox, Entry) {
    use crate::adaptadores::sistema::motor;
    let panel = GtkBox::new(Orientation::Vertical, 6);
    let (fila, entrada) = crear_selector_de_carpeta(
        ventana,
        &motor::instalado().unwrap_or_default(),
        "Carpeta de escenario-engine",
        "Elegir motor local",
    );
    let acciones = GtkBox::new(Orientation::Horizontal, 6);
    let descargar = Button::with_label("Descargar motor");
    let preparar = Button::with_label("Instalar dependencias");
    preparar.set_tooltip_text(Some(
        "Ejecuta bun install con el archivo de bloqueo y sin scripts en la carpeta elegida",
    ));
    let estado = gtk4::Label::new(None);
    estado.set_xalign(0.0);
    estado.set_wrap(true);
    estado.set_max_width_chars(48);
    match motor::bun() {
        Ok(ruta) => {
            let version = std::process::Command::new(&ruta).arg("--version").output();
            match version {
                Ok(salida) if salida.status.success() => estado.set_text(&format!(
                    "Bun {} · Listo para compilar",
                    String::from_utf8_lossy(&salida.stdout).trim()
                )),
                _ => {
                    estado.set_text("No se pudo ejecutar Bun. Comprueba el binario y sus permisos.")
                }
            }
            estado.set_tooltip_text(Some(&ruta.to_string_lossy()));
        }
        Err(error) => estado.set_text(&error),
    }
    acciones.append(&descargar);
    acciones.append(&preparar);
    panel.append(&fila);
    panel.append(&acciones);
    panel.append(&estado);
    for (boton, descarga) in [(descargar, true), (preparar, false)] {
        let widgets = (
            panel.clone(),
            entrada.clone(),
            estado.clone(),
            guardar.clone(),
        );
        boton.connect_clicked(move |_| {
            let (panel, entrada, estado, guardar) = widgets.clone();
            let ruta = entrada.text().trim().to_owned();
            panel.set_sensitive(false);
            guardar.set_sensitive(false);
            estado.set_text(if descarga {
                "Descargando y preparando el motor…"
            } else {
                "Instalando dependencias…"
            });
            gtk4::glib::spawn_future_local(async move {
                let trabajo = gio::spawn_blocking(move || {
                    if descarga {
                        motor::descargar()
                    } else {
                        motor::preparar(&ruta)
                    }
                })
                .await;
                match trabajo {
                    Ok(Ok(ruta)) => {
                        entrada.set_text(&ruta);
                        estado.set_text("Motor listo. Confirma la selección para usarlo.");
                    }
                    Ok(Err(error)) => estado.set_text(&error),
                    Err(_) => estado.set_text("Se interrumpió la instalación."),
                }
                panel.set_sensitive(true);
                guardar.set_sensitive(true);
            });
        });
    }
    (panel, entrada)
}

pub fn leer_motor(entrada: &Entry) -> Result<Option<String>, String> {
    let texto = entrada.text();
    if texto.trim().is_empty() {
        return Ok(None);
    }
    crate::adaptadores::sistema::motor::validar(texto.trim()).map(Some)
}
