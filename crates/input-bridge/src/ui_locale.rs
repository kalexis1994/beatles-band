//! English fallback plus PC-only text keyed by the game's language symbols.
//! The native locale always takes precedence for shared labels.
use std::borrow::Cow;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct LocaleSource {
    pub language: [u8; 4],
    pub count: u32,
    pub symbols: u32,
    pub values: u32,
}

impl LocaleSource {
    fn column(self) -> usize {
        match &self.language {
            b"esl\0" => 1,
            b"fre\0" => 2,
            b"deu\0" => 3,
            b"ita\0" => 4,
            _ => 0,
        }
    }
}

type Text = Cow<'static, str>;

// Keep the token names in one place. Each row provides the five fallbacks
// in game order eng, esl, fre, deu, ita. pc_* keys extend the console set.
macro_rules! catalog {
    ($($name:ident => $row:expr),+ $(,)?) => {
        pub(crate) struct Labels {
            pub source: LocaleSource,
            $(pub $name: Text,)+
        }

        impl Labels {
            pub fn new(source: LocaleSource) -> Self {
                let index = source.column();
                Self { source, $($name: Cow::Borrowed($row[index]),)+ }
            }

            pub fn resolve(&mut self, token: &str, value: impl FnOnce() -> Option<String>) -> bool {
                let field = match token {
                    $(stringify!($name) => &mut self.$name,)+
                    _ => return false,
                };
                let Some(text) = value() else { return false };
                if text.trim().is_empty() || text.contains('%') || text.chars().any(char::is_control) {
                    return false;
                }
                *field = Cow::Owned(text.trim().to_uppercase());
                true
            }
        }
    };
}

impl Default for Labels {
    fn default() -> Self {
        Self::new(LocaleSource::default())
    }
}

catalog! {
    guitar => ["GUITAR","GUITARRA","GUITARE","GITARRE","CHITARRA"],
    bass => ["BASS","BAJO","BASSE","BASS","BASSO"],
    drum => ["DRUMS","BATERÍA","BATTERIE","SCHLAGZEUG","BATTERIA"],
    vocals => ["VOCALS","VOZ","CHANT","GESANG","VOCE"],
    matchmaker_join_in => ["JOIN","UNIRSE","REJOINDRE","BEITRETEN","UNISCITI"],
    seldiffpart_player_ready => ["READY","LISTO","PRÊT","BEREIT","PRONTO"],
    helpbar_confirm => ["CONFIRM","CONFIRMAR","CONFIRMER","BESTÄTIGEN","CONFERMA"],
    matchmaker_continue => ["CONTINUE","CONTINUAR","CONTINUER","WEITER","CONTINUA"],
    pc_keyboard => ["KEYBOARD","TECLADO","CLAVIER","TASTATUR","TASTIERA"],
    pc_gamepad => ["PAD","MANDO","MANETTE","GAMEPAD","GAMEPAD"],
    pc_move => ["MOVE","CAMBIAR","CHANGER","WECHSELN","CAMBIA"],
    pc_choose => ["CHOOSE","ELEGIR","CHOISIR","WÄHLEN","SCEGLI"],
    pc_taken => ["TAKEN","OCUPADO","PRIS","BELEGT","OCCUPATO"],
    pc_no_mic => ["NO MIC","SIN MICRO","SANS MICRO","KEIN MIKRO","SENZA MIC"],
    pc_unbound => ["UNBOUND","SIN MAPEO","NON ASSIGNÉ","UNBELEGT","NON ASSEGN."],
    pc_offline => ["OFFLINE","SIN SEÑAL","HORS LIGNE","GETRENNT","OFFLINE"],
    pc_mic_required => ["MIC REQUIRED","REQUIERE MICRÓFONO","MICRO REQUIS","MIKROFON ERFORDERLICH","MICROFONO RICHIESTO"],
    pc_all_ready => ["EVERYONE IS READY","¡TODOS LISTOS!","TOUT LE MONDE EST PRÊT","ALLE BEREIT!","TUTTI PRONTI!"],
    pc_join_hint => ["ACTIVATE ONLY THE DEVICES YOU WANT TO USE","ACTIVA SOLO LOS DISPOSITIVOS QUE VAYAS A USAR","ACTIVE UNIQUEMENT LES PÉRIPHÉRIQUES À UTILISER","AKTIVIERE NUR DIE GERÄTE, DIE DU BENUTZEN WILLST","ATTIVA SOLO I DISPOSITIVI CHE VUOI USARE"],
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_translation_replaces_fallback_but_invalid_values_do_not() {
        let mut labels = Labels::new(LocaleSource {
            language: *b"fre\0",
            ..Default::default()
        });
        assert_eq!(labels.pc_keyboard, "CLAVIER");
        assert!(labels.resolve("drum", || Some(" Batterie ".into())));
        assert!(!labels.resolve("drum", || Some("%s".into())));
        assert_eq!(labels.drum, "BATTERIE");
        assert!(!labels.resolve("unknown_token", || panic!(
            "unrelated tokens should never be read"
        )));
    }
}
