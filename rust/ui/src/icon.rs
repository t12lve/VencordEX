//! Décodage de l'icône de l'application (app.ico) pour la fenêtre et la barre des tâches.

use eframe::egui::{ColorImage, IconData};

fn largest_icon(bytes: &[u8]) -> Option<ico::IconImage> {
    let dir = ico::IconDir::read(std::io::Cursor::new(bytes)).ok()?;
    let entry = dir
        .entries()
        .iter()
        .max_by_key(|entry| entry.width() * entry.height())?;
    entry.decode().ok()
}

pub fn load_icon(bytes: &[u8]) -> Option<IconData> {
    let image = largest_icon(bytes)?;
    Some(IconData {
        rgba: image.rgba_data().to_vec(),
        width: image.width(),
        height: image.height(),
    })
}

/// Image RGBA pour dessiner le logo dans l'interface (texture egui).
pub fn load_color_image(bytes: &[u8]) -> Option<ColorImage> {
    let image = largest_icon(bytes)?;
    let size = [image.width() as usize, image.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, image.rgba_data()))
}
