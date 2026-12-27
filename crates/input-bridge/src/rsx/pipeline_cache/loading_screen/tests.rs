use super::*;

#[test]
fn configured_language_takes_priority_over_the_windows_language() {
    assert_eq!(language(Some("es"), 0x0409), *b"esl\0");
    assert_eq!(language(Some("2"), 0x040a), *b"fre\0");
    assert_eq!(language(None, 0x2c0a), *b"esl\0");
    assert_eq!(language(Some(""), 0x0407), *b"deu\0");
    assert_eq!(language(None, 0x0410), *b"ita\0");
    assert_eq!(language(None, 0), *b"eng\0");
}

#[test]
fn empty_cache_and_completed_preparation_have_distinct_status() {
    let labels = Labels::new(LocaleSource {
        language: *b"esl\0",
        ..Default::default()
    });
    let empty = status(&labels, None);
    assert!(empty.contains("INICIANDO EL JUEGO"));
    assert!(!empty.contains('%'));
    let compiling = status(&labels, Some(37));
    assert!(compiling.contains("PREPARANDO SHADERS"));
    assert!(compiling.contains("37%"));
    let ready = status(&labels, Some(100));
    assert!(ready.contains("INICIANDO EL JUEGO"));
    assert!(ready.contains("100%"));
}

#[test]
fn the_bar_fills_in_proportion_to_processed_files_and_resets_between_frames() {
    let mut canvas = Canvas::new(backdrop::fallback().unwrap()).unwrap();
    let options = usvg::Options::default();
    let labels = Labels::default();
    let mut sample = |percent| {
        let tree = usvg::Tree::from_str(&status(&labels, Some(percent)), &options).unwrap();
        canvas.draw(&tree);
        let filled = |x| {
            let pixel = canvas.frame.pixel(x, Canvas::TOP as u32 + 99).unwrap();
            // The Windows bitmap stores the gold fill in BGRA order.
            (pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()) == (55, 227, 255, 255)
        };
        [filled(780), filled(1140)]
    };
    assert_eq!(sample(50), [true, false]);
    assert_eq!(sample(100), [true, true]);
    assert_eq!(sample(0), [false, false]);
}
