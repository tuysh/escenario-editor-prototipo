//! Mantiene acotada la cantidad de widgets incluso con cientos de archivos.
use gtk4::{prelude::*, Box as GtkBox, Button, Label, Orientation};
use std::{cell::Cell, ops::Range, rc::Rc};

pub struct Paginador {
    inicio: Cell<usize>,
    tamano: usize,
    cantidad: Label,
    anterior: Button,
    siguiente: Button,
}

impl Paginador {
    pub fn nuevo(panel: &GtkBox, tamano: usize) -> Rc<Self> {
        let pie = GtkBox::new(Orientation::Horizontal, 4);
        let anterior = Button::from_icon_name("go-previous-symbolic");
        let siguiente = Button::from_icon_name("go-next-symbolic");
        anterior.set_tooltip_text(Some("Página anterior"));
        siguiente.set_tooltip_text(Some("Página siguiente"));
        let cantidad = Label::new(None);
        cantidad.set_hexpand(true);
        cantidad.set_xalign(0.0);
        cantidad.add_css_class("texto-migas");
        pie.append(&cantidad);
        pie.append(&anterior);
        pie.append(&siguiente);
        panel.append(&pie);
        Rc::new(Self {
            inicio: Cell::new(0),
            tamano,
            cantidad,
            anterior,
            siguiente,
        })
    }

    pub fn conectar(self: &Rc<Self>, refrescar: Rc<dyn Fn()>) {
        for (boton, avanzar) in [(&self.anterior, false), (&self.siguiente, true)] {
            let debil = Rc::downgrade(self);
            let refrescar = refrescar.clone();
            boton.connect_clicked(move |_| {
                if let Some(p) = debil.upgrade() {
                    let inicio = p.inicio.get();
                    p.inicio.set(if avanzar {
                        inicio + p.tamano
                    } else {
                        inicio.saturating_sub(p.tamano)
                    });
                    refrescar();
                }
            });
        }
    }

    pub fn reiniciar(&self) {
        self.inicio.set(0);
    }

    pub fn rango(&self, total: usize) -> Range<usize> {
        if self.inicio.get() >= total {
            self.reiniciar();
        }
        let inicio = self.inicio.get();
        let fin = (inicio + self.tamano).min(total);
        self.anterior.set_sensitive(inicio > 0);
        self.siguiente.set_sensitive(fin < total);
        if total == 0 {
            self.cantidad.set_text("Sin coincidencias");
        } else {
            self.cantidad
                .set_text(&format!("{}–{} de {total}", inicio + 1, fin));
        }
        inicio..fin
    }
}
