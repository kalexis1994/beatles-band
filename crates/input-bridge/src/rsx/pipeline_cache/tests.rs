use super::*;
use crate::{performance::Song, rsx::song_preload};
use std::{fs, io, path::PathBuf};

fn recipe() -> Recipe {
    Recipe {
        vertex: "vertex".into(),
        pixel: "pixel".into(),
        state: PipelineState {
            words: [0; 32],
            attribute_mask: 3,
        },
    }
}

#[test]
fn a_hit_requires_both_shader_sources_the_layout_and_every_state_word() {
    assert_eq!(size_of::<PipelineState>(), 132);
    let mut cache = Prepared::new();
    cache.insert(recipe(), 17);
    assert_eq!(cache.pipelines.get(&recipe()), Some(&17));
    for word in 0..32 {
        let mut other = recipe();
        other.state.words[word] = 1;
        assert!(!cache.pipelines.contains_key(&other));
    }
    for other in [
        Recipe {
            vertex: "new".into(),
            ..recipe()
        },
        Recipe {
            pixel: "new".into(),
            ..recipe()
        },
        Recipe {
            state: PipelineState {
                attribute_mask: 1,
                ..recipe().state
            },
            ..recipe()
        },
    ] {
        assert!(!cache.pipelines.contains_key(&other));
    }
}

#[test]
fn rejects_invalid_inputs_and_bounds_preparation_memory() {
    assert!(recipe().valid());
    assert!(
        !Recipe {
            vertex: "".into(),
            ..recipe()
        }
        .valid()
    );
    assert!(
        !Recipe {
            pixel: "truncated\0shader".into(),
            ..recipe()
        }
        .valid()
    );
    assert!(
        !Recipe {
            vertex: "x".repeat(MAX_SHADER_BYTES),
            ..recipe()
        }
        .valid()
    );
    let mut invalid = recipe();
    invalid.state.attribute_mask = 65536;
    assert!(!invalid.valid());
    let mut cache = Prepared::<usize>::new();
    cache.bytes = MAX_SOURCE_BYTES - recipe().bytes();
    assert!(cache.can_fit(&recipe()));
    cache.bytes += 1;
    assert!(!cache.can_fit(&recipe()));
    cache.bytes = 0;
    for id in 0..MAX_PIPELINES {
        cache.insert(
            Recipe {
                vertex: id.to_string(),
                ..recipe()
            },
            id,
        );
    }
    assert!(!cache.can_fit(&recipe()));
    assert!(Prepared::<usize>::new().can_fit(&recipe()));
}

struct Directory(PathBuf);
impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn shared_and_song_recipes_are_stored_separately() -> io::Result<()> {
    let dir =
        Directory(std::env::temp_dir().join(format!("band-song-recipes-{}", std::process::id())));
    fs::create_dir(&dir.0)?;
    let mut id = [0; 64];
    id[0] = b'a';
    let song = Song::parse(id).unwrap();
    let writer = storage::start_writer(dir.0.clone())?;
    assert!(writer.queue((Some(song), recipe())));
    drop(writer);
    storage::visit(&dir.0, |_| unreachable!(), |_, count| assert_eq!(count, 0))?;
    let mut loaded = Vec::new();
    storage::visit(
        &song_preload::directory(&dir.0, song),
        |item| {
            loaded.push(item);
            true
        },
        |_, _| {},
    )?;
    assert_eq!(loaded, [recipe()]);
    id[0] = b'b';
    assert!(!song_preload::directory(&dir.0, Song::parse(id).unwrap()).exists());
    Ok(())
}

#[test]
fn startup_covers_all_known_songs_and_deduplicates_by_full_recipe() -> io::Result<()> {
    let dir = Directory(std::env::temp_dir().join(format!("band-catalog-{}", std::process::id())));
    fs::create_dir(&dir.0)?;
    storage::save(&dir.0, &recipe())?;
    let name = storage::trace_file_name(&recipe()).unwrap();
    assert!(dir.0.join(&name).is_file());
    let mut companion = recipe();
    companion.state.words[18] = 2;
    assert_ne!(storage::trace_file_name(&companion).unwrap(), name);
    let first = dir.0.join("songs/song-first");
    let second = dir.0.join("songs/song-second");
    for folder in [&first, &second] {
        fs::create_dir_all(folder)?;
        storage::save(folder, &recipe())?;
    }
    fs::write(first.join("broken.json"), b"{}")?;
    fs::write(first.join("pending.tmp"), b"pending")?;
    let invalid = dir.0.join("songs/song-random");
    fs::create_dir(&invalid)?;
    storage::save(&invalid, &recipe())?;
    let mut unique = std::collections::HashSet::new();
    let mut progress = Vec::new();
    let report = catalog::visit(
        &dir.0,
        |item| {
            unique.insert(item);
            true
        },
        |done, total| progress.push((done, total)),
    )?;
    assert_eq!(report.songs, 2);
    assert_eq!(report.rejected, 1);
    assert!(!report.overflow);
    assert_eq!(progress, [(0, 4), (1, 4), (2, 4), (3, 4), (4, 4)]);
    assert_eq!(unique.len(), 1);
    storage::save(
        &second,
        &Recipe {
            pixel: "new".into(),
            ..recipe()
        },
    )?;
    let report = catalog::visit(&dir.0, |item| !unique.insert(item), |_, _| {})?;
    assert!(report.overflow);
    assert_eq!(unique.len(), 2);
    Ok(())
}

#[test]
fn queued_work_survives_shutdown_and_corruption_is_isolated() -> io::Result<()> {
    let path = std::env::temp_dir().join(format!("band-pipelines-{}", std::process::id()));
    fs::create_dir(&path)?;
    let dir = Directory(path);
    let mut updates = Vec::new();
    storage::visit(
        &dir.0,
        |_| unreachable!(),
        |n, total| updates.push((n, total)),
    )?;
    assert_eq!(updates, [(0, 0)]);
    let writer = storage::start_writer(dir.0.clone())?;
    assert!(writer.queue((None, recipe())));
    drop(writer);
    let path = fs::read_dir(&dir.0)?.next().unwrap()?.path();
    let mut loaded = Vec::new();
    assert_eq!(
        storage::visit(
            &dir.0,
            |entry| {
                loaded.push(entry);
                true
            },
            |_, _| {}
        )?,
        0
    );
    assert_eq!(loaded, [recipe()]);
    fs::write(&path, b"{}")?;
    fs::write(dir.0.join("partial.tmp"), b"unfinished")?;
    storage::save(
        &dir.0,
        &Recipe {
            pixel: "other".into(),
            ..recipe()
        },
    )?;
    loaded.clear();
    updates.clear();
    assert_eq!(
        storage::visit(
            &dir.0,
            |entry| {
                loaded.push(entry);
                true
            },
            |n, total| updates.push((n, total))
        )?,
        1
    );
    assert_eq!(updates, [(0, 2), (1, 2), (2, 2)]);
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].pixel, "other");
    Ok(())
}
