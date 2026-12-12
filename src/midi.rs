use crate::config::MidiSettings;
use anyhow::{Context, Result, bail};
use crossbeam_channel::Sender;
use midir::{Ignore, MidiInput, MidiInputConnection};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PedalEvent {
    pub pedal: &'static str,
    pub pressed: bool,
    pub note: u8,
    pub velocity: u8,
}

pub struct MidiPedals {
    _connection: MidiInputConnection<()>,
    pub port_name: String,
}

impl MidiPedals {
    pub fn start(config: &MidiSettings, events: Sender<PedalEvent>) -> Result<Option<Self>> {
        if !config.enabled {
            return Ok(None);
        }
        let mut input = MidiInput::new("bass-loaded").context("creating MIDI input")?;
        input.ignore(Ignore::Sysex | Ignore::Time | Ignore::ActiveSense);
        let ports = input.ports();
        if ports.is_empty() {
            log::warn!("no MIDI input ports found; pedals are disabled");
            return Ok(None);
        }
        let index = select_port(&input, &ports, config.port_name_contains.as_deref())?;
        let port = ports[index].clone();
        let port_name = input
            .port_name(&port)
            .unwrap_or_else(|_| "unknown MIDI input".into());
        let kick = config.kick_note;
        let hihat = config.hihat_note;
        let connection = input
            .connect(
                &port,
                "pedals",
                move |_timestamp, message, _| {
                    if let Some(event) = decode_message(message, kick, hihat) {
                        let _ = events.try_send(event);
                    }
                },
                (),
            )
            .map_err(|error| anyhow::anyhow!("opening MIDI input: {error}"))?;
        log::info!("MIDI pedals connected to {port_name}");
        Ok(Some(Self {
            _connection: connection,
            port_name,
        }))
    }
}

pub fn input_port_names() -> Result<Vec<String>> {
    let input = MidiInput::new("bass-loaded-midi-probe").context("creating MIDI input")?;
    Ok(input
        .ports()
        .iter()
        .map(|port| {
            input
                .port_name(port)
                .unwrap_or_else(|_| "unknown MIDI input".into())
        })
        .collect())
}

fn select_port(
    input: &MidiInput,
    ports: &[midir::MidiInputPort],
    requested: Option<&str>,
) -> Result<usize> {
    let names: Vec<String> = ports
        .iter()
        .map(|port| input.port_name(port).unwrap_or_default())
        .collect();
    select_port_index(&names, requested)
}

fn select_port_index(names: &[String], requested: Option<&str>) -> Result<usize> {
    if names.is_empty() {
        bail!("no MIDI input ports found");
    }
    if let Some(requested) = requested.filter(|name| !name.is_empty()) {
        let needle = requested.to_lowercase();
        return names
            .iter()
            .position(|name| name.to_lowercase().contains(&needle))
            .with_context(|| format!("no MIDI port contains '{requested}'"));
    }

    // Never default to a virtual router when a physical controller is present.
    // Prefer the DTX explicitly, then fall back to the first non-virtual port.
    Ok(names
        .iter()
        .position(|name| name.to_lowercase().contains("dtx"))
        .or_else(|| {
            names.iter().position(|name| {
                let name = name.to_lowercase();
                !name.contains("midi through") && !name.starts_with("pipewire")
            })
        })
        .unwrap_or(0))
}

fn decode_message(message: &[u8], kick: u8, hihat: u8) -> Option<PedalEvent> {
    if message.len() < 3 {
        return None;
    }
    // Mask off the channel: the DTX transmits drum notes on channel 10.
    let command = message[0] & 0xf0;
    let note = message[1];
    let velocity = message[2];
    let pedal = if note == kick {
        "kick"
    } else if note == hihat {
        "hihat"
    } else {
        return None;
    };
    let pressed = match command {
        0x90 if velocity > 0 => true,
        0x80 | 0x90 => false,
        _ => return None,
    };
    Some(PedalEvent {
        pedal,
        pressed,
        note,
        velocity,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_dtx_kick_on_channel_ten() {
        let event = decode_message(&[0x99, 36, 100], 36, 44).unwrap();
        assert_eq!(event.pedal, "kick");
        assert!(event.pressed);
        assert_eq!(event.note, 36);
        assert_eq!(event.velocity, 100);
        assert!(!decode_message(&[0x99, 36, 0], 36, 44).unwrap().pressed);
    }

    #[test]
    fn decodes_dtx_hihat_press_and_release() {
        let pressed = decode_message(&[0x99, 44, 52], 36, 44).unwrap();
        assert_eq!(pressed.pedal, "hihat");
        assert!(pressed.pressed);
        assert!(!decode_message(&[0x99, 44, 0], 36, 44).unwrap().pressed);
        assert!(!decode_message(&[0x89, 44, 0], 36, 44).unwrap().pressed);
    }

    #[test]
    fn ignores_dtx_hihat_position_and_unmapped_messages() {
        assert!(decode_message(&[0xb9, 4, 127], 36, 44).is_none());
        assert!(decode_message(&[0x99, 40, 100], 36, 44).is_none());
        assert!(decode_message(&[0x99, 36], 36, 44).is_none());
    }

    #[test]
    fn automatic_selection_prefers_the_dtx_over_virtual_ports() {
        let names = vec![
            "Midi Through:Midi Through Port-0".into(),
            "DTX Drums:DTX Drums MIDI 1".into(),
            "PipeWire-System:input".into(),
        ];
        assert_eq!(select_port_index(&names, None).unwrap(), 1);
    }

    #[test]
    fn automatic_selection_skips_virtual_ports_for_other_hardware() {
        let names = vec![
            "Midi Through:Midi Through Port-0".into(),
            "Other USB Drum Kit:MIDI 1".into(),
        ];
        assert_eq!(select_port_index(&names, None).unwrap(), 1);
    }

    #[test]
    fn explicit_port_selection_still_wins() {
        let names = vec![
            "DTX Drums:DTX Drums MIDI 1".into(),
            "Other USB Drum Kit:MIDI 1".into(),
        ];
        assert_eq!(select_port_index(&names, Some("other usb")).unwrap(), 1);
        assert!(select_port_index(&names, Some("missing")).is_err());
    }
}
