//! Paisaje de la bienvenida. Las formas se trazan sobre la ventana sin cargar texturas.
use gtk4::{cairo, prelude::*, DrawingArea};

pub fn paisaje() -> DrawingArea {
    let area = DrawingArea::new();
    area.set_content_height(184);
    area.set_draw_func(|_, cr, ancho, alto| {
        let w = ancho as f64;
        let h = alto as f64;
        let cielo = cairo::LinearGradient::new(0., 0., 0., h);
        cielo.add_color_stop_rgb(0., 0.11, 0.19, 0.35);
        cielo.add_color_stop_rgb(0.67, 0.33, 0.49, 0.63);
        cielo.add_color_stop_rgb(1., 0.91, 0.61, 0.47);
        let _ = cr.set_source(&cielo);
        let _ = cr.paint();
        cr.translate(w - 350., h - 184.);
        for i in 0..40 {
            let x = ((i * 97) % 650) as f64 - 300.;
            let y = ((i * 31) % 83) as f64 + 6.;
            cr.set_source_rgba(0.85, 0.99, 1., 0.68);
            cr.rectangle(x, y, 2., 2.);
            let _ = cr.fill();
        }
        for (radio, opacidad) in [(52., 0.06), (41., 0.10), (31., 1.)] {
            cr.set_source_rgba(1., 0.83, 0.59, opacidad);
            cr.arc(183., 68., radio, 0., std::f64::consts::TAU);
            let _ = cr.fill();
        }
        cr.set_source_rgb(0.19, 0.33, 0.48);
        poligono(
            cr,
            &[
                (-450., 180.),
                (-240., 76.),
                (-163., 110.),
                (-42., 47.),
                (35., 108.),
                (96., 70.),
                (148., 107.),
                (253., 41.),
                (350., 91.),
                (350., 184.),
                (-450., 184.),
            ],
        );
        cr.set_source_rgb(0.52, 0.71, 0.77);
        poligono(
            cr,
            &[
                (213., 66.),
                (253., 41.),
                (293., 62.),
                (264., 55.),
                (248., 63.),
                (241., 57.),
            ],
        );
        cr.set_source_rgb(0.10, 0.26, 0.34);
        poligono(
            cr,
            &[
                (-480., 180.),
                (-180., 100.),
                (-70., 121.),
                (21., 85.),
                (156., 140.),
                (350., 77.),
                (350., 184.),
                (-480., 184.),
            ],
        );
        for i in 0..42 {
            let x = (i * 17) as f64 - 350.;
            let base = 147. - (x - 144.).abs() * 0.14;
            pino(cr, x, base, 19. + ((i * 7) % 27) as f64);
        }
        cr.set_source_rgb(0.06, 0.17, 0.23);
        poligono(
            cr,
            &[
                (-450., 184.),
                (-140., 110.),
                (30., 133.),
                (120., 126.),
                (221., 150.),
                (350., 118.),
                (350., 184.),
            ],
        );
        cr.set_source_rgb(0.62, 0.28, 0.20);
        cr.rectangle(66., 104., 47., 28.);
        let _ = cr.fill();
        cr.set_source_rgb(1., 0.79, 0.38);
        for x in [72., 82., 100.] {
            cr.rectangle(x, 112., 6., 10.);
            let _ = cr.fill();
        }
        cr.set_source_rgb(0.09, 0.14, 0.22);
        poligono(cr, &[(58., 106.), (76., 85.), (106., 85.), (121., 106.)]);
        cr.set_source_rgb(0.04, 0.12, 0.17);
        for (x, y, t) in [
            (-72., 172., 126.),
            (-22., 178., 97.),
            (28., 151., 78.),
            (144., 161., 64.),
            (259., 177., 88.),
            (309., 166., 143.),
            (347., 178., 117.),
        ] {
            pino(cr, x, y, t);
        }
        poligono(
            cr,
            &[
                (-480., 184.),
                (-185., 117.),
                (-30., 131.),
                (172., 169.),
                (350., 138.),
                (350., 184.),
            ],
        );
        let sombra = cairo::LinearGradient::new(-w + 350., 0., 335., 0.);
        sombra.add_color_stop_rgba(0., 0.10, 0.16, 0.24, 1.);
        sombra.add_color_stop_rgba(0.34, 0.10, 0.16, 0.24, 0.96);
        sombra.add_color_stop_rgba(0.72, 0.10, 0.16, 0.24, 0.);
        let _ = cr.set_source(&sombra);
        let _ = cr.paint();
    });
    area
}

fn poligono(cr: &cairo::Context, puntos: &[(f64, f64)]) {
    for &(x, y) in puntos {
        cr.line_to(x, y);
    }
    cr.close_path();
    let _ = cr.fill();
}

fn pino(cr: &cairo::Context, x: f64, y: f64, alto: f64) {
    for i in 0..3 {
        let fila = i as f64;
        let punta = y - alto * (1. - fila * 0.24);
        let ancho = alto * (0.14 + fila * 0.048);
        poligono(
            cr,
            &[
                (x, punta),
                (x - ancho, punta + alto * 0.52),
                (x + ancho, punta + alto * 0.52),
            ],
        );
    }
}
