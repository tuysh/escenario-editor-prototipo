//! Primitivas geométricas 2D puras usadas en el mapa de Tiled (vista superior).
//!
//! Las coordenadas están en píxeles del mapa: `x` crece a la derecha y `y` crece hacia abajo
//! (hacia la cámara en escenario-engine).

/// Punto en el plano 2D del mapa, en píxeles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Punto2D {
    pub x: f64,
    pub y: f64,
}

impl Punto2D {
    pub const fn nuevo(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn distancia_a(self, otro: Punto2D) -> f64 {
        let dx = self.x - otro.x;
        let dy = self.y - otro.y;
        (dx * dx + dy * dy).sqrt()
    }

    /// Ajusta el punto a la cuadrícula si `paso_en_pixeles` es mayor que cero.
    pub fn ajustar_a_cuadricula(self, paso_en_pixeles: f64) -> Self {
        if paso_en_pixeles <= 0.0 {
            return self;
        }
        Self {
            x: (self.x / paso_en_pixeles).round() * paso_en_pixeles,
            y: (self.y / paso_en_pixeles).round() * paso_en_pixeles,
        }
    }
}

/// Rectángulo alineado a los ejes del mapa, en píxeles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rectangulo {
    pub x: f64,
    pub y: f64,
    pub ancho: f64,
    pub alto: f64,
}

impl Rectangulo {
    pub const fn nuevo(x: f64, y: f64, ancho: f64, alto: f64) -> Self {
        Self { x, y, ancho, alto }
    }

    pub fn contiene_punto(self, punto: Punto2D) -> bool {
        punto.x >= self.x
            && punto.x <= self.x + self.ancho
            && punto.y >= self.y
            && punto.y <= self.y + self.alto
    }

    pub fn centro(self) -> Punto2D {
        Punto2D {
            x: self.x + self.ancho * 0.5,
            y: self.y + self.alto * 0.5,
        }
    }

    /// Esquina inferior derecha, usada como agarradera para redimensionar en el lienzo.
    pub fn esquina_inferior_derecha(self) -> Punto2D {
        Punto2D {
            x: self.x + self.ancho,
            y: self.y + self.alto,
        }
    }
}

/// Comprueba si un punto está dentro de un polígono simple usando el algoritmo ray-casting.
pub fn punto_dentro_de_poligono(punto: Punto2D, vertices: &[Punto2D]) -> bool {
    if vertices.len() < 3 {
        return false;
    }

    let mut dentro = false;
    let total = vertices.len();
    let mut anterior = total - 1;

    for actual in 0..total {
        let a = vertices[actual];
        let b = vertices[anterior];
        let el_borde_cruza_la_altura = (a.y > punto.y) != (b.y > punto.y);
        if el_borde_cruza_la_altura {
            let x_del_cruce = a.x + ((punto.y - a.y) * (b.x - a.x)) / (b.y - a.y);
            if punto.x < x_del_cruce {
                dentro = !dentro;
            }
        }
        anterior = actual;
    }

    dentro
}

/// Distancia mínima desde `punto` al segmento entre `inicio` y `fin`, en píxeles.
pub fn distancia_a_segmento(punto: Punto2D, inicio: Punto2D, fin: Punto2D) -> f64 {
    let dx = fin.x - inicio.x;
    let dy = fin.y - inicio.y;
    let largo_cuadrado = dx * dx + dy * dy;
    if largo_cuadrado <= f64::EPSILON {
        return punto.distancia_a(inicio);
    }

    let proyeccion = ((punto.x - inicio.x) * dx + (punto.y - inicio.y) * dy) / largo_cuadrado;
    let t = proyeccion.clamp(0.0, 1.0);
    let mas_cercano = Punto2D::nuevo(inicio.x + t * dx, inicio.y + t * dy);
    punto.distancia_a(mas_cercano)
}

/// Calcula el rectángulo envolvente de una lista de puntos.
pub fn caja_envolvente(puntos: &[Punto2D]) -> Option<Rectangulo> {
    let primero = *puntos.first()?;
    let mut min_x = primero.x;
    let mut max_x = primero.x;
    let mut min_y = primero.y;
    let mut max_y = primero.y;

    for punto in &puntos[1..] {
        if punto.x < min_x {
            min_x = punto.x;
        }
        if punto.x > max_x {
            max_x = punto.x;
        }
        if punto.y < min_y {
            min_y = punto.y;
        }
        if punto.y > max_y {
            max_y = punto.y;
        }
    }

    Some(Rectangulo::nuevo(min_x, min_y, max_x - min_x, max_y - min_y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn punto_se_ajusta_a_la_cuadricula() {
        let punto = Punto2D::nuevo(47.0, 83.0).ajustar_a_cuadricula(20.0);
        assert_eq!(punto, Punto2D::nuevo(40.0, 80.0));
    }

    #[test]
    fn detecta_punto_dentro_y_fuera_de_poligono() {
        let cuadrado = [
            Punto2D::nuevo(0.0, 0.0),
            Punto2D::nuevo(100.0, 0.0),
            Punto2D::nuevo(100.0, 100.0),
            Punto2D::nuevo(0.0, 100.0),
        ];
        assert!(punto_dentro_de_poligono(Punto2D::nuevo(50.0, 50.0), &cuadrado));
        assert!(!punto_dentro_de_poligono(Punto2D::nuevo(150.0, 50.0), &cuadrado));
    }

    #[test]
    fn calcula_distancia_de_punto_a_segmento() {
        let distancia = distancia_a_segmento(
            Punto2D::nuevo(50.0, 30.0),
            Punto2D::nuevo(0.0, 0.0),
            Punto2D::nuevo(100.0, 0.0),
        );
        assert!((distancia - 30.0).abs() < 1e-6);
    }
}
