use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

pub const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
pub const STANDARD_BASS: [BassString; 4] = [
    BassString::new("E", 28),
    BassString::new("A", 33),
    BassString::new("D", 38),
    BassString::new("G", 43),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Note {
    midi: u8,
}

impl Note {
    pub const MIN: u8 = 0;
    pub const MAX: u8 = 127;

    pub fn new(midi: u8) -> Self {
        assert!(midi <= Self::MAX, "MIDI notes must be in 0..=127");
        Self { midi }
    }

    pub fn from_frequency(frequency_hz: f32) -> Option<(Self, f32)> {
        if !frequency_hz.is_finite() || frequency_hz <= 0.0 {
            return None;
        }
        let exact = 69.0 + 12.0 * (frequency_hz / 440.0).log2();
        let midi = exact.round();
        if !(0.0..=127.0).contains(&midi) {
            return None;
        }
        Some((Self::new(midi as u8), (exact - midi) * 100.0))
    }

    pub const fn midi(self) -> u8 {
        self.midi
    }

    pub const fn octave(self) -> i8 {
        (self.midi / 12) as i8 - 1
    }

    pub fn pitch_class(self) -> &'static str {
        NOTE_NAMES[self.midi as usize % 12]
    }

    pub fn frequency(self) -> f32 {
        440.0 * 2.0_f32.powf((self.midi as f32 - 69.0) / 12.0)
    }

    pub fn positions(self, max_fret: u8) -> Vec<FretPosition> {
        STANDARD_BASS
            .iter()
            .filter_map(|string| string.position_of(self, max_fret))
            .collect()
    }
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.pitch_class(), self.octave())
    }
}

#[derive(Debug, thiserror::Error)]
#[error("invalid note '{0}'; expected names such as E1, F#1 or G2")]
pub struct ParseNoteError(String);

impl FromStr for Note {
    type Err = ParseNoteError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let invalid = || ParseNoteError(value.to_owned());
        let (name, octave) = value.split_at(
            value
                .find(|c: char| c == '-' || c.is_ascii_digit())
                .ok_or_else(invalid)?,
        );
        let pitch_class = NOTE_NAMES
            .iter()
            .position(|candidate| *candidate == name)
            .ok_or_else(invalid)? as i16;
        let octave = octave.parse::<i16>().map_err(|_| invalid())?;
        let midi = (octave + 1) * 12 + pitch_class;
        if !(0..=127).contains(&midi) {
            return Err(invalid());
        }
        Ok(Self::new(midi as u8))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BassString {
    pub name: &'static str,
    pub open_note: Note,
}

impl BassString {
    pub const fn new(name: &'static str, open_midi: u8) -> Self {
        Self {
            name,
            open_note: Note::new(open_midi),
        }
    }

    pub fn note_at(self, fret: u8) -> Option<Note> {
        let midi = self.open_note.midi as u16 + fret as u16;
        (midi <= Note::MAX as u16).then(|| Note::new(midi as u8))
    }

    pub fn position_of(self, note: Note, max_fret: u8) -> Option<FretPosition> {
        let fret = note.midi as i16 - self.open_note.midi as i16;
        (0..=max_fret as i16)
            .contains(&fret)
            .then_some(FretPosition {
                string: self,
                fret: fret as u8,
                note,
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FretPosition {
    pub string: BassString,
    pub fret: u8,
    pub note: Note,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_midi_and_frequency_to_notes() {
        assert_eq!(Note::new(28).to_string(), "E1");
        assert_eq!(Note::new(30).to_string(), "F#1");
        assert_eq!(Note::new(60).to_string(), "C4");
        let (note, cents) = Note::from_frequency(41.203).unwrap();
        assert_eq!(note.to_string(), "E1");
        assert!(cents.abs() < 0.1);
    }

    #[test]
    fn parses_sharps_and_octaves() {
        assert_eq!("F#1".parse::<Note>().unwrap().midi(), 30);
        assert_eq!("A1".parse::<Note>().unwrap().midi(), 33);
        assert!("H2".parse::<Note>().is_err());
        assert!("C-2".parse::<Note>().is_err());
    }

    #[test]
    fn locates_notes_on_standard_bass() {
        let note = "G2".parse::<Note>().unwrap();
        let positions = note.positions(24);
        assert!(positions.contains(&FretPosition {
            string: STANDARD_BASS[0],
            fret: 15,
            note,
        }));
        assert!(positions.contains(&FretPosition {
            string: STANDARD_BASS[1],
            fret: 10,
            note,
        }));
        assert!(positions.contains(&FretPosition {
            string: STANDARD_BASS[2],
            fret: 5,
            note,
        }));
        assert!(positions.contains(&FretPosition {
            string: STANDARD_BASS[3],
            fret: 0,
            note,
        }));
        assert_eq!(Note::new(28).positions(24)[0].fret, 0);
    }
}
