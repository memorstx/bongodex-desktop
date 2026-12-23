//! Copy for the menu next to the clock. The window keeps its own in `ui/text.js`.

use bongodex_core::engine::Activity;

pub fn language() -> &'static str {
    match sys_locale::get_locale() {
        Some(locale) if locale.to_lowercase().starts_with("es") => "es",
        _ => "en",
    }
}

fn pick(en: &'static str, es: &'static str) -> &'static str {
    if language() == "es" { es } else { en }
}

pub fn activity(activity: Activity) -> &'static str {
    match activity {
        Activity::NotLinked => pick("Not connected", "Sin conectar"),
        Activity::Paused => pick("Paused", "En pausa"),
        Activity::WaitingForGame => pick("Waiting for Bongo Cat", "Esperando a Bongo Cat"),
        Activity::Recording => pick("Recording", "Registrando"),
    }
}

pub fn pause(paused: bool) -> &'static str {
    if paused { pick("Resume", "Reanudar") } else { pick("Pause", "Pausar") }
}

pub fn settings() -> &'static str {
    pick("Settings", "Ajustes")
}

pub fn open_bongodex() -> &'static str {
    pick("Open bongodex.com", "Abrir bongodex.com")
}

pub fn quit() -> &'static str {
    pick("Quit", "Salir")
}
