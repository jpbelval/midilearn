use serde::{Deserialize, Serialize};

pub const BEAT: u16 = 4;
pub const BAR: u16 = 4 * BEAT;
const NATURAL: [i16; 7] = [0, 2, 4, 5, 7, 9, 11];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hand {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hands {
    Left,
    Right,
    Both,
}

impl Hands {
    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "Left hand",
            Self::Right => "Right hand",
            Self::Both => "Both hands",
        }
    }

    pub fn parts(self) -> &'static [Hand] {
        match self {
            Self::Left => &[Hand::Left],
            Self::Right => &[Hand::Right],
            Self::Both => &[Hand::Right, Hand::Left],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pitch {
    pub midi: u8,
    // Diatonic position: C0 = 0, E4 = 30. Separate from the sounding pitch.
    pub staff_step: i16,
    pub accidental: i8,
}

impl Pitch {
    // MIDI supplies no spelling; use sharps unless the score has a written pitch to reuse.
    pub fn from_midi(midi: u8) -> Self {
        let midi = i16::from(midi);
        let degree = NATURAL
            .iter()
            .rposition(|&natural| natural <= midi % 12)
            .unwrap() as i16;
        Self::spelled((midi / 12 - 1) * 7 + degree, midi)
    }

    pub fn spelled(staff_step: i16, midi: i16) -> Self {
        let natural =
            12 + 12 * staff_step.div_euclid(7) + NATURAL[staff_step.rem_euclid(7) as usize];
        debug_assert!((0..128).contains(&midi));
        Self {
            midi: midi as u8,
            staff_step,
            accidental: (midi - natural) as i8,
        }
    }

    pub fn name(self) -> String {
        let letter = b"CDEFGAB"[self.staff_step.rem_euclid(7) as usize] as char;
        let sign = match self.accidental {
            -2 => "𝄫",
            -1 => "♭",
            1 => "♯",
            2 => "𝄪",
            _ => "",
        };
        format!("{letter}{sign}{}", self.staff_step.div_euclid(7))
    }
}

pub fn midi_name(midi: u8) -> String {
    Pitch::from_midi(midi).name()
}

pub fn black_key(midi: u8) -> bool {
    matches!(midi % 12, 1 | 3 | 6 | 8 | 10)
}

#[derive(Clone, Debug)]
pub struct Event {
    pub tick: u16,
    pub length: u16,
    pub hand: Hand,
    // An empty group is a written rest. Groups with several pitches are chords.
    pub pitches: Vec<Pitch>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisplayMode {
    #[default]
    Falling,
    Sheet,
}

#[derive(Clone, Copy, Debug)]
pub struct Keyboard {
    pub low: u8,
    pub high: u8,
    pub lower_row: u8,
    pub upper_row: u8,
}

impl Keyboard {
    const LOWER: &'static str = "zsxdcvgbhnjm";
    const UPPER: &'static str = "q2w3er5t6y7ui9o0p";

    pub fn free(octave_shift: i8) -> Self {
        let low = (48 + i16::from(octave_shift) * 12) as u8;
        Self {
            low,
            high: low + 35,
            lower_row: low,
            upper_row: low + 12,
        }
    }

    pub fn practice(events: &[Event]) -> Self {
        let first_in = |hand| {
            events
                .iter()
                .filter(|e| e.hand == hand)
                .flat_map(|e| e.pitches.iter().map(|p| p.midi))
                .min()
        };
        // Start the rows on C, with separate octave choices for the two hands.
        let right = first_in(Hand::Right);
        let left = first_in(Hand::Left);
        let upper_row = right.unwrap_or_else(|| left.unwrap_or(48) + 12) / 12 * 12;
        let lower_row = left.map_or(upper_row - 12, |key| key / 12 * 12);
        let high = events
            .iter()
            .flat_map(|e| e.pitches.iter().map(|p| p.midi))
            .max()
            .unwrap_or(upper_row)
            .max(upper_row + 11);
        let low = lower_row.min(upper_row);
        Self {
            low,
            high: ((high / 12 + 1) * 12 - 1).min(127),
            lower_row,
            upper_row,
        }
    }

    pub fn note_for_char(self, key: char) -> Option<u8> {
        let key = key.to_ascii_lowercase();
        let pitch = Self::LOWER
            .find(key)
            .map(|i| self.lower_row + i as u8)
            .or_else(|| Self::UPPER.find(key).map(|i| self.upper_row + i as u8))?;
        (pitch >= self.low && pitch <= self.high).then_some(pitch)
    }

    pub fn char_for_note(self, pitch: u8) -> Option<char> {
        Self::LOWER
            .bytes()
            .chain(Self::UPPER.bytes())
            .find(|&key| self.note_for_char(key as char) == Some(pitch))
            .map(|key| (key as char).to_ascii_uppercase())
    }
}
