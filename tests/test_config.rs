use bass_loaded::config::{Profile, Settings};
use std::fs;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn example_settings_are_valid() {
    let settings = Settings::load(root().join("config/settings.example.json")).unwrap();
    settings.validate().unwrap();
}

#[test]
fn every_shipped_profile_loads_and_validates() {
    let directory = root().join("config/profiles");
    let mut count = 0;
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|value| value.to_str()) != Some("json") {
            continue;
        }
        let profile =
            Profile::load(&path).unwrap_or_else(|error| panic!("{}: {error:#}", path.display()));
        assert!(!profile.name.is_empty());
        count += 1;
    }
    assert!(count >= 7, "expected all game profiles to be present");
}

#[test]
fn minecraft_profile_has_complete_hotbar_and_pedal_mappings() {
    let profile = Profile::load(root().join("config/profiles/minecraft.json")).unwrap();
    assert_eq!(profile.game, "Minecraft");

    for note in [
        "E1", "F1", "F#1", "G1", "G#1", "A1", "A#1", "B1", "C2", "C#2", "D2", "D#2", "E2", "F2",
        "F#2", "G2", "G#2", "A2", "A#2",
    ] {
        assert!(profile.notes.contains_key(note), "missing note: {note}");
    }

    for (pedal, direction) in [("kick", "left"), ("hihat", "right")] {
        let action = &profile.pedals[pedal];
        assert_eq!(action.direction.as_deref(), Some(direction));
    }
}

#[test]
fn default_profile_notes_have_string_and_fret_positions() {
    let profile = Profile::load(root().join("config/profiles/default.json")).unwrap();
    for name in profile.notes.keys() {
        let note = name.parse::<bass_loaded::Note>().unwrap();
        assert!(
            !note.positions(24).is_empty(),
            "{name} is not playable on the standard bass board"
        );
    }
}
