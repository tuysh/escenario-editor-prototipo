//! Modelo puro para la lista de proyectos recientes en la pantalla de inicio del IDE.

pub const LIMITE_DE_PROYECTOS_RECIENTES: usize = 15;

/// Registro mínimo de un proyecto abierto o creado recientemente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProyectoReciente {
    pub titulo: String,
    pub ruta: String,
    pub ultimo_nivel: Option<String>,
}

/// Lista ordenada (el más reciente primero) y acotada en memoria.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListaDeRecientes {
    proyectos: Vec<ProyectoReciente>,
    limite: usize,
}

impl Default for ListaDeRecientes {
    fn default() -> Self {
        Self::nueva(LIMITE_DE_PROYECTOS_RECIENTES)
    }
}

impl ListaDeRecientes {
    pub fn nueva(limite: usize) -> Self {
        Self {
            proyectos: Vec::new(),
            limite: limite.max(1),
        }
    }

    pub fn desde_lista(proyectos: Vec<ProyectoReciente>) -> Self {
        let mut lista = Self::default();
        for item in proyectos.into_iter().take(LIMITE_DE_PROYECTOS_RECIENTES) {
            let ruta = normalizar_ruta_reciente(&item.ruta);
            if !ruta.is_empty() && !lista.proyectos.iter().any(|p| p.ruta == ruta) {
                lista.proyectos.push(ProyectoReciente {
                    titulo: item.titulo,
                    ruta,
                    ultimo_nivel: item.ultimo_nivel,
                });
            }
        }
        lista
    }

    pub fn proyectos(&self) -> &[ProyectoReciente] {
        &self.proyectos
    }

    /// Inserta o mueve al principio un proyecto por su ruta normalizada.
    pub fn registrar(&mut self, titulo: &str, ruta: &str, ultimo_nivel: Option<&str>) {
        let ruta_norm = normalizar_ruta_reciente(ruta);
        if ruta_norm.is_empty() {
            return;
        }
        self.proyectos.retain(|p| p.ruta != ruta_norm);

        let titulo_limpio = if titulo.trim().is_empty() {
            ruta_norm
                .rsplit('/')
                .next()
                .unwrap_or("Proyecto")
                .to_string()
        } else {
            titulo.trim().to_string()
        };

        self.proyectos.insert(
            0,
            ProyectoReciente {
                titulo: titulo_limpio,
                ruta: ruta_norm,
                ultimo_nivel: ultimo_nivel.map(ToString::to_string),
            },
        );
        self.proyectos.truncate(self.limite);
    }

    pub fn quitar(&mut self, ruta: &str) -> bool {
        let ruta_norm = normalizar_ruta_reciente(ruta);
        let antes = self.proyectos.len();
        self.proyectos.retain(|p| p.ruta != ruta_norm);
        self.proyectos.len() != antes
    }

    pub fn limpiar(&mut self) {
        self.proyectos.clear();
    }

    pub fn filtrar(&self, consulta: &str) -> Vec<ProyectoReciente> {
        let q = consulta.trim().to_ascii_lowercase();
        if q.is_empty() {
            return self.proyectos.clone();
        }
        self.proyectos
            .iter()
            .filter(|p| {
                p.titulo.to_ascii_lowercase().contains(&q)
                    || p.ruta.to_ascii_lowercase().contains(&q)
            })
            .cloned()
            .collect()
    }
}

/// Genera 1 o 2 iniciales en mayúsculas para mostrar un avatar limpio en cada tarjeta de proyecto.
pub fn iniciales_de_titulo(titulo: &str) -> String {
    let palabras: Vec<&str> = titulo
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();

    if palabras.is_empty() {
        return "EE".to_string();
    }

    if palabras.len() == 1 {
        let chars: Vec<char> = palabras[0].chars().take(2).collect();
        return chars
            .into_iter()
            .map(|c| c.to_ascii_uppercase())
            .collect();
    }

    let primera = palabras[0].chars().next().unwrap_or('E').to_ascii_uppercase();
    let segunda = palabras[1].chars().next().unwrap_or('E').to_ascii_uppercase();
    format!("{primera}{segunda}")
}

fn normalizar_ruta_reciente(ruta: &str) -> String {
    let limpia = ruta.trim().replace('\\', "/");
    if limpia == "/" {
        "/".to_string()
    } else {
        limpia.trim_end_matches('/').to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registrar_deduplica_mueve_al_principio_y_respeta_limite() {
        let mut lista = ListaDeRecientes::nueva(2);
        lista.registrar("Uno", "/tmp/uno/", Some("casa"));
        lista.registrar("Dos", "/tmp/dos", Some("barrio"));
        lista.registrar("Uno Actualizado", "/tmp/uno", Some("plaza"));

        assert_eq!(lista.proyectos().len(), 2);
        assert_eq!(lista.proyectos()[0].titulo, "Uno Actualizado");
        assert_eq!(lista.proyectos()[0].ruta, "/tmp/uno");
        assert_eq!(lista.proyectos()[1].ruta, "/tmp/dos");

        lista.registrar("Tres", "/tmp/tres", None);
        assert_eq!(lista.proyectos().len(), 2);
        assert_eq!(lista.proyectos()[0].ruta, "/tmp/tres");
        assert_eq!(lista.proyectos()[1].ruta, "/tmp/uno");
    }

    #[test]
    fn filtrar_e_iniciales_funcionan_correctamente() {
        let mut lista = ListaDeRecientes::default();
        lista.registrar("El Barrio Mágico", "/home/dev/barrio", Some("barrio"));
        lista.registrar("La Casa", "/home/dev/casa", Some("casa"));

        assert_eq!(lista.filtrar("mágico").len(), 1);
        assert_eq!(lista.filtrar("/casa").len(), 1);
        assert_eq!(iniciales_de_titulo("El Barrio Mágico"), "EB");
        assert_eq!(iniciales_de_titulo("Tortilleria"), "TO");
        assert!(lista.quitar("/home/dev/casa/"));
        assert_eq!(lista.proyectos().len(), 1);
    }
}
