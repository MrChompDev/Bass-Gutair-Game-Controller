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
    assert!(count >= 6, "expected all game profiles to be present");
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
