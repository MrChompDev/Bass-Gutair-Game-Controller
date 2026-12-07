from bass_loaded.audio.pitch import PitchDetector


def test_midi_to_note():
    assert PitchDetector.midi_to_note(28) == "E1"
    assert PitchDetector.midi_to_note(33) == "A1"
    assert PitchDetector.midi_to_note(60) == "C4"
    assert PitchDetector.midi_to_note(30) == "F#1"
