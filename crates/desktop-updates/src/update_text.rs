//! The game is already closed when Windows Installer reports a failure.
use std::{fs::File, io::Read, path::Path};
pub fn failure(cache: &Path) -> &'static str {
    let mut profile = String::new();
    if let Some(root) = cache.parent().and_then(Path::parent)
        && let Ok(file) = File::open(root.join("Profiles/profile.json"))
    {
        let _ = file.take(8192).read_to_string(&mut profile);
    }
    let saved = serde_json::from_str::<serde_json::Value>(&profile).unwrap_or_default();
    match saved["language"].as_str() {
        Some("es") => {
            "No se pudo completar la actualización o volver a abrir el juego. Revisa la instalación."
        }
        Some("de") => "Update oder Neustart fehlgeschlagen. Überprüfe die Installation.",
        Some("fr") => "Échec de la mise à jour ou du redémarrage. Vérifie l’installation.",
        Some("it") => "Aggiornamento o riavvio non riuscito. Verifica l’installazione.",
        _ => "Could not complete the update or restart the game. Check the installation.",
    }
}
