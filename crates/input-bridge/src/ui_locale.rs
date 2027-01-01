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
                Self { source, $($name: Cow::Borrowed({
                    let translations: [&'static str; 5] = $row;
                    translations[index]
                }),)+ }
            }

            #[cfg(test)]
            fn verify_translations(&self) {
                $(assert!(!self.$name.trim().is_empty(), "missing {}", stringify!($name));)+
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
    pc_song_list => ["EXTRA SONGS","CANCIONES EXTRA","CHANSONS BONUS","ZUSATZSONGS","BRANI EXTRA"],
    pc_empty_songs => ["Add your first song","Agrega tu primera canción","Ajoute ta première chanson","Füge deinen ersten Song hinzu","Aggiungi il tuo primo brano"],
    pc_song_album => ["ALBUM","ÁLBUM","ALBUM","ALBUM","ALBUM"],
    pc_song_year => ["YEAR","AÑO","ANNÉE","JAHR","ANNO"],
    pc_song_title => ["SONG","CANCIÓN","CHANSON","SONG","BRANO"],
    pc_remove_song => ["REMOVE SONG","QUITAR CANCIÓN","RETIRER","ENTFERNEN","RIMUOVI BRANO"],
    pc_remove_question => ["Remove from your library?","¿Quitar de tu biblioteca?","Retirer de ta bibliothèque ?","Aus deiner Bibliothek entfernen?","Rimuovere dalla raccolta?"],
    pc_remove_copy => ["Only the library copy will be deleted","Solo se eliminará la copia de la biblioteca","Seule la copie locale sera supprimée","Nur die lokale Kopie wird gelöscht","Verrà eliminata solo la copia locale"],
    pc_song_wait => ["PLEASE WAIT…","ESPERA…","PATIENCE…","BITTE WARTEN…","ATTENDI…"],
    pc_song_manager => ["SONG MANAGER","ADMINISTRADOR DE CANCIONES","GESTION DES CHANSONS","SONGVERWALTUNG","GESTIONE BRANI"],
    pc_pick_song => ["Select a song package", "Selecciona un paquete de canción", "Choisis un fichier de chanson", "Songpaket auswählen", "Seleziona un pacchetto brano"],
    pc_check_song => ["CHECKING PACKAGE…","VERIFICANDO PAQUETE…","VÉRIFICATION…","PAKET WIRD GEPRÜFT…","VERIFICA IN CORSO…"],
    pc_add_song => ["ADD SONG","AGREGAR CANCIÓN","AJOUTER","HINZUFÜGEN","AGGIUNGI"],
    pc_save_song => ["ADDING SONG…","AGREGANDO CANCIÓN…","AJOUT EN COURS…","SONG WIRD HINZUGEFÜGT…","AGGIUNTA IN CORSO…"],
    pc_added_song => ["Added to your local library","Se agregó a tu biblioteca local","Ajout à ta bibliothèque locale réussi","Zur lokalen Bibliothek hinzugefügt","Aggiunto alla raccolta locale"],
    pc_duplicate_song => ["Already in your library","Ya está en tu biblioteca","Déjà dans ta bibliothèque","Bereits in deiner Bibliothek","Già nella tua raccolta"],
    pc_bad_zip => ["Invalid or damaged ZIP file","El ZIP no es válido o está dañado","Fichier ZIP non valide ou endommagé","Ungültige oder beschädigte ZIP-Datei","File ZIP non valido o danneggiato"],
    pc_bad_song => ["Expected one valid Beatles DTA file","Se requiere un único DTA válido de The Beatles","Un seul fichier DTA Beatles valide requis","Eine gültige Beatles-DTA-Datei erforderlich","Serve un solo file DTA valido dei Beatles"],
    pc_bad_assets => ["Missing or incompatible PS3 files","Faltan archivos de PS3 o son incompatibles","Fichiers PS3 manquants ou incompatibles","Fehlende oder inkompatible PS3-Dateien","File PS3 mancanti o incompatibili"],
    pc_large_song => ["Package exceeds the size limit","El paquete supera el límite de tamaño","Le fichier dépasse la taille limite","Paket zu groß","Il pacchetto supera il limite di dimensioni"],
    pc_song_apply => ["Quickplay will update when you leave Song Manager","Juego rápido se actualizará al salir del administrador","Mise à jour de Partie rapide à la fermeture du gestionnaire","Schnellspiel wird beim Verlassen der Songverwaltung aktualisiert","Partita veloce si aggiornerà alla chiusura del gestore"],
    pc_song_scanning => ["Updating Quickplay…","Actualizando Juego rápido…","Mise à jour de Partie rapide…","Schnellspiel wird aktualisiert…","Aggiornamento di Partita veloce…"],
    pc_song_refresh => ["Restart to update the Quickplay song list","Reiniciá para actualizar las canciones de Juego rápido","Redémarrez pour actualiser les chansons de Partie rapide","Zum Aktualisieren der Schnellspiel-Songliste neu starten","Riavvia per aggiornare i brani di Partita veloce"],
    pc_restart_now => ["RESTART NOW","REINICIAR AHORA","REDÉMARRER","JETZT NEU STARTEN","RIAVVIA ORA"],
    pc_restart_later => ["LATER","MÁS TARDE","PLUS TARD","SPÄTER","PIÙ TARDI"],
    pc_chart_pending => ["Pending Quickplay check","Pendiente de verificación en Juego rápido","Vérification en attente pour Partie rapide","Schnellspiel-Prüfung ausstehend","Verifica in sospeso per Partita veloce"],
    pc_chart_source => ["Chart","Pista","Piste","Notenspur","Traccia"],
    pc_chart_game => ["Game","Juego","Jeu","Spiel","Gioco"],
    pc_chart_unavailable => ["Saved · Cannot read the note chart","Guardada · No se pudo leer la pista de notas","Enregistrée · Lecture des notes impossible","Gespeichert · Notenspur nicht lesbar","Salvato · Impossibile leggere le note"],
    pc_chart_failed => ["Saved · Could not prepare Quickplay files","Guardada · No se pudo preparar para Juego rápido","Enregistrée · Préparation impossible pour Partie rapide","Gespeichert · Vorbereitung für Schnellspiel fehlgeschlagen","Salvato · Preparazione per Partita veloce non riuscita"],
    pc_song_io => ["Cannot access the file or library","No se pudo acceder al archivo o a la biblioteca","Accès au fichier ou à la bibliothèque impossible","Zugriff auf Datei oder Bibliothek fehlgeschlagen","Impossibile accedere al file o alla raccolta"],
    pc_close_song => ["CLOSE","CERRAR","FERMER","SCHLIESSEN","CHIUDI"],
    pc_vocal_parts => ["VOCAL PARTS","PARTES VOCALES","PARTIES VOCALES","GESANGSSTIMMEN","PARTI VOCALI"],
    pc_perf_on => ["ON","SÍ","OUI","AN","SÌ"],
    pc_perf_off => ["OFF","NO","NON","AUS","NO"],
    pc_frame_time => ["FRAME TIME", "TIEMPO POR CUADRO", "DURÉE IMAGE", "BILDDAUER", "TEMPO FRAME"],
    pc_frame_low => ["1% LOW", "1% BAJO", "1% BAS", "1% LOW", "1% BASSO"],
    pc_frame_peak => ["PEAK", "PICO", "PIC", "SPITZE", "PICCO"],
    pc_gpu_wait => ["GPU WAIT", "ESPERA GPU", "ATTENTE GPU", "GPU-WARTEZEIT", "ATTESA GPU"],
    pc_draw_calls => ["DRAW CALLS", "DIBUJOS", "APPELS", "ZEICHENBEFEHLE", "DISEGNI"],
    pc_process_cpu => ["GAME CPU", "CPU DEL JUEGO", "CPU DU JEU", "SPIEL-CPU", "CPU GIOCO"],
    pc_system_cpu => ["SYSTEM CPU", "CPU TOTAL", "CPU TOTALE", "SYSTEM-CPU", "CPU TOTALE"],
    pc_prepare_shaders => ["PREPARING SHADERS", "PREPARANDO SHADERS", "PRÉPARATION DES SHADERS", "SHADER WERDEN VORBEREITET", "PREPARAZIONE SHADER"],
    pc_starting_game => ["STARTING GAME", "INICIANDO EL JUEGO", "DÉMARRAGE DU JEU", "SPIEL WIRD GESTARTET", "AVVIO DEL GIOCO"],
    pc_apply_profile => ["SAVE CHANGES", "GUARDAR CAMBIOS", "ENREGISTRER", "SPEICHERN", "SALVA MODIFICHE"],
    pc_profile => ["PLAYER PROFILE", "PERFIL DE JUGADOR", "PROFIL DU JOUEUR", "SPIELERPROFIL", "PROFILO GIOCATORE"],
    pc_language => ["LANGUAGE", "IDIOMA", "LANGUE", "SPRACHE", "LINGUA"],
    pc_name => ["NAME", "NOMBRE", "NOM", "NAME", "NOME"],
    pc_restart => ["The game will restart to change language.", "El juego se reiniciará para cambiar de idioma.", "Le jeu redémarrera pour changer de langue.", "Das Spiel startet zum Sprachwechsel neu.", "Il gioco si riavvierà per cambiare lingua."],
    pc_missing_name => ["Enter a name with letters or numbers.", "Escribe un nombre con letras o números.", "Saisis un nom avec des lettres ou des chiffres.", "Gib einen Namen mit Buchstaben oder Zahlen ein.", "Inserisci un nome con lettere o numeri."],
    pc_name_limit => ["Name too long", "Nombre demasiado largo", "Nom trop long", "Name zu lang", "Nome troppo lungo"],
    pc_write_failed => ["Could not save. Try again.", "No se pudo guardar. Vuelve a intentarlo.", "Échec de l’enregistrement. Réessaie.", "Speichern fehlgeschlagen. Versuch es erneut.", "Salvataggio non riuscito. Riprova."],
    pc_restart_failed => ["Saved. Please restart the game.", "Guardado. Reinicia el juego.", "Enregistré. Relance le jeu.", "Gespeichert. Starte das Spiel neu.", "Salvato. Riavvia il gioco."],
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
    pc_gamepad_tab => ["GAMEPAD","GAMEPAD","MANETTE","GAMEPAD","GAMEPAD"],
    pc_guitar_choose => ["CHOOSE YOUR GUITAR","ELIGE TU GUITARRA","CHOISIS TA GUITARE","GITARRE AUSWÄHLEN","SCEGLI LA CHITARRA"],
    pc_guitar_connect => ["CONNECT A FIVE-FRET GUITAR","CONECTA UNA GUITARRA DE CINCO TRASTES","BRANCHE UNE GUITARE À CINQ TOUCHES","GITARRE MIT FÜNF TASTEN ANSCHLIESSEN","COLLEGA UNA CHITARRA A CINQUE TASTI"],
    pc_guitar_shared => ["APPLIES TO THIS MODEL","SE APLICA A ESTE MODELO","POUR CE MODÈLE","GILT FÜR DIESES MODELL","VALE PER QUESTO MODELLO"],
    pc_guitar_skip => ["SKIP","OMITIR","PASSER","ÜBERSPRINGEN","SALTA"],
    pc_guitar_again => ["START OVER","VOLVER A EMPEZAR","RECOMMENCER","NEU BEGINNEN","RICOMINCIA"],
    pc_guitar_release => ["RELEASE THE CONTROL","SUELTA EL CONTROL","RELÂCHE LA COMMANDE","LOSASSEN","RILASCIA IL COMANDO"],
    pc_guitar_bar => ["MOVE THE STRUM BAR","MUEVE LA BARRA DE RASGUEO","ACTIONNE LE MÉDIATOR","ANSCHLAGHEBEL BEWEGEN","MUOVI LA BARRA DELLA PENNATA"],
    pc_guitar_bend => ["PRESS THE BAR FULLY AND RELEASE","PULSA LA PALANCA A FONDO Y SUÉLTALA","APPUYEZ À FOND PUIS RELÂCHEZ","HEBEL GANZ DRÜCKEN UND LOSLASSEN","PREMI A FONDO E RILASCIA LA LEVA"],
    pc_guitar_duplicate => ["ALREADY ASSIGNED","YA ASIGNADO","DÉJÀ ATTRIBUÉ","BEREITS BELEGT","GIÀ ASSEGNATO"],
    pc_guitar_invalid => ["TRY A DIFFERENT CONTROL","PRUEBA OTRO CONTROL","ESSAIE UNE AUTRE COMMANDE","ANDERE TASTE VERSUCHEN","PROVA UN ALTRO COMANDO"],
    pc_guitar_unavailable => ["CHECK YOUR GUITAR CONNECTION","REVISA LA CONEXIÓN DE LA GUITARRA","VÉRIFIE LA CONNEXION DE LA GUITARE","GITARRENANSCHLUSS PRÜFEN","VERIFICA LA CONNESSIONE"],
    pc_guitar_lost => ["GUITAR DISCONNECTED","GUITARRA DESCONECTADA","GUITARE DÉCONNECTÉE","GITARRE GETRENNT","CHITARRA SCOLLEGATA"],
    pc_guitar_remove => ["REMOVE MAPPING","QUITAR ASIGNACIÓN","RETIRER LA CONFIGURATION","BELEGUNG ENTFERNEN","RIMUOVI ASSEGNAZIONE"],
    pc_guitar_remove_question => ["REMOVE THIS MODEL'S MAPPING?","¿QUITAR LA ASIGNACIÓN DE ESTE MODELO?","RETIRER CE RÉGLAGE DU MODÈLE ?","BELEGUNG DIESES MODELLS LÖSCHEN?","RIMUOVERE I COMANDI DEL MODELLO?"],
    pc_guitar_button => ["BUTTON","BOTÓN","BOUTON","TASTE","TASTO"],
    pc_guitar_hat => ["D-PAD","CRUCETA","CROIX","STEUERKREUZ","CROCE"],
    pc_guitar_axis => ["AXIS","EJE","AXE","ACHSE","ASSE"],
    pc_pad_capture => ["PRESS A BUTTON","PULSA UN BOTÓN","APPUIE SUR UN BOUTON","TASTE DRÜCKEN","PREMI UN TASTO"],
    pc_cancel_capture => ["CANCEL","CANCELAR","ANNULER","ABBRECHEN","ANNULLA"],
    pc_reset_pad => ["RESET THIS GAMEPAD","RESTABLECER ESTE MANDO","RÉINITIALISER CETTE MANETTE","DIESES GAMEPAD ZURÜCKSETZEN","RIPRISTINA QUESTO GAMEPAD"],
    pc_pad_bindings => ["BUTTON MAPPING","ASIGNACIÓN DE BOTONES","AFFECTATION DES TOUCHES","TASTENBELEGUNG","ASSEGNAZIONE TASTI"],
    pc_midi_whammy => ["WHAMMY","WHAMMY","VIBRATO","WHAMMY","VIBRATO"],
    pc_midi_general => ["GENERAL","GENERAL","GÉNÉRAL","ALLGEMEIN","GENERALE"],
    pc_midi_start => ["START / PAUSE","START / PAUSA","START / PAUSE","START / PAUSE","START / PAUSA"],
    pc_midi_select => ["SELECT","SELECT","SELECT","SELECT","SELECT"],
    pc_midi_accept => ["CONFIRM","CONFIRMAR","VALIDER","BESTÄTIGEN","CONFERMA"],
    pc_midi_back => ["BACK","ATRÁS","RETOUR","ZURÜCK","INDIETRO"],
    pc_midi_up => ["UP","ARRIBA","HAUT","HOCH","SU"],
    pc_midi_down => ["DOWN","ABAJO","BAS","RUNTER","GIÙ"],
    pc_midi_left => ["LEFT","IZQUIERDA","GAUCHE","LINKS","SINISTRA"],
    pc_midi_right => ["RIGHT","DERECHA","DROITE","RECHTS","DESTRA"],
    pc_midi_connect => ["CONNECT YOUR MIDI CONTROLLER","CONECTA TU CONTROLADOR MIDI","BRANCHE TON CONTRÔLEUR MIDI","MIDI-CONTROLLER ANSCHLIESSEN","COLLEGA IL CONTROLLER MIDI"],
    pc_midi_assign => ["MAP CONTROLS","ASIGNAR CONTROLES","ASSIGNER LES COMMANDES","TASTEN BELEGEN","ASSEGNA COMANDI"],
    pc_midi_routing => ["BACK TO CHANNELS","VOLVER A CANALES","RETOUR AUX CANAUX","ZURÜCK ZU DEN KANÄLEN","TORNA AI CANALI"],
    pc_midi_play => ["PLAY A NOTE OR MOVE A CONTROL","TOCA UNA NOTA O MUEVE UN CONTROL","JOUE UNE NOTE OU BOUGE UNE COMMANDE","NOTE SPIELEN ODER REGLER BEWEGEN","SUONA UNA NOTA O MUOVI UN CONTROLLO"],
    pc_midi_busy => ["MIDI INPUT UNAVAILABLE","ENTRADA MIDI NO DISPONIBLE","ENTRÉE MIDI INDISPONIBLE","MIDI-EINGANG NICHT VERFÜGBAR","INGRESSO MIDI NON DISPONIBILE"],
    pc_midi_choose => ["CHOOSE AN INSTRUMENT TO PLAY","ELIGE UN INSTRUMENTO PARA TOCAR","CHOISIS UN INSTRUMENT POUR JOUER","INSTRUMENT ZUM SPIELEN WÄHLEN","SCEGLI UNO STRUMENTO PER SUONARE"],
    pc_midi_shared => ["ALL CHANNELS PLAY THIS INSTRUMENT","TODOS LOS CANALES USAN ESTE INSTRUMENTO","TOUS LES CANAUX JOUENT CET INSTRUMENT","ALLE KANÄLE SPIELEN DIESES INSTRUMENT","TUTTI I CANALI USANO QUESTO STRUMENTO"],
    pc_midi_inputs => ["MIDI INPUTS","ENTRADAS MIDI","ENTRÉES MIDI","MIDI-EINGÄNGE","INGRESSI MIDI"],
    pc_midi_mode => ["MODE","MODO","MODE","MODUS","MODALITÀ"],
    pc_midi_all => ["ALL CHANNELS","TODOS LOS CANALES","TOUS LES CANAUX","ALLE KANÄLE","TUTTI I CANALI"],
    pc_midi_split => ["PER CHANNEL","POR CANAL","PAR CANAL","PRO KANAL","PER CANALE"],
    pc_midi_channel => ["CHANNEL","CANAL","CANAL","KANAL","CANALE"],
    pc_midi_instrument => ["INSTRUMENT","INSTRUMENTO","INSTRUMENT","INSTRUMENT","STRUMENTO"],
    pc_midi_off => ["OFF","NINGUNO","AUCUN","AUS","NESSUNO"],
    pc_midi_reset => ["RESET THIS INPUT","RESTABLECER ESTA ENTRADA","RÉINITIALISER CETTE ENTRÉE","EINGANG ZURÜCKSETZEN","RIPRISTINA QUESTO INGRESSO"],
    pc_no_midi => ["NO MIDI INPUTS DETECTED","NO SE DETECTARON ENTRADAS MIDI","AUCUNE ENTRÉE MIDI DÉTECTÉE","KEINE MIDI-EINGÄNGE ERKANNT","NESSUN INGRESSO MIDI RILEVATO"],
    pc_more => ["NEXT PAGE","PÁGINA SIGUIENTE","PAGE SUIVANTE","NÄCHSTE SEITE","PAGINA SUCCESSIVA"],
    pc_controls => ["CONTROL SETTINGS","CONFIGURACIÓN DE CONTROLES","CONFIGURATION DES COMMANDES","STEUERUNG","CONFIGURAZIONE COMANDI"],
    pc_guitar_effects => ["GUITAR EFFECTS","EFECTOS DE GUITARRA","EFFETS DE GUITARE","GITARRENEFFEKTE","EFFETTI PER CHITARRA"],
    pc_skip_intro => ["SKIP INTRO","OMITIR INTRODUCCIÓN","PASSER L’INTRODUCTION","INTRO ÜBERSPRINGEN","SALTA INTRODUZIONE"],
    pc_updates => ["UPDATES","ACTUALIZACIONES","MISES À JOUR","UPDATES","AGGIORNAMENTI"],
    pc_installed_version => ["INSTALLED VERSION","VERSIÓN ACTUAL","VERSION INSTALLÉE","INSTALLIERTE VERSION","VERSIONE INSTALLATA"],
    pc_up_to_date => ["You're up to date.","El juego está al día.","Le jeu est à jour.","Das Spiel ist aktuell.","Il gioco è aggiornato."],
    pc_check_updates => ["CHECK FOR UPDATES","BUSCAR ACTUALIZACIONES","RECHERCHER DES MISES À JOUR","NACH UPDATES SUCHEN","CERCA AGGIORNAMENTI"],
    pc_checking_updates => ["Checking for updates…","Buscando actualizaciones…","Recherche de mises à jour…","Suche nach Updates…","Ricerca di aggiornamenti…"],
    pc_new_version => ["UPDATE AVAILABLE","ACTUALIZACIÓN DISPONIBLE","MISE À JOUR DISPONIBLE","UPDATE VERFÜGBAR","AGGIORNAMENTO DISPONIBILE"],
    pc_view_update => ["View update","Ver actualización","Voir la mise à jour","Update anzeigen","Vedi aggiornamento"],
    pc_update_now => ["UPDATE","ACTUALIZAR","METTRE À JOUR","AKTUALISIEREN","AGGIORNA"],
    pc_downloading => ["Downloading and verifying…","Descargando y verificando…","Téléchargement et vérification…","Download und Prüfung…","Download e verifica…"],
    pc_ready_update => ["READY TO INSTALL","LISTA PARA INSTALAR","PRÊTE À INSTALLER","BEREIT ZUR INSTALLATION","PRONTO PER L’INSTALLAZIONE"],
    pc_restart_update => ["RESTART AND UPDATE","REINICIAR Y ACTUALIZAR","REDÉMARRER ET METTRE À JOUR","NEU STARTEN UND AKTUALISIEREN","RIAVVIA E AGGIORNA"],
    pc_restart_hint => ["The game will reopen after installation.","El juego se volverá a abrir después de la instalación.","Le jeu se relancera après l’installation.","Das Spiel startet nach der Installation neu.","Il gioco si riaprirà dopo l’installazione."],
    pc_preparing_update => ["Preparing to restart…","Preparando el reinicio…","Préparation du redémarrage…","Neustart wird vorbereitet…","Preparazione del riavvio…"],
    pc_update_error => ["Update failed. Please try again.","No se pudo actualizar. Vuelve a intentarlo.","Échec de la mise à jour. Réessaie.","Update fehlgeschlagen. Versuche es erneut.","Aggiornamento non riuscito. Riprova."],
    pc_use_installer => ["Open the installed copy to update.","Abre la copia instalada para actualizar.","Ouvre le jeu installé pour le mettre à jour.","Öffne das installierte Spiel für Updates.","Apri la copia installata per aggiornare."],
    pc_audio => ["AUDIO DEVICES","DISPOSITIVOS DE AUDIO","PÉRIPHÉRIQUES AUDIO","AUDIOGERÄTE","DISPOSITIVI AUDIO"],
    pc_audio_output => ["AUDIO OUTPUT","SALIDA DE AUDIO","SORTIE AUDIO","AUDIOAUSGABE","USCITA AUDIO"],
    pc_preferred_mic => ["PREFERRED MIC","MICRÓFONO PREFERIDO","MICRO PRÉFÉRÉ","BEVORZUGTES MIKRO","MICROFONO PREFERITO"],
    pc_mic_test => ["TEST MICROPHONE","PROBAR MICRÓFONO","TESTER LE MICRO","MIKROFON TESTEN","PROVA MICROFONO"],
    pc_stop_test => ["STOP TEST","DETENER PRUEBA","ARRÊTER LE TEST","TEST BEENDEN","TERMINA PROVA"],
    pc_mic_gain => ["MIC VOLUME","VOLUMEN DEL MICRO","VOLUME DU MICRO","MIKROFONLAUTSTÄRKE","VOLUME MICROFONO"],
    pc_monitor => ["HEAR MY VOICE","ESCUCHAR MI VOZ","ENTENDRE MA VOIX","MEINE STIMME HÖREN","ASCOLTA LA MIA VOCE"],
    pc_system_output => ["SYSTEM DEFAULT","DEL SISTEMA","PAR DÉFAUT","SYSTEMSTANDARD","DI SISTEMA"],
    pc_auto_mic => ["AUTOMATIC","AUTOMÁTICO","AUTOMATIQUE","AUTOMATISCH","AUTOMATICO"],
    pc_display => ["GRAPHICS & DISPLAY","GRÁFICOS Y PANTALLA","GRAPHISMES ET AFFICHAGE","GRAFIK UND ANZEIGE","GRAFICA E SCHERMO"],
    pc_graphics_tab => ["GRAPHICS","GRÁFICOS","GRAPHISMES","GRAFIK","GRAFICA"],
    pc_reconstruction => ["UPSCALING MODE","MODO DE ESCALADO","MODE DE MISE À L'ÉCHELLE","SKALIERUNGSMODUS","MODALITÀ DI SCALING"],
    pc_display_tab => ["DISPLAY","PANTALLA","AFFICHAGE","ANZEIGE","SCHERMO"],
    pc_custom_quality => ["CUSTOM","PERSONALIZADA","PERSONNALISÉE","INDIVIDUELL","PERSONALIZZATA"],
    pc_anti_aliasing => ["ANTI-ALIASING","ANTIALIASING","ANTICRÉNELAGE","KANTENGLÄTTUNG","ANTIALIASING"],
    pc_anisotropy => ["ANISOTROPIC FILTERING","FILTRADO ANISOTRÓPICO","FILTRAGE ANISOTROPE","ANISOTROPE FILTERUNG","FILTRO ANISOTROPO"],
    pc_depth_of_field => ["DEPTH OF FIELD","PROFUNDIDAD DE CAMPO","PROFONDEUR DE CHAMP","TIEFENSCHÄRFE","PROFONDITÀ DI CAMPO"],
    pc_enhanced => ["ENHANCED","MEJORADA","AMÉLIORÉE","VERBESSERT","MIGLIORATA"],
    pc_smooth_gradients => ["SMOOTH GRADIENTS","SUAVIZAR DEGRADADOS","DÉGRADÉS LISSES","WEICHE FARBVERLÄUFE","SFUMATURE UNIFORMI"],
    pc_scaling_profile => ["UPSCALING PRESET","PERFIL DE ESCALADO","PRÉRÉGLAGE","SKALIERUNGSPROFIL","PROFILO DI SCALING"],
    pc_native_aa => ["NATIVE AA","AA NATIVO","AA NATIF","NATIVES AA","AA NATIVO"],
    pc_scaling_quality => ["QUALITY","CALIDAD","QUALITÉ","QUALITÄT","QUALITÀ"],
    pc_scaling_balanced => ["BALANCED","EQUILIBRADO","ÉQUILIBRÉ","AUSGEWOGEN","BILANCIATO"],
    pc_scaling_performance => ["PERFORMANCE","RENDIMIENTO","PERFORMANCE","LEISTUNG","PRESTAZIONI"],
    pc_native_filter => ["ORIGINAL","ORIGINAL","D’ORIGINE","ORIGINAL","ORIGINALE"],
    pc_aa_off => ["OFF","DESACTIVADO","DÉSACTIVÉ","AUS","DISATTIVATO"],
    pc_aa_standard => ["STANDARD","ESTÁNDAR","STANDARD","STANDARD","STANDARD"],
    pc_aa_high => ["HIGH","ALTO","ÉLEVÉ","HOCH","ALTO"],
    pc_mode => ["DISPLAY MODE","MODO DE PANTALLA","MODE D’AFFICHAGE","ANZEIGEMODUS","MODALITÀ SCHERMO"],
    pc_fullscreen => ["FULLSCREEN","COMPLETA","PLEIN ÉCRAN","VOLLBILD","SCHERMO INTERO"],
    pc_display_saved => ["CHANGES SAVED","CAMBIOS GUARDADOS","MODIFICATIONS ENREGISTRÉES","GESPEICHERT","MODIFICHE SALVATE"],
    pc_change_option => ["TOGGLE OPTION","CAMBIAR OPCIÓN","MODIFIER L’OPTION","OPTION ÄNDERN","CAMBIA OPZIONE"],
    pc_change_setting => ["CHANGE SETTING","CAMBIAR CONFIGURACIÓN","MODIFIER LE RÉGLAGE","EINSTELLUNG ÄNDERN","MODIFICA IMPOSTAZIONE"],
    pc_confirm_setting => ["CONFIRM SETTING","CONFIRMAR CONFIGURACIÓN","VALIDER LE RÉGLAGE","EINSTELLUNG BESTÄTIGEN","CONFERMA IMPOSTAZIONE"],
    pc_window => ["WINDOWED","EN VENTANA","FENÊTRÉ","FENSTER","IN FINESTRA"],
    pc_resolution => ["OUTPUT RESOLUTION","RESOLUCIÓN DE SALIDA","RÉSOLUTION DE SORTIE","AUSGABEAUFLÖSUNG","RISOLUZIONE DI USCITA"],
    pc_scene_resolution => ["INTERNAL RESOLUTION","RESOLUCIÓN INTERNA","RÉSOLUTION INTERNE","INTERNE AUFLÖSUNG","RISOLUZIONE INTERNA"],
    pc_save_restart => ["SAVE FOR NEXT START","GUARDAR PARA EL PRÓXIMO INICIO","ENREGISTRER POUR LE PROCHAIN LANCEMENT","FÜR NÄCHSTEN START SPEICHERN","SALVA PER IL PROSSIMO AVVIO"],
    pc_restart_pending => ["SAVED - RESTART REQUIRED","GUARDADO - REINICIO NECESARIO","ENREGISTRÉ - REDÉMARRAGE REQUIS","GESPEICHERT - NEUSTART NÖTIG","SALVATO - RIAVVIO NECESSARIO"],
    pc_scene_quality => ["GRAPHICS QUALITY","CALIDAD GRÁFICA","QUALITÉ GRAPHIQUE","GRAFIKQUALITÄT","QUALITÀ GRAFICA"],
    pc_classic => ["CLASSIC","CLÁSICA","CLASSIQUE","KLASSISCH","CLASSICA"],
    pc_balanced => ["BALANCED","EQUILIBRADA","ÉQUILIBRÉE","AUSGEWOGEN","BILANCIATA"],
    pc_high => ["HIGH","ALTA","ÉLEVÉE","HOCH","ALTA"],
    pc_vsync => ["VERTICAL SYNC","SINCRONIZACIÓN VERTICAL","SYNCHRONISATION VERTICALE","VERTIKALE SYNCHRONISATION","SINCRONIZZAZIONE VERTICALE"],
    pc_frame_limit => ["FPS LIMIT","LÍMITE DE FPS","LIMITE D’IPS","FPS-LIMIT","LIMITE FPS"],
    pc_unlimited => ["UNLIMITED","SIN LÍMITE","ILLIMITÉ","UNBEGRENZT","ILLIMITATO"],
    pc_show_performance => ["SHOW PERFORMANCE","MOSTRAR RENDIMIENTO","AFFICHER LES PERFORMANCES","LEISTUNG ANZEIGEN","MOSTRA PRESTAZIONI"],
    pc_unavailable => ["UNAVAILABLE","NO DISPONIBLE","INDISPONIBLE","NICHT VERFÜGBAR","NON DISPONIBILE"],
    pc_keep_question => ["KEEP THESE DISPLAY SETTINGS?", "¿CONSERVAR ESTOS CAMBIOS?", "GARDER CES RÉGLAGES ?", "ANZEIGEEINSTELLUNGEN BEHALTEN?", "MANTENERE LE MODIFICHE?"],
    pc_keep_output => ["KEEP CHANGES","CONSERVAR CAMBIOS","CONSERVER","BEHALTEN","MANTIENI"],
    pc_revert_output => ["REVERT CHANGES","REVERTIR CAMBIOS","RÉTABLIR","ZURÜCKSETZEN","RIPRISTINA"],
    pc_revert_timer => ["REVERTING IN {n} S","SE REVERTIRÁN EN {n} S","RETOUR DANS {n} S","ZURÜCKSETZEN IN {n} S","RIPRISTINO TRA {n} S"],
    pc_display_error => ["CHECK DISPLAY SETTINGS","REVISA LA CONFIGURACIÓN","VÉRIFIEZ LES PARAMÈTRES","EINSTELLUNGEN PRÜFEN","VERIFICA LE IMPOSTAZIONI"],
    pc_strings => ["GUITAR AND BASS","GUITARRA Y BAJO","GUITARE ET BASSE","GITARRE UND BASS","CHITARRA E BASSO"],
    pc_restore => ["RESTORE DEFAULTS","RESTABLECER CONTROLES","RÉTABLIR PAR DÉFAUT","STANDARD WIEDERHERSTELLEN","RIPRISTINA PREDEFINITI"],
    pc_keyboard_mouse => ["KEYBOARD AND MOUSE","TECLADO Y MOUSE","CLAVIER ET SOURIS","TASTATUR UND MAUS","TASTIERA E MOUSE"],
    pc_primary => ["PRIMARY","PRINCIPAL","PRINCIPALE","PRIMÄR","PRINCIPALE"],
    pc_alternate => ["ALTERNATE","ALTERNATIVA","SECONDAIRE","ALTERNATIV","ALTERNATIVA"],
    pc_disconnected => ["NO CONTROLLER CONNECTED","NINGÚN MANDO CONECTADO","AUCUNE MANETTE CONNECTÉE","KEIN GAMEPAD VERBUNDEN","NESSUN GAMEPAD CONNESSO"],
    pc_press_key => ["PRESS A KEY OR BUTTON","PULSA UNA TECLA O BOTÓN","APPUIE SUR UNE TOUCHE OU UN BOUTON","TASTE DRÜCKEN","PREMI UN TASTO O UN PULSANTE"],
    pc_green => ["GREEN","VERDE","VERT","GRÜN","VERDE"],
    pc_red => ["RED","ROJO","ROUGE","ROT","ROSSO"],
    pc_yellow => ["YELLOW","AMARILLO","JAUNE","GELB","GIALLO"],
    pc_blue => ["BLUE","AZUL","BLEU","BLAU","BLU"],
    pc_orange => ["ORANGE","NARANJA","ORANGE","ORANGE","ARANCIONE"],
    pc_kick => ["KICK","BOMBO","GROSSE CAISSE","BASSDRUM","GRANCASSA"],
    pc_red_pad => ["RED PAD","PAD ROJO","PAD ROUGE","ROTES PAD","PAD ROSSO"],
    pc_yellow_tom => ["YELLOW TOM","TOM AMARILLO","TOM JAUNE","GELBES TOM","TOM GIALLO"],
    pc_blue_tom => ["BLUE TOM","TOM AZUL","TOM BLEU","BLAUES TOM","TOM BLU"],
    pc_green_tom => ["GREEN TOM","TOM VERDE","TOM VERT","GRÜNES TOM","TOM VERDE"],
    pc_yellow_cymbal => ["YELLOW CYMBAL","PLATO AMARILLO","CYMBALE JAUNE","GELBES BECKEN","PIATTO GIALLO"],
    pc_blue_cymbal => ["BLUE CYMBAL","PLATO AZUL","CYMBALE BLEUE","BLAUES BECKEN","PIATTO BLU"],
    pc_green_cymbal => ["GREEN CYMBAL","PLATO VERDE","CYMBALE VERTE","GRÜNES BECKEN","PIATTO VERDE"],
    pc_beatlemania => ["BEATLEMANIA","BEATLEMANÍA","BEATLEMANIA","BEATLEMANIA","BEATLEMANIA"],
    pc_strum_up => ["STRUM UP","RASGUEO ARRIBA","GRATTER VERS LE HAUT","ANSCHLAG HOCH","PENNATA IN SU"],
    pc_strum_down => ["STRUM DOWN","RASGUEO ABAJO","GRATTER VERS LE BAS","ANSCHLAG RUNTER","PENNATA IN GIÙ"],
    pc_move => ["MOVE","CAMBIAR","CHANGER","WECHSELN","CAMBIA"],
    pc_choose => ["CHOOSE","ELEGIR","CHOISIR","WÄHLEN","SCEGLI"],
    pc_taken => ["TAKEN","OCUPADO","PRIS","BELEGT","OCCUPATO"],
    pc_no_mic => ["NO MIC","SIN MICRO","SANS MICRO","KEIN MIKRO","SENZA MIC"],
    pc_unbound => ["UNBOUND","SIN MAPEO","NON ASSIGNÉ","UNBELEGT","NON ASSEGN."],
    pc_offline => ["OFFLINE","SIN SEÑAL","HORS LIGNE","GETRENNT","OFFLINE"],
    pc_mic_required => ["MIC REQUIRED","REQUIERE MICRÓFONO","MICRO REQUIS","MIKROFON ERFORDERLICH","MICROFONO RICHIESTO"],
    pc_add_mic => ["ADD MICROPHONE","AGREGAR MICRÓFONO","AJOUTER UN MICRO","MIKROFON HINZUFÜGEN","AGGIUNGI MICROFONO"],
    pc_all_ready => ["EVERYONE IS READY","¡TODOS LISTOS!","TOUT LE MONDE EST PRÊT","ALLE BEREIT!","TUTTI PRONTI!"],
    pc_join_hint => ["ACTIVATE ONLY THE DEVICES YOU WANT TO USE","ACTIVA SOLO LOS DISPOSITIVOS QUE VAYAS A USAR","ACTIVE UNIQUEMENT LES PÉRIPHÉRIQUES À UTILISER","AKTIVIERE NUR DIE GERÄTE, DIE DU BENUTZEN WILLST","ATTIVA SOLO I DISPOSITIVI CHE VUOI USARE"],
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_supported_language_has_a_complete_catalog() {
        for (index, language) in [*b"eng\0", *b"esl\0", *b"fre\0", *b"deu\0", *b"ita\0"]
            .into_iter()
            .enumerate()
        {
            let source = LocaleSource {
                language,
                ..Default::default()
            };
            assert_eq!(source.column(), index);
            Labels::new(source).verify_translations();
        }
    }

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
