//! Generate a literal song record. The game evaluates DTA, so never give it
//! the original text, even if the metadata preview parsed successfully.
use super::{Node, parse};
use std::fmt::Write;

fn quoted(value: &str) -> Option<String> {
    (!value.contains(['"', '\\']) && !value.chars().any(char::is_control))
        .then(|| format!("\"{value}\""))
}

fn symbol(value: &str) -> Option<&str> {
    (!value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_'))
    .then_some(value)
}

fn number(value: &str) -> Option<String> {
    if let Ok(integer) = value.parse::<i32>() {
        return Some(integer.to_string());
    }
    let real = value.parse::<f32>().ok()?;
    (real.abs() <= 10000.).then(|| format!("{real:?}"))
}

fn numbers(nodes: &[Node<'_>]) -> Option<String> {
    let values = nodes
        .iter()
        .map(|item| number(item.atom()?))
        .collect::<Option<Vec<_>>>()?;
    (!values.is_empty() && values.len() <= 32).then(|| values.join(" "))
}

fn mix(song: &Node<'_>, out: &mut String) -> Option<()> {
    let mut channels = None;
    for key in ["pans", "vols", "cores"] {
        let [array] = song.field(key)? else {
            return None;
        };
        let values = array.list()?;
        if channels
            .replace(values.len())
            .is_some_and(|n| n != values.len())
        {
            return None;
        }
        writeln!(out, "({key} ({}))", numbers(values)?).ok()?;
    }
    let [group] = song.field("tracks")? else {
        return None;
    };
    out.push_str("(tracks (");
    for track in group.list()? {
        let [part, channel] = track.list()? else {
            return None;
        };
        let indices = channel
            .list()
            .unwrap_or_else(|| std::slice::from_ref(channel));
        for index in indices {
            if index.atom()?.parse::<usize>().ok()? >= channels? {
                return None;
            }
        }
        write!(out, "({} ({}))", symbol(part.atom()?)?, numbers(indices)?).ok()?;
    }
    out.push_str("))\n");
    for key in ["drum_solo", "drum_freestyle"] {
        if let Some(section) = song.child(key) {
            let [array] = section.field("seqs")? else {
                return None;
            };
            write!(out, "({key} (seqs (").ok()?;
            for cue in array.list()? {
                write!(out, "{}.cue ", symbol(cue.atom()?.strip_suffix(".cue")?)?).ok()?;
            }
            out.push_str(")))\n");
        }
    }
    Some(())
}

pub(crate) fn record(bytes: &[u8]) -> Option<String> {
    let metadata = super::read(bytes)?;
    let mut source = std::str::from_utf8(bytes)
        .ok()?
        .trim_start_matches('\u{feff}');
    let roots = parse(&mut source, None, 0)?;
    let root = roots.first()?;
    let key = &metadata.key;
    let mut out = format!(
        "({key}\n(name {})\n(song_id {})\n(game_origin beatles)\n(downloaded TRUE)\n(song (name songs/{key}/{key})\n",
        quoted(&metadata.title)?,
        i32::try_from(metadata.id).ok()?
    );
    let song = root.child("song")?;
    mix(song, &mut out)?;
    for name in [
        "vocal_parts",
        "mute_volume",
        "mute_volume_vocals",
        "sfx_level",
    ] {
        if let Some(value) = song.value(name) {
            writeln!(out, "({name} {})", number(value)?).ok()?;
        }
    }
    out.push_str(")\n(rank ");
    let rank = root.child("rank")?;
    for name in ["drum", "guitar", "bass", "vocals", "band"] {
        if let Some(value) = rank.value(name) {
            write!(out, "({name} {})", value.parse::<u16>().ok()?).ok()?;
        }
    }
    out.push_str(")\n");
    for name in ["album_name", "date_released", "date_recorded"] {
        if let Some(value) = root.value(name) {
            writeln!(out, "({name} {})", quoted(value)?).ok()?;
        }
    }
    for name in [
        "song_scroll_speed",
        "album_track_number",
        "format",
        "version",
        "rating",
        "guide_pitch_volume",
        "song_length",
    ] {
        if let Some(value) = root.value(name) {
            writeln!(out, "({name} {})", number(value)?).ok()?;
        }
    }
    if let Some([start, end]) = root.field("preview") {
        let start = start.atom()?.parse::<i32>().ok()?;
        let end = end.atom()?.parse::<i32>().ok()?;
        if start < 0 || end <= start {
            return None;
        }
        writeln!(out, "(preview {start} {end})").ok()?;
    }
    for name in ["anim_tempo", "venue", "singer", "songtype"] {
        if let Some(items) = root.field(name) {
            write!(out, "({name}").ok()?;
            for item in items {
                write!(out, " {}", symbol(item.atom()?)?).ok()?;
            }
            out.push_str(")\n");
        }
    }
    if let Some(sounds) = root.field("loading_sounds") {
        out.push_str("(loading_sounds");
        for item in sounds {
            let name = item.atom()?;
            symbol(name.strip_prefix("vo_")?.strip_suffix(".mogg")?)?;
            write!(out, " {}", quoted(name)?).ok()?;
        }
        out.push_str(")\n");
    }
    out.push_str(")\n");
    Some(out)
}
