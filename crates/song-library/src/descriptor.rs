//! Read literal fields only. DTA command blocks are opaque to the importer.
use super::Song;
pub(crate) mod quickplay;

enum Node<'a> {
    Atom(&'a str),
    List(Vec<Node<'a>>),
    Command,
}

impl<'a> Node<'a> {
    fn atom(&self) -> Option<&'a str> {
        match self {
            Self::Atom(text) => Some(text),
            _ => None,
        }
    }

    fn list(&self) -> Option<&[Self]> {
        match self {
            Self::List(items) => Some(items),
            _ => None,
        }
    }

    fn child(&self, key: &str) -> Option<&Self> {
        let mut matches = self.list()?.iter().filter(|item| {
            item.list()
                .and_then(|items| items.first())
                .and_then(Self::atom)
                == Some(key)
        });
        let item = matches.next()?;
        matches.next().is_none().then_some(item)
    }

    fn field(&self, key: &str) -> Option<&[Self]> {
        Some(&self.child(key)?.list()?[1..])
    }

    fn value(&self, key: &str) -> Option<&'a str> {
        let [value] = self.field(key)? else {
            return None;
        };
        value
            .atom()
            .filter(|s| !s.trim().is_empty() && s.len() <= 160 && !s.chars().any(char::is_control))
    }
}

fn parse<'a>(source: &mut &'a str, end: Option<char>, depth: u8) -> Option<Vec<Node<'a>>> {
    if depth > 48 {
        return None;
    }
    let mut nodes = Vec::new();
    loop {
        *source = source.trim_start();
        let Some(ch) = source.chars().next() else {
            return end.is_none().then_some(nodes);
        };
        let token = *source;
        *source = &source[ch.len_utf8()..];
        match ch {
            ';' => *source = source.split_once('\n').map_or("", |(_, rest)| rest),
            ')' | '}' | ']' => return (end == Some(ch)).then_some(nodes),
            '(' | '{' | '[' => {
                let close = match ch {
                    '(' => ')',
                    '{' => '}',
                    _ => ']',
                };
                let items = parse(source, Some(close), depth + 1)?;
                nodes.push(if ch == '(' {
                    Node::List(items)
                } else {
                    Node::Command
                });
            }
            '"' | '\'' => {
                let (text, rest) = source.split_once(ch)?;
                *source = rest;
                nodes.push(Node::Atom(text));
            }
            _ => {
                let size = source
                    .find(|c: char| c.is_whitespace() || "(){}[];\"".contains(c))
                    .unwrap_or(source.len());
                let (text, rest) = token.split_at(size + ch.len_utf8());
                *source = rest;
                nodes.push(Node::Atom(text));
            }
        }
    }
}

fn valid_tracks(song: &Node<'_>) -> Option<()> {
    let [group] = song.field("tracks")? else {
        return None;
    };
    let tracks = group.list()?;
    if tracks.is_empty() {
        return None;
    }
    let mut instruments = std::collections::BTreeSet::new();
    for track in tracks {
        let [name, channels] = track.list()? else {
            return None;
        };
        let name = name.atom()?;
        if !matches!(name, "drum" | "bass" | "guitar" | "vocals") || !instruments.insert(name) {
            return None;
        }
        let channels = channels
            .list()
            .unwrap_or_else(|| std::slice::from_ref(channels));
        if channels.is_empty() {
            return None;
        }
        for channel in channels {
            channel.atom()?.parse::<u8>().ok()?;
        }
    }
    Some(())
}

pub(super) fn read(bytes: &[u8]) -> Option<Song> {
    let mut source = std::str::from_utf8(bytes)
        .ok()?
        .trim_start_matches('\u{feff}');
    let roots = parse(&mut source, None, 0)?;
    let [root] = roots.as_slice() else {
        return None;
    };
    let key = root.list()?.first()?.atom()?;
    if key.is_empty()
        || key.len() > 64
        || !key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        || root.value("game_origin")? != "beatles"
    {
        return None;
    }
    let id = root.value("song_id")?.parse::<u32>().ok()?;
    let song = root.child("song")?;
    valid_tracks(song)?;
    if id == 0 || song.value("name")? != format!("songs/{key}/{key}") {
        return None;
    }
    let rank = |name| root.child("rank")?.value(name)?.parse::<u16>().ok();
    Some(Song {
        ranks: super::Ranks {
            guitar: rank("guitar"),
            bass: rank("bass"),
            drums: rank("drum"),
            vocals: rank("vocals"),
        },
        duration_ms: root
            .value("song_length")
            .and_then(|s| s.parse().ok())
            .filter(|n| *n > 0),
        cover: None,
        id,
        key: key.to_owned(),
        title: root.value("name")?.to_owned(),
        chart_title_id: None,
        album: root.value("album_name").unwrap_or_default().to_owned(),
        year: root
            .value("date_released")
            .and_then(|date| date.get(..4)?.parse().ok()),
        vocal_parts: song
            .value("vocal_parts")
            .and_then(|s| s.parse().ok())
            .filter(|n| (1..=3).contains(n)),
    })
}
