use super::*;
use crate::{
    performance_overlay::{
        history::{Frame, Summary},
        settings::Settings,
    },
    ui_locale::{Labels, LocaleSource},
};

#[test]
fn panels_fit_and_distinguish_long_frames() {
    let fonts = crate::render::ui_fonts();
    let mut times = vec![16.67; 120];
    for (i, t) in times.iter_mut().enumerate() {
        *t += ((i * 13 % 23) as f32 - 11.) * 0.22;
    }
    times[68] = 31.4;
    times[92] = 25.6;
    let mut view = Snapshot {
        stats: Summary {
            fps: 59.8,
            low: 39.1,
            peak: 31.4,
            times,
            average: Frame {
                ms: 16.72,
                wait_ms: 2.12,
                draws: 166,
            },
        },
        labels: Labels::new(LocaleSource {
            language: *b"esl\0",
            ..Default::default()
        })
        .into(),
        settings: Settings::default(),
        output: [1920, 1080],
        hdr: true,
        vsync: true,
        pipelines: 145,
        video_bytes: 1650000000,
    };
    let resources = Resources {
        game: Some(18.),
        system: Some(30.),
        ram: Some(1577000000),
    };
    for mode in [Mode::Compact, Mode::Full] {
        view.settings.mode = mode;
        let panel = paint(&view, resources, &fonts).unwrap();
        assert_eq!(panel.width(), 344);
        assert_eq!(panel.height(), if mode == Mode::Full { 379 } else { 146 });
        assert_eq!(panel.pixel(0, 0).unwrap().alpha(), 0);
        assert!(panel.pixels().iter().any(|p| p.alpha() == 255));
    }
    for language in [*b"eng\0", *b"esl\0", *b"fre\0", *b"deu\0", *b"ita\0"] {
        view.labels = Labels::new(LocaleSource {
            language,
            ..Default::default()
        })
        .into();
        let svg = artwork(&view, resources, 344, 379, 379);
        assert!(svg.contains(view.labels.pc_frame_time.as_ref()));
        assert!(svg.contains(view.labels.pc_gpu_wait.as_ref()));
        assert!(svg.contains(view.labels.pc_perf_on.as_ref()));
    }
    view.settings.scale_percent = 200;
    view.output = [1280, 720];
    let small = paint(&view, resources, &fonts).unwrap();
    assert!(small.width() < 1280 && small.height() < 720);
}
