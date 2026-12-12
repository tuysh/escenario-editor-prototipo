//! Analizador vectorial ligero de archivos SVG en Rust puro.
//!
//! Convierte las etiquetas SVG más comunes en `escenario-engine` (`<rect>`, `<circle>`,
//! `<ellipse>`, `<line>`, `<polyline>`, `<polygon>`, `<path>`, `<g>`) a primitivas listas
//! para dibujarse con Cairo o cualquier otro backend, sin almacenar bitmaps pesados en RAM.

/// Color RGBA normalizado en rango `[0.0, 1.0]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorSvg {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl ColorSvg {
    pub const fn rgba(r: f64, g: f64, b: f64, a: f64) -> Self {
        Self { r, g, b, a }
    }
}

/// Atributos visuales heredables de una forma SVG.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EstiloSvg {
    pub relleno: Option<ColorSvg>,
    pub trazo: Option<ColorSvg>,
    pub grosor_trazo: f64,
    pub opacidad: f64,
}

impl Default for EstiloSvg {
    fn default() -> Self {
        Self {
            relleno: Some(ColorSvg::rgba(0.0, 0.0, 0.0, 1.0)),
            trazo: None,
            grosor_trazo: 1.0,
            opacidad: 1.0,
        }
    }
}

/// Comandos de trazado `<path d="...">` convertidos a coordenadas absolutas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ComandoDeCamino {
    MoverA(f64, f64),
    LineaA(f64, f64),
    CuadraticaA(f64, f64, f64, f64),
    CubicaA(f64, f64, f64, f64, f64, f64),
    Cerrar,
}

/// Primitivas vectoriales admitidas por el visor ligero de SVG.
#[derive(Debug, Clone, PartialEq)]
pub enum FormaSvg {
    Rectangulo {
        x: f64,
        y: f64,
        ancho: f64,
        alto: f64,
        rx: f64,
    },
    Circulo {
        cx: f64,
        cy: f64,
        r: f64,
    },
    Elipse {
        cx: f64,
        cy: f64,
        rx: f64,
        ry: f64,
    },
    Linea {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
    },
    Polilinea {
        puntos: Vec<(f64, f64)>,
        cerrado: bool,
    },
    Camino {
        comandos: Vec<ComandoDeCamino>,
    },
}

/// Elemento gráfico listo para pintarse en pantalla.
#[derive(Debug, Clone, PartialEq)]
pub struct ElementoSvg {
    pub forma: FormaSvg,
    pub estilo: EstiloSvg,
}

/// Escena SVG analizada con su rectángulo `viewBox` y lista de primitivas en orden de pintado.
#[derive(Debug, Clone, PartialEq)]
pub struct EscenaSvg {
    pub min_x: f64,
    pub min_y: f64,
    pub ancho: f64,
    pub alto: f64,
    pub elementos: Vec<ElementoSvg>,
}

/// Analiza un texto SVG y extrae `viewBox` + primitivas vectoriales.
pub fn analizar_svg(contenido: &str) -> Option<EscenaSvg> {
    let limpio = quitar_comentarios_xml(contenido);
    let inicio_svg = limpio.find("<svg")?;
    let resto = &limpio[inicio_svg..];
    let fin_apertura = resto.find('>')?;
    let cabecera = &resto[..fin_apertura];

    let (min_x, min_y, ancho, alto) = leer_caja_svg(cabecera)?;
    let mut pila_estilos = vec![EstiloSvg::default()];
    let mut elementos = Vec::new();

    let mut pos = fin_apertura + 1;
    let bytes = resto.as_bytes();

    while pos < bytes.len() {
        let Some(rel_lt) = resto[pos..].find('<') else {
            break;
        };
        let inicio_tag = pos + rel_lt;
        let Some(rel_gt) = resto[inicio_tag..].find('>') else {
            break;
        };
        let fin_tag = inicio_tag + rel_gt;
        let etiqueta_bruta = resto[inicio_tag + 1..fin_tag].trim();
        pos = fin_tag + 1;

        if etiqueta_bruta.is_empty()
            || etiqueta_bruta.starts_with('?')
            || etiqueta_bruta.starts_with('!')
        {
            continue;
        }

        if let Some(cierre) = etiqueta_bruta.strip_prefix('/') {
            let nombre_cierre = cierre.trim();
            if nombre_cierre == "g" && pila_estilos.len() > 1 {
                pila_estilos.pop();
            } else if nombre_cierre == "svg" {
                break;
            }
            continue;
        }

        let autocierre = etiqueta_bruta.ends_with('/');
        let cuerpo_tag = if autocierre {
            etiqueta_bruta[..etiqueta_bruta.len() - 1].trim()
        } else {
            etiqueta_bruta
        };

        let (nombre, atributos) = dividir_nombre_y_atributos(cuerpo_tag);
        let estilo_padre = *pila_estilos.last().unwrap_or(&EstiloSvg::default());
        let estilo = aplicar_estilo_atributos(estilo_padre, atributos);

        match nombre {
            "g" => {
                if !autocierre {
                    pila_estilos.push(estilo);
                }
            }
            "rect" => {
                let x = attr_f64(atributos, "x").unwrap_or(0.0);
                let y = attr_f64(atributos, "y").unwrap_or(0.0);
                let w = attr_f64(atributos, "width").unwrap_or(0.0);
                let h = attr_f64(atributos, "height").unwrap_or(0.0);
                let rx = attr_f64(atributos, "rx")
                    .or_else(|| attr_f64(atributos, "ry"))
                    .unwrap_or(0.0);
                if w > 0.0 && h > 0.0 {
                    elementos.push(ElementoSvg {
                        forma: FormaSvg::Rectangulo {
                            x,
                            y,
                            ancho: w,
                            alto: h,
                            rx,
                        },
                        estilo,
                    });
                }
            }
            "circle" => {
                let cx = attr_f64(atributos, "cx").unwrap_or(0.0);
                let cy = attr_f64(atributos, "cy").unwrap_or(0.0);
                let r = attr_f64(atributos, "r").unwrap_or(0.0);
                if r > 0.0 {
                    elementos.push(ElementoSvg {
                        forma: FormaSvg::Circulo { cx, cy, r },
                        estilo,
                    });
                }
            }
            "ellipse" => {
                let cx = attr_f64(atributos, "cx").unwrap_or(0.0);
                let cy = attr_f64(atributos, "cy").unwrap_or(0.0);
                let rx = attr_f64(atributos, "rx").unwrap_or(0.0);
                let ry = attr_f64(atributos, "ry").unwrap_or(0.0);
                if rx > 0.0 && ry > 0.0 {
                    elementos.push(ElementoSvg {
                        forma: FormaSvg::Elipse { cx, cy, rx, ry },
                        estilo,
                    });
                }
            }
            "line" => {
                let x1 = attr_f64(atributos, "x1").unwrap_or(0.0);
                let y1 = attr_f64(atributos, "y1").unwrap_or(0.0);
                let x2 = attr_f64(atributos, "x2").unwrap_or(0.0);
                let y2 = attr_f64(atributos, "y2").unwrap_or(0.0);
                elementos.push(ElementoSvg {
                    forma: FormaSvg::Linea { x1, y1, x2, y2 },
                    estilo,
                });
            }
            "polyline" | "polygon" => {
                if let Some(pts_str) = buscar_atributo(atributos, "points") {
                    let numeros = parsear_numeros_lista(&pts_str);
                    let mut puntos = Vec::new();
                    for par in numeros.chunks_exact(2) {
                        puntos.push((par[0], par[1]));
                    }
                    if !puntos.is_empty() {
                        elementos.push(ElementoSvg {
                            forma: FormaSvg::Polilinea {
                                puntos,
                                cerrado: nombre == "polygon",
                            },
                            estilo,
                        });
                    }
                }
            }
            "path" => {
                if let Some(datos) = buscar_atributo(atributos, "d") {
                    let comandos = parsear_camino(&datos);
                    if !comandos.is_empty() {
                        elementos.push(ElementoSvg {
                            forma: FormaSvg::Camino { comandos },
                            estilo,
                        });
                    }
                }
            }
            _ => {}
        }
    }

    Some(EscenaSvg {
        min_x,
        min_y,
        ancho,
        alto,
        elementos,
    })
}

fn quitar_comentarios_xml(texto: &str) -> String {
    let mut salida = String::with_capacity(texto.len());
    let mut resto = texto;
    while let Some(inicio) = resto.find("<!--") {
        salida.push_str(&resto[..inicio]);
        let despues = &resto[inicio + 4..];
        if let Some(fin) = despues.find("-->") {
            resto = &despues[fin + 3..];
        } else {
            resto = "";
            break;
        }
    }
    salida.push_str(resto);
    salida
}

fn leer_caja_svg(cabecera: &str) -> Option<(f64, f64, f64, f64)> {
    if let Some(vb) = buscar_atributo(cabecera, "viewBox") {
        let nums = parsear_numeros_lista(&vb);
        if nums.len() >= 4 && nums[2] > 0.0 && nums[3] > 0.0 {
            return Some((nums[0], nums[1], nums[2], nums[3]));
        }
    }
    let w = attr_f64(cabecera, "width")?;
    let h = attr_f64(cabecera, "height")?;
    if w > 0.0 && h > 0.0 {
        Some((0.0, 0.0, w, h))
    } else {
        None
    }
}

fn dividir_nombre_y_atributos(cuerpo: &str) -> (&str, &str) {
    match cuerpo.find(char::is_whitespace) {
        Some(pos) => (&cuerpo[..pos], cuerpo[pos..].trim()),
        None => (cuerpo, ""),
    }
}

fn buscar_atributo(atributos: &str, nombre: &str) -> Option<String> {
    let bytes = atributos.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    while i < len {
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let inicio_clave = i;
        while i < len && bytes[i] != b'=' && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let clave = &atributos[inicio_clave..i];
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= len || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= len {
            break;
        }
        let comilla = bytes[i];
        if comilla == b'"' || comilla == b'\'' {
            i += 1;
            let inicio_val = i;
            while i < len && bytes[i] != comilla {
                i += 1;
            }
            let valor = &atributos[inicio_val..i];
            if i < len {
                i += 1;
            }
            if clave == nombre {
                return Some(valor.to_string());
            }
        } else {
            let inicio_val = i;
            while i < len && !bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            let valor = &atributos[inicio_val..i];
            if clave == nombre {
                return Some(valor.to_string());
            }
        }
    }
    None
}

fn attr_f64(atributos: &str, nombre: &str) -> Option<f64> {
    let texto = buscar_atributo(atributos, nombre)?;
    let limpio = texto.trim().trim_end_matches("px").trim();
    limpio.parse::<f64>().ok()
}

fn aplicar_estilo_atributos(mut estilo: EstiloSvg, atributos: &str) -> EstiloSvg {
    if let Some(fill) = buscar_atributo(atributos, "fill") {
        estilo.relleno = parsear_color(&fill);
    }
    if let Some(stroke) = buscar_atributo(atributos, "stroke") {
        estilo.trazo = parsear_color(&stroke);
    }
    if let Some(sw) = attr_f64(atributos, "stroke-width") {
        estilo.grosor_trazo = sw.max(0.0);
    }
    if let Some(op) = attr_f64(atributos, "opacity") {
        estilo.opacidad = op.clamp(0.0, 1.0);
    }
    if let Some(fill_op) = attr_f64(atributos, "fill-opacity") {
        if let Some(c) = &mut estilo.relleno {
            c.a *= fill_op.clamp(0.0, 1.0);
        }
    }
    estilo
}

/// Parsea colores `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb(...)`, `none` y nombres comunes.
pub fn parsear_color(texto: &str) -> Option<ColorSvg> {
    let t = texto.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("none") || t.eq_ignore_ascii_case("transparent") {
        return None;
    }

    if let Some(hex) = t.strip_prefix('#') {
        return match hex.len() {
            3 => {
                let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                Some(ColorSvg::rgba(
                    f64::from(r) / 255.0,
                    f64::from(g) / 255.0,
                    f64::from(b) / 255.0,
                    1.0,
                ))
            }
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                Some(ColorSvg::rgba(
                    f64::from(r) / 255.0,
                    f64::from(g) / 255.0,
                    f64::from(b) / 255.0,
                    1.0,
                ))
            }
            8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                Some(ColorSvg::rgba(
                    f64::from(r) / 255.0,
                    f64::from(g) / 255.0,
                    f64::from(b) / 255.0,
                    f64::from(a) / 255.0,
                ))
            }
            _ => None,
        };
    }

    if let Some(interior) = t
        .strip_prefix("rgb(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let nums = parsear_numeros_lista(interior);
        if nums.len() >= 3 {
            return Some(ColorSvg::rgba(
                (nums[0] / 255.0).clamp(0.0, 1.0),
                (nums[1] / 255.0).clamp(0.0, 1.0),
                (nums[2] / 255.0).clamp(0.0, 1.0),
                1.0,
            ));
        }
    }

    match t.to_ascii_lowercase().as_str() {
        "white" => Some(ColorSvg::rgba(1.0, 1.0, 1.0, 1.0)),
        "black" => Some(ColorSvg::rgba(0.0, 0.0, 0.0, 1.0)),
        "red" => Some(ColorSvg::rgba(0.9, 0.2, 0.2, 1.0)),
        "green" => Some(ColorSvg::rgba(0.2, 0.7, 0.3, 1.0)),
        "blue" => Some(ColorSvg::rgba(0.2, 0.4, 0.9, 1.0)),
        "yellow" => Some(ColorSvg::rgba(0.95, 0.85, 0.2, 1.0)),
        _ => None,
    }
}

fn parsear_numeros_lista(texto: &str) -> Vec<f64> {
    texto
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.trim_end_matches("px").parse::<f64>().ok())
        .collect()
}

fn parsear_camino(datos: &str) -> Vec<ComandoDeCamino> {
    enum Token {
        Letra(char),
        Numero(f64),
    }

    let mut tokens = Vec::new();
    let bytes = datos.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        let ch = bytes[i] as char;
        if ch.is_ascii_whitespace() || ch == ',' {
            i += 1;
            continue;
        }
        if ch.is_ascii_alphabetic() {
            tokens.push(Token::Letra(ch));
            i += 1;
            continue;
        }
        let inicio = i;
        if bytes[i] == b'-' || bytes[i] == b'+' {
            i += 1;
        }
        let mut vio_punto = false;
        while i < bytes.len() {
            let c = bytes[i];
            if c.is_ascii_digit() {
                i += 1;
            } else if c == b'.' && !vio_punto {
                vio_punto = true;
                i += 1;
            } else {
                break;
            }
        }
        if let Ok(num) = datos[inicio..i].parse::<f64>() {
            tokens.push(Token::Numero(num));
        } else {
            i += 1;
        }
    }

    let mut comandos = Vec::new();
    let mut cmd_actual = ' ';
    let mut idx = 0;
    let mut cur_x = 0.0;
    let mut cur_y = 0.0;
    let mut start_x = 0.0;
    let mut start_y = 0.0;

    while idx < tokens.len() {
        if let Token::Letra(letra) = tokens[idx] {
            cmd_actual = letra;
            idx += 1;
            if cmd_actual == 'Z' || cmd_actual == 'z' {
                comandos.push(ComandoDeCamino::Cerrar);
                cur_x = start_x;
                cur_y = start_y;
                continue;
            }
        }

        let leer_num = |pos: &mut usize| -> Option<f64> {
            match tokens.get(*pos) {
                Some(Token::Numero(n)) => {
                    *pos += 1;
                    Some(*n)
                }
                _ => None,
            }
        };

        match cmd_actual {
            'M' | 'm' => {
                let Some(nx) = leer_num(&mut idx) else { break };
                let Some(ny) = leer_num(&mut idx) else { break };
                if cmd_actual == 'm' {
                    cur_x += nx;
                    cur_y += ny;
                    cmd_actual = 'l';
                } else {
                    cur_x = nx;
                    cur_y = ny;
                    cmd_actual = 'L';
                }
                start_x = cur_x;
                start_y = cur_y;
                comandos.push(ComandoDeCamino::MoverA(cur_x, cur_y));
            }
            'L' | 'l' => {
                let Some(nx) = leer_num(&mut idx) else { break };
                let Some(ny) = leer_num(&mut idx) else { break };
                if cmd_actual == 'l' {
                    cur_x += nx;
                    cur_y += ny;
                } else {
                    cur_x = nx;
                    cur_y = ny;
                }
                comandos.push(ComandoDeCamino::LineaA(cur_x, cur_y));
            }
            'H' | 'h' => {
                let Some(nx) = leer_num(&mut idx) else { break };
                if cmd_actual == 'h' {
                    cur_x += nx;
                } else {
                    cur_x = nx;
                }
                comandos.push(ComandoDeCamino::LineaA(cur_x, cur_y));
            }
            'V' | 'v' => {
                let Some(ny) = leer_num(&mut idx) else { break };
                if cmd_actual == 'v' {
                    cur_y += ny;
                } else {
                    cur_y = ny;
                }
                comandos.push(ComandoDeCamino::LineaA(cur_x, cur_y));
            }
            'Q' | 'q' => {
                let Some(cx) = leer_num(&mut idx) else { break };
                let Some(cy) = leer_num(&mut idx) else { break };
                let Some(nx) = leer_num(&mut idx) else { break };
                let Some(ny) = leer_num(&mut idx) else { break };
                let (ax, ay, bx, by) = if cmd_actual == 'q' {
                    (cur_x + cx, cur_y + cy, cur_x + nx, cur_y + ny)
                } else {
                    (cx, cy, nx, ny)
                };
                cur_x = bx;
                cur_y = by;
                comandos.push(ComandoDeCamino::CuadraticaA(ax, ay, bx, by));
            }
            'C' | 'c' => {
                let Some(c1x) = leer_num(&mut idx) else { break };
                let Some(c1y) = leer_num(&mut idx) else { break };
                let Some(c2x) = leer_num(&mut idx) else { break };
                let Some(c2y) = leer_num(&mut idx) else { break };
                let Some(nx) = leer_num(&mut idx) else { break };
                let Some(ny) = leer_num(&mut idx) else { break };
                let (a1x, a1y, a2x, a2y, bx, by) = if cmd_actual == 'c' {
                    (
                        cur_x + c1x,
                        cur_y + c1y,
                        cur_x + c2x,
                        cur_y + c2y,
                        cur_x + nx,
                        cur_y + ny,
                    )
                } else {
                    (c1x, c1y, c2x, c2y, nx, ny)
                };
                cur_x = bx;
                cur_y = by;
                comandos.push(ComandoDeCamino::CubicaA(a1x, a1y, a2x, a2y, bx, by));
            }
            _ => {
                idx += 1;
            }
        }
    }

    comandos
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analiza_svg_con_grupo_primitivas_y_camino() {
        let svg = r##"
        <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 110 170">
          <!-- Comentario de prueba -->
          <g stroke="#2b2b2b" stroke-width="3">
            <rect x="10" y="20" width="90" height="80" rx="8" fill="#4f7d3a"/>
            <circle cx="55" cy="40" r="20" fill="#8fbf68"/>
            <ellipse cx="55" cy="110" rx="30" ry="15" fill="#e9d79a"/>
            <line x1="0" y1="0" x2="110" y2="170"/>
            <path d="M10 10 L50 10 Q60 30 50 50 Z" fill="#d94f70"/>
          </g>
        </svg>
        "##;

        let escena = analizar_svg(svg).expect("debe analizar el SVG");
        assert_eq!(escena.ancho, 110.0);
        assert_eq!(escena.alto, 170.0);
        assert_eq!(escena.elementos.len(), 5);
        assert!(escena.elementos[0].estilo.trazo.is_some());
        assert_eq!(escena.elementos[0].estilo.grosor_trazo, 3.0);
        assert!(matches!(escena.elementos[4].forma, FormaSvg::Camino { .. }));
    }
}
