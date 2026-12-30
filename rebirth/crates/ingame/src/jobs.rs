//! What there is to do in the city besides fighting: work the hero took on (the server's `jobs`).
use egui::Color32;

/// Something of a job on the map.
pub struct Mark {
    pub at: [f32; 3],
    pub sign: &'static str,
    pub colour: Color32,
}

pub fn marks() -> Vec<Mark> {
    Vec::new()
}
