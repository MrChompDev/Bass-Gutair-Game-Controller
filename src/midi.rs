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

fn select_port(
    input: &MidiInput,
    ports: &[midir::MidiInputPort],
    requested: Option<&str>,
) -> Result<usize> {
    if let Some(requested) = requested.filter(|name| !name.is_empty()) {
        let needle = requested.to_lowercase();
        for (index, port) in ports.iter().enumerate() {
            if input
                .port_name(port)
                .unwrap_or_default()
                .to_lowercase()
                .contains(&needle)
            {
                return Ok(index);
            }
        }
        bail!("no MIDI port contains '{requested}'");
    }
    Ok(0)
}

fn decode_message(message: &[u8], kick: u8, hihat: u8) -> Option<PedalEvent> {
    if message.len() < 3 {
        return None;
    }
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
    fn decodes_note_on_off_and_zero_velocity() {
        assert_eq!(
            decode_message(&[0x90, 36, 100], 36, 44).unwrap().pedal,
            "kick"
        );
        assert!(decode_message(&[0x90, 36, 100], 36, 44).unwrap().pressed);
        assert!(!decode_message(&[0x90, 36, 0], 36, 44).unwrap().pressed);
        assert_eq!(
            decode_message(&[0x80, 44, 0], 36, 44).unwrap().pedal,
            "hihat"
        );
        assert!(decode_message(&[0x90, 40, 100], 36, 44).is_none());
    }
}
