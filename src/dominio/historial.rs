//! Historial acotado de deshacer/rehacer para mantener el uso de RAM estrictamente bajo control.

/// Pila de deshacer y rehacer con límite fijo de instantáneas en memoria.
#[derive(Debug, Clone)]
pub struct HistorialDeCambios<T> {
    pasado: Vec<T>,
    futuro: Vec<T>,
    limite_de_pasos: usize,
}

impl<T: Clone> HistorialDeCambios<T> {
    pub fn nuevo(limite_de_pasos: usize) -> Self {
        Self {
            pasado: Vec::new(),
            futuro: Vec::new(),
            limite_de_pasos: limite_de_pasos.max(1),
        }
    }

    /// Guarda el estado previo a una edición y descarta la rama de rehacer.
    pub fn registrar_antes_de_cambiar(&mut self, estado_anterior: T) {
        if self.pasado.len() >= self.limite_de_pasos {
            self.pasado.remove(0);
        }
        self.pasado.push(estado_anterior);
        self.futuro.clear();
    }

    /// Deshace el último cambio devolviendo el estado anterior.
    pub fn deshacer(&mut self, estado_actual: T) -> Option<T> {
        let anterior = self.pasado.pop()?;
        if self.futuro.len() >= self.limite_de_pasos {
            self.futuro.remove(0);
        }
        self.futuro.push(estado_actual);
        Some(anterior)
    }

    /// Rehace un cambio previamente deshecho.
    pub fn rehacer(&mut self, estado_actual: T) -> Option<T> {
        let siguiente = self.futuro.pop()?;
        if self.pasado.len() >= self.limite_de_pasos {
            self.pasado.remove(0);
        }
        self.pasado.push(estado_actual);
        Some(siguiente)
    }

    pub fn puede_deshacer(&self) -> bool {
        !self.pasado.is_empty()
    }

    pub fn puede_rehacer(&self) -> bool {
        !self.futuro.is_empty()
    }

    pub fn limpiar(&mut self) {
        self.pasado.clear();
        self.futuro.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deshacer_y_rehacer_respetan_el_limite_de_memoria() {
        let mut historial = HistorialDeCambios::nuevo(2);
        historial.registrar_antes_de_cambiar(1);
        historial.registrar_antes_de_cambiar(2);
        historial.registrar_antes_de_cambiar(3);

        // El 1 fue descartado por el límite de 2 pasos.
        assert_eq!(historial.deshacer(4), Some(3));
        assert_eq!(historial.deshacer(3), Some(2));
        assert_eq!(historial.deshacer(2), None);
        assert_eq!(historial.rehacer(2), Some(3));
        assert_eq!(historial.rehacer(3), Some(4));
    }
}
