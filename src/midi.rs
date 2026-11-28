use std::{collections::HashMap, path::Path, sync::mpsc, time::Instant};

use midir::{Ignore, MidiInput, MidiInputConnection};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    #[default]
    Automatic,
    Disabled,
    Port(Port),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Port {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message {
    On { channel: u8, key: u8, velocity: u8 },
    Off { channel: u8, key: u8 },
    Sustain { channel: u8, down: bool },
    Clear { channel: u8 },
}

impl Message {
    fn parse(data: &[u8]) -> Option<Self> {
        let &[status, a, b, ..] = data else {
            return None;
        };
        if a > 127 || b > 127 {
            return None;
        }
        let channel = status & 15;
        match (status & 0xf0, a, b) {
            (0x80, key, _) | (0x90, key, 0) => Some(Self::Off { channel, key }),
            (0x90, key, velocity) => Some(Self::On {
                channel,
                key,
                velocity,
            }),
            (0xb0, 64, value) => Some(Self::Sustain {
                channel,
                down: value >= 64,
            }),
            (0xb0, 121, _) => Some(Self::Sustain {
                channel,
                down: false,
            }),
            (0xb0, 120 | 123, _) => Some(Self::Clear { channel }),
            _ => None,
        }
    }
}

struct Connection {
    port: Port,
    _connection: MidiInputConnection<()>,
    events: mpsc::Receiver<(Instant, Message)>,
}

#[derive(Default)]
pub struct Midi {
    monitor: Option<MidiInput>,
    active: Option<Connection>,
    pub ports: Vec<Port>,
    pub status: String,
}

impl Midi {
    pub fn connected(&self) -> bool {
        self.active.is_some()
    }

    pub fn refresh(&mut self, preference: &Choice) -> bool {
        if self.monitor.is_none() {
            // Avoid repeatedly logging ALSA errors on machines without a sequencer.
            if Path::new("/dev/snd/seq").exists() {
                self.monitor = MidiInput::new("MidiLearn discovery").ok();
            }
        }
        let Some(monitor) = &self.monitor else {
            self.status = if *preference == Choice::Disabled {
                "MIDI input is off"
            } else {
                "ALSA MIDI is unavailable"
            }
            .into();
            self.ports.clear();
            return self.active.take().is_some();
        };

        let listed: Vec<_> = monitor
            .ports()
            .into_iter()
            .filter_map(|raw| {
                let id = raw.id();
                let fullname = monitor.port_name(&raw).ok()?;
                // ALSA client numbers change after unplugging; retain the underlying name as well.
                let name = fullname
                    .strip_suffix(&format!(" {id}"))
                    .unwrap_or(&fullname)
                    .to_owned();
                (!name.starts_with("MidiLearn ")).then_some((Port { id, name }, raw))
            })
            .collect();
        self.ports = listed.iter().map(|(port, _)| port.clone()).collect();
        let visible = |port: &Port| listed.iter().find(|(p, _)| p == port);
        let chosen = match preference {
            Choice::Disabled => None,
            Choice::Automatic => self
                .active
                .as_ref()
                .and_then(|active| visible(&active.port))
                .or_else(|| {
                    listed
                        .iter()
                        .find(|(port, _)| !port.name.starts_with("Midi Through:"))
                }),
            Choice::Port(port) => visible(port).or_else(|| {
                let mut matches = listed.iter().filter(|(p, _)| p.name == port.name);
                let candidate = matches.next();
                if matches.next().is_none() {
                    candidate
                } else {
                    None
                }
            }),
        };

        if let Some((port, raw)) = chosen {
            if self
                .active
                .as_ref()
                .is_some_and(|active| active.port == *port)
            {
                return false;
            }
            self.active = None;
            let (send, events) = mpsc::channel();
            self.active = MidiInput::new("MidiLearn input")
                .ok()
                .and_then(|mut input| {
                    input.ignore(Ignore::All);
                    let connection = input
                        .connect(
                            raw,
                            "Keyboard input",
                            move |_, data, _| {
                                if let Some(event) = Message::parse(data) {
                                    let _ = send.send((Instant::now(), event));
                                }
                            },
                            (),
                        )
                        .ok()?;
                    Some(Connection {
                        port: port.clone(),
                        _connection: connection,
                        events,
                    })
                });
            self.status = if self.connected() {
                format!("Connected: {}", port.name)
            } else {
                format!("Could not connect to {}", port.name)
            };
            true
        } else {
            self.status = match preference {
                Choice::Disabled => "MIDI input is off".into(),
                Choice::Automatic => "No MIDI keyboard found".into(),
                Choice::Port(port) => format!("Waiting for {}", port.name),
            };
            self.active.take().is_some()
        }
    }

    pub fn active_port(&self) -> Option<&Port> {
        self.active.as_ref().map(|active| &active.port)
    }

    pub fn drain(&self) -> Vec<(Instant, Message)> {
        self.active
            .as_ref()
            .map(|active| active.events.try_iter().take(256).collect())
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    Midi(u8, u8),
    Computer(char),
    Pointer,
    Preview,
}

pub struct Keys {
    sources: HashMap<Source, u8>,
    counts: [usize; 128],
    pedals: [bool; 16],
}

impl Default for Keys {
    fn default() -> Self {
        Self {
            sources: HashMap::new(),
            counts: [0; 128],
            pedals: [false; 16],
        }
    }
}

impl Keys {
    pub fn held(&self, key: u8) -> bool {
        self.counts[usize::from(key)] != 0
    }
    pub fn pedal(&self) -> bool {
        self.pedals.contains(&true)
    }

    pub fn set_pedal(&mut self, channel: u8, down: bool) -> Option<bool> {
        let before = self.pedal();
        self.pedals[usize::from(channel)] = down;
        let after = self.pedal();
        (before != after).then_some(after)
    }

    // One sounding note until all sources for the pitch release it.
    pub fn press(&mut self, source: Source, key: u8) -> bool {
        use std::collections::hash_map::Entry;
        let Entry::Vacant(slot) = self.sources.entry(source) else {
            return false;
        };
        slot.insert(key);
        let count = &mut self.counts[usize::from(key)];
        *count += 1;
        *count == 1
    }

    pub fn release(&mut self, source: Source) -> Option<u8> {
        let key = self.sources.remove(&source)?;
        let count = &mut self.counts[usize::from(key)];
        *count -= 1;
        (*count == 0).then_some(key)
    }

    pub fn release_where(&mut self, matches: impl Fn(Source) -> bool) -> Vec<u8> {
        let sources: Vec<_> = self
            .sources
            .keys()
            .copied()
            .filter(|&source| matches(source))
            .collect();
        sources
            .into_iter()
            .filter_map(|source| self.release(source))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_channels_velocity_zero_and_sustain() {
        assert_eq!(
            Message::parse(&[0x92, 60, 0]),
            Some(Message::Off {
                channel: 2,
                key: 60
            })
        );
        assert_eq!(
            Message::parse(&[0x99, 48, 75]),
            Some(Message::On {
                channel: 9,
                key: 48,
                velocity: 75
            })
        );
        assert_eq!(
            Message::parse(&[0xb3, 64, 127]),
            Some(Message::Sustain {
                channel: 3,
                down: true
            })
        );
        assert_eq!(
            Message::parse(&[0xb3, 123, 0]),
            Some(Message::Clear { channel: 3 })
        );
        assert_eq!(Message::parse(&[0xf8]), None);
        assert_eq!(Message::parse(&[0x90, 200, 75]), None);
    }

    #[test]
    fn overlapping_sources_do_not_leave_stuck_notes() {
        let mut keys = Keys::default();
        assert!(keys.press(Source::Computer('q'), 60));
        assert!(!keys.press(Source::Computer('q'), 60));
        assert!(!keys.press(Source::Midi(0, 60), 60));
        assert_eq!(keys.release(Source::Computer('q')), None);
        assert!(keys.held(60));
        assert_eq!(
            keys.release_where(|source| matches!(source, Source::Midi(..))),
            vec![60]
        );
        assert!(!keys.held(60));
    }
}
