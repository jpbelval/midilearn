//! Original studies built from standard piano technique: see docs/curriculum.md.
use std::{collections::BTreeMap, ops::Range};

use crate::music::{BAR, Event, Hand, Hands, Pitch};

pub const LESSONS_PER_WEEK: usize = 6;
pub const LESSON_COUNT: usize = UNITS.len() * LESSONS_PER_WEEK;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Beginner,
    Intermediate,
    Expert,
}

impl Stage {
    pub const ALL: [Self; 3] = [Self::Beginner, Self::Intermediate, Self::Expert];

    pub fn name(self) -> &'static str {
        match self {
            Self::Beginner => "Beginner",
            Self::Intermediate => "Intermediate",
            Self::Expert => "Expert",
        }
    }

    pub fn weeks(self) -> Range<usize> {
        match self {
            Self::Beginner => 0..8,
            Self::Intermediate => 8..17,
            Self::Expert => 17..UNITS.len(),
        }
    }

    pub fn for_week(week: usize) -> Self {
        Self::ALL
            .into_iter()
            .find(|stage| stage.weeks().contains(&week))
            .expect("valid week")
    }

    pub fn timed(self) -> bool {
        self != Self::Beginner
    }

    pub fn summary(self) -> &'static str {
        match self {
            Self::Beginner => "Find your way around the keys and play at your own pace.",
            Self::Intermediate => "Follow the beat through scales, chords, and changing rhythms.",
            Self::Expert => "Put speed, voicing, and two-hand independence together.",
        }
    }
}

#[derive(Clone, Copy)]
struct Key {
    name: &'static str,
    midi: i16,
    staff: i16,
    scale: [i16; 7],
}

impl Key {
    fn degree(self, degree: i8, hand: Hand) -> Pitch {
        let degree = i16::from(degree) - if hand == Hand::Left { 7 } else { 0 };
        Pitch::spelled(
            self.staff + degree,
            self.midi + degree.div_euclid(7) * 12 + self.scale[degree.rem_euclid(7) as usize],
        )
    }
}

const MAJOR: [i16; 7] = [0, 2, 4, 5, 7, 9, 11];
const MINOR: [i16; 7] = [0, 2, 3, 5, 7, 8, 10];
const C: Key = Key {
    name: "C major",
    midi: 60,
    staff: 28,
    scale: MAJOR,
};
const D: Key = Key {
    name: "D major",
    midi: 62,
    staff: 29,
    scale: MAJOR,
};
const EB: Key = Key {
    name: "E♭ major",
    midi: 63,
    staff: 30,
    scale: MAJOR,
};
const F: Key = Key {
    name: "F major",
    midi: 65,
    staff: 31,
    scale: MAJOR,
};
const G: Key = Key {
    name: "G major",
    midi: 67,
    staff: 32,
    scale: MAJOR,
};
const BB: Key = Key {
    name: "B♭ major",
    midi: 58,
    staff: 27,
    scale: MAJOR,
};
const AM: Key = Key {
    name: "A minor",
    midi: 69,
    staff: 33,
    scale: MINOR,
};
const AH: Key = Key {
    name: "A harmonic minor",
    scale: [0, 2, 3, 5, 7, 8, 11],
    ..AM
};
const CM: Key = Key {
    name: "C minor",
    scale: MINOR,
    ..C
};

#[derive(Clone, Copy)]
enum Drill {
    First,
    Five,
    Shift,
    Landmarks,
    BrokenTriads,
    Echo,
    Minor,
    Octave,
    Pulse,
    Eighths,
    Scale,
    Inversions,
    Alberti,
    Contrary,
    LeadingTone,
    Offbeats,
    Cadence,
    Sixteenths,
    Bursts,
    Arpeggio,
    Chromatic,
    DoubleNotes,
    Leaps,
    Voicing,
    Independence,
    Etude,
}

pub struct Unit {
    pub title: &'static str,
    pub tip: &'static str,
    key: Key,
    drill: Drill,
    bpm: u16,
    titles: [&'static str; LESSONS_PER_WEEK],
}

impl Unit {
    pub fn key(&self) -> &'static str {
        self.key.name
    }
}

const fn unit(
    title: &'static str,
    key: Key,
    drill: Drill,
    bpm: u16,
    tip: &'static str,
    titles: [&'static str; LESSONS_PER_WEEK],
) -> Unit {
    Unit {
        title,
        key,
        drill,
        bpm,
        tip,
        titles,
    }
}

pub const UNITS: [Unit; 26] = [
    unit(
        "First steps",
        C,
        Drill::First,
        0,
        "Find C just left of a pair of black keys. Start with your right thumb or left little finger on C.",
        [
            "First notes",
            "Find the lower C",
            "Back down to C",
            "Three-note echo",
            "Trade hands",
            "An octave apart",
        ],
    ),
    unit(
        "The five-finger walk",
        C,
        Drill::Five,
        0,
        "Keep one finger over each of C, D, E, F, and G. Let your wrist stay loose as you walk up and back.",
        [
            "Walk up and back",
            "Five left-hand fingers",
            "Turn at the top",
            "A skip and a step",
            "Parallel walk",
            "Open fifths",
        ],
    ),
    unit(
        "A new starting key",
        G,
        Drill::Shift,
        0,
        "Move your five-finger shape to G without stretching. Listen for the same pattern at a different pitch.",
        [
            "Find G",
            "A new left-hand home",
            "Five-finger skips in G",
            "Back to G",
            "Shared landmarks",
            "The G duet",
        ],
    ),
    unit(
        "Reading landmarks",
        F,
        Drill::Landmarks,
        0,
        "Try Sheet mode. Treble clef marks G and bass clef marks F. The flat sign lowers B by one key.",
        [
            "Treble landmarks",
            "Bass landmarks",
            "B-flat on the staff",
            "Read by intervals",
            "Spot the matching shapes",
            "Grand-staff reading",
        ],
    ),
    unit(
        "Chords in pieces",
        C,
        Drill::BrokenTriads,
        0,
        "A triad stacks scale degrees 1, 3, and 5. Play its notes one at a time, then together as one sound.",
        [
            "Break a triad",
            "Low triads",
            "Three notes together",
            "Left-hand chord shapes",
            "Bass and melody",
            "The chord answer",
        ],
    ),
    unit(
        "Question and answer",
        D,
        Drill::Echo,
        0,
        "Leave a clear breath between phrases. Shift your hand as a group when the melody moves away from D.",
        [
            "A short question",
            "An answering phrase",
            "Change the ending",
            "A phrase in the bass",
            "Hand-to-hand echo",
            "Call-and-response duet",
        ],
    ),
    unit(
        "Minor colors",
        AM,
        Drill::Minor,
        0,
        "Compare the sound of A–C–E with the major triad you learned earlier. The smaller third gives it a minor sound.",
        [
            "Meet A minor",
            "A minor in the bass",
            "A minor melody",
            "Minor chord shapes",
            "A pedal note",
            "The minor duet",
        ],
    ),
    unit(
        "Your first full scale",
        C,
        Drill::Octave,
        0,
        "For C major going up, try right-hand fingers 1–2–3–1–2–3–4–5 and left-hand 5–4–3–2–1–3–2–1.",
        [
            "C major up",
            "Left-hand crossover",
            "C major down",
            "Left hand back down",
            "Scales side by side",
            "The scale-and-bass study",
        ],
    ),
    unit(
        "Meet the beat",
        C,
        Drill::Pulse,
        68,
        "Count four steady beats per bar and listen to the whole count-in. A half note lasts two beats.",
        [
            "Steady quarter notes",
            "Bass on the beat",
            "Quarter rests",
            "Long and short sounds",
            "Move on the count",
            "Melody over half notes",
        ],
    ),
    unit(
        "Eighth-note pairs",
        G,
        Drill::Eighths,
        72,
        "Say ‘one and two and’ so each pair of eighth notes divides the beat evenly.",
        [
            "Even pairs",
            "Subdivision in the bass",
            "Mix quarters and eighths",
            "Eighth-note turnarounds",
            "Two over one",
            "Split the beat",
        ],
    ),
    unit(
        "Scales under the hand",
        D,
        Drill::Scale,
        76,
        "D major includes F♯ and C♯. Prepare the thumb crossing early rather than twisting your wrist.",
        [
            "D major in time",
            "Left-hand D major",
            "Changing scale direction",
            "Even left-hand eighths",
            "Parallel D major",
            "Scale over a drone",
        ],
    ),
    unit(
        "Triads and inversions",
        F,
        Drill::Inversions,
        72,
        "To invert a triad, move its lowest note up an octave. The chord has the same note names in a new order.",
        [
            "Root and first inversion",
            "Bass inversions",
            "Second inversion",
            "Close-position changes",
            "Triads above bass notes",
            "Inversion exchange",
        ],
    ),
    unit(
        "Broken chord patterns",
        C,
        Drill::Alberti,
        76,
        "The Alberti pattern alternates low–high–middle–high. Keep the hand relaxed and the notes even.",
        [
            "Low, high, middle, high",
            "An Alberti bass",
            "Broken-chord turn",
            "Move the bass pattern",
            "Melody over Alberti",
            "The accompaniment study",
        ],
    ),
    unit(
        "Contrary motion",
        C,
        Drill::Contrary,
        78,
        "In contrary motion one hand goes up while the other goes down. Practice each direction on its own first.",
        [
            "Right hand away",
            "Left hand away",
            "Right hand home",
            "Left hand home",
            "Hands move apart",
            "Contrary motion in eighths",
        ],
    ),
    unit(
        "Harmonic minor",
        AH,
        Drill::LeadingTone,
        78,
        "Raising the seventh to G♯ makes it lean toward A. Listen to the wider step from F to G♯.",
        [
            "Meet the leading tone",
            "The minor bass scale",
            "Minor-scale turnaround",
            "Resolve to A",
            "Minor scale and bass",
            "A harmonic-minor study",
        ],
    ),
    unit(
        "Off the beat",
        BB,
        Drill::Offbeats,
        76,
        "Tap the quarter-note pulse with your foot. Begin the melody on the ‘and’ without speeding up.",
        [
            "Enter on the ‘and’",
            "Bass offbeats",
            "Syncopated holds",
            "An eighth-rest pickup",
            "Bass on, melody off",
            "Trade the offbeat",
        ],
    ),
    unit(
        "Cadence workshop",
        G,
        Drill::Cadence,
        80,
        "Hear how the dominant seventh (D–F♯–A–C) pulls toward G major. Move each voice the shortest way you can.",
        [
            "I, IV, V7, I",
            "Follow the chord roots",
            "A closer voicing",
            "Inverted cadences",
            "Bass and cadences",
            "A cadence in motion",
        ],
    ),
    unit(
        "Sixteenth-note control",
        C,
        Drill::Sixteenths,
        88,
        "Count ‘one e and a’ for four equal notes per beat. Keep the motion small as your fingers alternate.",
        [
            "Four in a beat",
            "Left-hand groups of four",
            "Quick groups with rests",
            "Relax between bursts",
            "Fast notes over slow",
            "Hand-to-hand sixteenths",
        ],
    ),
    unit(
        "Scale bursts",
        EB,
        Drill::Bursts,
        88,
        "E♭ major uses three flats. Aim for the same sound before and after each finger crossing.",
        [
            "E-flat scale bursts",
            "Bass scale bursts",
            "Extend the run",
            "Burst and settle",
            "Scale and counterline",
            "Alternating scale bursts",
        ],
    ),
    unit(
        "Arpeggios across the keys",
        AM,
        Drill::Arpeggio,
        88,
        "Travel with the forearm instead of holding a wide stretch. Prepare the next landing before you move.",
        [
            "An octave of A minor",
            "Bass arpeggio landings",
            "Reach the upper third",
            "Arpeggio turnaround",
            "Parallel arpeggios",
            "Interlocking arpeggios",
        ],
    ),
    unit(
        "Chromatic control",
        C,
        Drill::Chromatic,
        92,
        "A chromatic scale moves one semitone at a time. A natural sign cancels a sharp written earlier in the bar.",
        [
            "The chromatic climb",
            "Left-hand semitones",
            "Ascending and descending",
            "Natural-sign practice",
            "Same steps, two octaves",
            "Chromatic call and response",
        ],
    ),
    unit(
        "Thirds and sixths",
        D,
        Drill::DoubleNotes,
        92,
        "Hear each pair as one attack. Move between shapes without squeezing your fingers to connect every note.",
        [
            "Diatonic thirds",
            "Thirds in the bass",
            "Alternating sixths",
            "Left-hand sixths",
            "Double notes over a bass",
            "Hand-to-hand double notes",
        ],
    ),
    unit(
        "Bass leaps",
        F,
        Drill::Leaps,
        94,
        "Look at the landing key before each jump. Release the old shape before moving the hand.",
        [
            "Octave landings",
            "Bass note and chord",
            "Moving the landing",
            "Wide bass changes",
            "Keep the tune steady",
            "Bass leaps and offbeats",
        ],
    ),
    unit(
        "Voice the chord",
        BB,
        Drill::Voicing,
        90,
        "Try to bring out the top note without striking the whole chord harder. The app checks onsets; use your ear for balance.",
        [
            "The highest voice",
            "Bass chord balance",
            "Connect the top line",
            "Lower inversions",
            "Split voicings",
            "Voiced cadences",
        ],
    ),
    unit(
        "Independent hands",
        EB,
        Drill::Independence,
        96,
        "Count aloud while one hand holds and the other moves. Hear both rhythms before combining them.",
        [
            "An independent melody",
            "A syncopated bass",
            "Rhythmic switches",
            "Steady bass against rests",
            "Offbeats against eighths",
            "Switch the active hand",
        ],
    ),
    unit(
        "The final study",
        CM,
        Drill::Etude,
        100,
        "Rehearse each phrase alone before playing it in context. Keep the pulse steady through the changes in texture.",
        [
            "The running phrase",
            "The bass phrase",
            "The chordal phrase",
            "Bass transitions",
            "Put the phrases together",
            "C minor finale",
        ],
    ),
];

#[derive(Clone, Copy)]
pub struct LessonInfo {
    pub index: usize,
    pub week: usize,
    pub slot: usize,
    pub stage: Stage,
    pub title: &'static str,
    pub hands: Hands,
    pub bpm: u16,
}

impl LessonInfo {
    pub fn get(index: usize) -> Self {
        let week = index / LESSONS_PER_WEEK;
        let slot = index % LESSONS_PER_WEEK;
        let unit = &UNITS[week];
        Self {
            index,
            week,
            slot,
            stage: Stage::for_week(week),
            title: unit.titles[slot],
            hands: [
                Hands::Right,
                Hands::Left,
                Hands::Right,
                Hands::Left,
                Hands::Both,
                Hands::Both,
            ][slot],
            bpm: unit.bpm,
        }
    }
}

#[derive(Debug)]
pub struct Step {
    pub tick: u16,
    pub pitches: Vec<Pitch>,
}

pub struct Lesson {
    pub info: LessonInfo,
    pub events: Vec<Event>,
    pub steps: Vec<Step>,
    pub bars: u16,
}

impl Lesson {
    pub fn new(index: usize) -> Self {
        let info = LessonInfo::get(index);
        let unit = &UNITS[info.week];
        let bars = match info.stage {
            Stage::Beginner if info.week < 2 => 2,
            Stage::Beginner => 4,
            Stage::Intermediate => {
                if info.slot == 5 {
                    8
                } else {
                    4
                }
            }
            Stage::Expert => {
                if info.slot == 5 {
                    12
                } else {
                    8
                }
            }
        };
        let mut events = Vec::new();
        for bar in 0..bars {
            for &hand in info.hands.parts() {
                let mut line = Bar::new(unit.key, hand, bar * BAR, &mut events);
                compose(&mut line, unit.drill, info, bar as usize);
                line.close();
            }
        }
        let mut onsets = BTreeMap::<u16, Vec<Pitch>>::new();
        for event in events.iter().filter(|e| !e.pitches.is_empty()) {
            let chord = onsets.entry(event.tick).or_default();
            for pitch in &event.pitches {
                if !chord.iter().any(|p| p.midi == pitch.midi) {
                    chord.push(*pitch);
                }
            }
        }
        let steps = onsets
            .into_iter()
            .map(|(tick, mut pitches)| {
                pitches.sort_by_key(|p| p.midi);
                Step { tick, pitches }
            })
            .collect();
        Self {
            info,
            events,
            steps,
            bars,
        }
    }
}

struct Bar<'a> {
    key: Key,
    hand: Hand,
    tick: u16,
    offset: u16,
    events: &'a mut Vec<Event>,
}

impl<'a> Bar<'a> {
    fn new(key: Key, hand: Hand, offset: u16, events: &'a mut Vec<Event>) -> Self {
        Self {
            key,
            hand,
            tick: 0,
            offset,
            events,
        }
    }

    fn emit(&mut self, length: u16, pitches: Vec<Pitch>) {
        assert!(self.tick + length <= BAR && matches!(length, 1 | 2 | 4 | 8 | 16));
        self.events.push(Event {
            tick: self.offset + self.tick,
            hand: self.hand,
            length,
            pitches,
        });
        self.tick += length;
    }

    fn chord(&mut self, length: u16, degrees: &[i8]) {
        self.emit(
            length,
            degrees
                .iter()
                .map(|&d| self.key.degree(d, self.hand))
                .collect(),
        );
    }

    fn note(&mut self, length: u16, degree: i8) {
        self.chord(length, &[degree]);
    }
    fn rest(&mut self, length: u16) {
        self.chord(length, &[]);
    }
    fn run(&mut self, length: u16, degrees: &[i8]) {
        for &degree in degrees {
            self.note(length, degree);
        }
    }

    fn close(&mut self) {
        while self.tick < BAR {
            // Split rests on the next beat or half-bar boundary when appropriate.
            let length = [16, 8, 4, 2, 1]
                .into_iter()
                .find(|&n| self.tick.is_multiple_of(n))
                .unwrap();
            self.rest(length);
        }
    }
}

fn compose(p: &mut Bar<'_>, drill: Drill, info: LessonInfo, bar: usize) {
    let both = info.hands == Hands::Both;
    let left = p.hand == Hand::Left;
    let varied = matches!(info.slot, 2 | 3 | 5);
    let alt = !bar.is_multiple_of(2);
    let phrase = bar % 4;
    let root = [0, 3, 4, 0][phrase];

    match drill {
        Drill::First => {
            let up = if alt { [2, 1, 0, 0] } else { [0, 1, 2, 1] };
            let down = if alt { [1, 2, 1, 0] } else { [2, 1, 0, 1] };
            if both && !varied && left != alt {
                p.rest(16);
            } else {
                p.run(4, if varied { &down } else { &up });
            }
        }
        Drill::Five => {
            let degrees = match (varied, alt) {
                (false, false) => [0, 1, 2, 3],
                (false, true) => [4, 3, 2, 0],
                (true, false) => [2, 3, 4, 2],
                (true, true) => [3, 1, 2, 0],
            };
            if both && varied && left {
                p.chord(8, &[0, 4]);
                p.note(8, if alt { 0 } else { 3 });
            } else {
                p.run(4, &degrees);
            }
        }
        Drill::Shift => {
            if both && left {
                p.run(
                    8,
                    if varied {
                        &[0, 4]
                    } else if alt {
                        &[4, 0]
                    } else {
                        &[0, 2]
                    },
                );
            } else {
                let shapes = [[0, 2, 4, 2], [1, 3, 1, 0], [2, 1, 3, 4], [4, 2, 1, 0]];
                p.run(4, &shapes[(phrase + usize::from(varied)) % 4]);
            }
        }
        Drill::Landmarks => {
            let shapes = [[0, 2, 4, 3], [1, 3, 2, 0], [3, 1, 0, 2], [4, 2, 3, 0]];
            if both && varied && left {
                p.chord(8, &[0, 2]);
                p.note(8, if alt { 0 } else { 3 });
            } else {
                p.run(4, &shapes[(phrase + usize::from(varied) * 2) % 4]);
            }
        }
        Drill::BrokenTriads => {
            let r = if root > 3 { -3 } else { root };
            if both && left {
                p.note(8, r);
                p.note(8, r + 4);
            } else if varied {
                p.chord(8, &[r, r + 2, r + 4]);
                p.run(4, &[r + 2, r]);
            } else {
                p.run(4, &[r, r + 2, r + 4, r + 2]);
            }
        }
        Drill::Echo => {
            let answers = [[0, 1, 2], [4, 3, 2], [2, 3, 4], [2, 1, 0]];
            if both && !varied && (left != alt) {
                p.rest(16);
            } else if both && varied && left {
                p.note(8, if alt { 4 } else { 0 });
            } else {
                p.run(4, &answers[(phrase + usize::from(varied)) % 4]);
                if varied && alt {
                    p.note(4, 0);
                }
            }
        }
        Drill::Minor => {
            if both && left {
                p.note(16, if varied && alt { -3 } else { 0 });
            } else if varied {
                p.chord(8, if alt { &[0, 2, 4] } else { &[-3, -1, 1] });
                p.run(4, &[1, 0]);
            } else {
                p.run(4, if alt { &[4, 2, 1, 0] } else { &[0, 2, 4, 5] });
            }
        }
        Drill::Octave => {
            if both && left && varied {
                p.note(16, [0, -3, -3, 0][phrase]);
            } else {
                let shapes = [[0, 1, 2, 3], [4, 5, 6, 7], [7, 6, 5, 4], [3, 2, 1, 0]];
                p.run(4, &shapes[(phrase + usize::from(varied) * 2) % 4]);
            }
        }
        Drill::Pulse => {
            if both && left {
                p.run(8, &[root.min(3), if alt { 0 } else { 4 }]);
            } else if varied {
                p.note(4, 2);
                p.rest(4);
                p.note(8, if alt { 0 } else { 3 });
            } else {
                p.run(4, if alt { &[3, 2, 1, 0] } else { &[0, 1, 0, 2] });
            }
        }
        Drill::Eighths => {
            if both && left {
                p.run(4, &[0, if alt { 4 } else { 2 }, 4, 0]);
            } else if varied {
                p.run(2, &[0, 1]);
                p.note(4, 2);
                p.run(2, &[3, 4]);
                p.note(4, if alt { 0 } else { 2 });
            } else {
                p.run(
                    2,
                    if alt {
                        &[4, 3, 2, 1, 2, 1, 1, 0]
                    } else {
                        &[0, 1, 2, 3, 4, 3, 2, 1]
                    },
                );
            }
        }
        Drill::Scale => {
            if both && varied && left {
                p.note(16, if alt { -3 } else { 0 });
            } else if varied {
                p.run(
                    2,
                    if alt {
                        &[7, 6, 5, 4, 3, 2, 1, 0]
                    } else {
                        &[0, 2, 1, 3, 2, 4, 3, 4]
                    },
                );
            } else {
                p.run(
                    2,
                    if alt {
                        &[7, 6, 5, 4, 3, 2, 1, 0]
                    } else {
                        &[0, 1, 2, 3, 4, 5, 6, 7]
                    },
                );
            }
        }
        Drill::Inversions => {
            let r = [0, 0, 3, 0][phrase];
            if both && left {
                p.run(8, &[r, if varied { r - 3 } else { r }]);
            } else {
                let first = if varied {
                    [r - 3, r, r + 2]
                } else {
                    [r, r + 2, r + 4]
                };
                p.chord(8, &first);
                p.chord(8, &[r + 2, r + 4, r + 7]);
            }
        }
        Drill::Alberti => {
            let r = [0, -4, -3, 0][phrase];
            if both && !left {
                p.run(4, if varied { &[4, 3, 2, 0] } else { &[2, 3, 4, 2] });
            } else {
                let m = r + 2;
                let h = r + 4;
                let notes = if varied {
                    [r, m, h, m, r, h, m, h]
                } else {
                    [r, h, m, h, r, h, m, h]
                };
                p.run(2, &notes);
            }
        }
        Drill::Contrary => {
            let (up, home) = if left {
                ([0, -1, -2, -3, -4], [-4, -3, -2, -1, 0])
            } else {
                ([0, 1, 2, 3, 4], [4, 3, 2, 1, 0])
            };
            if varied {
                p.run(2, if alt { &home } else { &up });
                p.rest(2);
                p.note(4, if alt { 0 } else { up[4] });
            } else {
                p.run(4, if alt { &home[1..] } else { &up[..4] });
            }
        }
        Drill::LeadingTone => {
            if both && left {
                p.run(8, &[0, if alt { -3 } else { 0 }]);
            } else if varied {
                p.run(
                    2,
                    if alt {
                        &[7, 6, 7, 5, 4, 3, 1, 0]
                    } else {
                        &[4, 5, 6, 7, 6, 5, 6, 7]
                    },
                );
            } else {
                p.run(
                    2,
                    if alt {
                        &[7, 6, 5, 4, 3, 2, 1, 0]
                    } else {
                        &[0, 1, 2, 3, 4, 5, 6, 7]
                    },
                );
            }
        }
        Drill::Offbeats => {
            if both && (left != (varied && alt)) {
                p.run(4, if left { &[0, -3, 0, -3] } else { &[0, 2, 0, 2] });
            } else {
                p.rest(2);
                p.note(4, if alt { 2 } else { 0 });
                if varied {
                    p.note(4, 4);
                    p.rest(2);
                    p.note(4, 0);
                } else {
                    p.note(2, 1);
                    p.rest(2);
                    p.note(4, 2);
                    p.note(2, 0);
                }
            }
        }
        Drill::Cadence => {
            let chords: [&[i8]; 4] = if varied {
                [&[0, 2, 4], &[0, 3, 5], &[-1, 1, 3, 4], &[0, 2, 4]]
            } else {
                [&[0, 2, 4], &[-4, -2, 0], &[-3, -1, 1, 3], &[0, 2, 4]]
            };
            if both && left {
                let bass = [0, 3, -3, 0][phrase];
                p.run(8, &[bass - 7, bass - 3]);
            } else if !both && left && !varied {
                p.run(8, &[[0, 3, -3, 0][phrase] - 7, [0, 3, -3, 0][phrase]]);
            } else {
                p.chord(8, chords[phrase]);
                p.chord(8, chords[phrase]);
            }
        }
        Drill::Sixteenths => {
            if both && (left && !varied || (left != alt && varied)) {
                p.run(8, &[0, 4]);
            } else {
                let d = [0, 1, 2, 1][phrase];
                let run = if alt {
                    [d + 2, d + 1, d, d + 1]
                } else {
                    [d, d + 1, d + 2, d + 1]
                };
                p.run(1, &run);
                if varied {
                    p.rest(4);
                } else {
                    p.run(1, &run);
                }
                p.run(1, &run);
                p.note(4, if alt { 0 } else { d });
            }
        }
        Drill::Bursts => {
            if both && (left && !varied || (left != alt && varied)) {
                p.run(4, &[0, 2, 1, 0]);
            } else if varied {
                let mut scale = if alt {
                    [7, 6, 5, 4, 3, 2, 1, 0]
                } else {
                    [0, 1, 2, 3, 4, 5, 6, 7]
                };
                if both && left {
                    scale.iter_mut().for_each(|d| *d -= 7);
                }
                p.run(1, &scale);
                p.note(8, scale[7]);
            } else {
                p.run(1, &[0, 1, 2, 3]);
                p.note(4, 4);
                p.run(1, &[7, 6, 5, 4]);
                p.note(4, 3);
            }
        }
        Drill::Arpeggio => {
            let values: [i8; 8] = match (varied, alt) {
                (false, false) => [0, 2, 4, 7, 4, 2, 0, 2],
                (false, true) => [7, 4, 2, 0, 2, 4, 2, 0],
                (true, false) => [0, 2, 4, 7, 9, 7, 4, 2],
                (true, true) => [9, 7, 4, 2, 7, 4, 2, 0],
            };
            if both && varied {
                p.run(4, if left { &values[4..] } else { &values[..4] });
            } else {
                p.run(2, &values);
            }
        }
        Drill::Chromatic => {
            let pattern = if both && varied && left != alt {
                &[][..]
            } else if alt {
                &[7, 6, 5, 4, 3, 2, 1, 0]
            } else if varied {
                &[1, 0, 1, 2, 3, 2, 3, 4]
            } else {
                &[0, 1, 2, 3, 4, 5, 6, 7]
            };
            let base = p.key.degree(0, p.hand);
            let spelling = [0, 0, 1, 1, 2, 3, 3, 4];
            for &n in pattern {
                p.emit(
                    2,
                    vec![Pitch::spelled(
                        base.staff_step + spelling[n],
                        i16::from(base.midi) + n as i16,
                    )],
                );
            }
        }
        Drill::DoubleNotes => {
            if both && left && !varied {
                p.run(8, &[0, -3]);
            } else {
                let d = if alt { [3, 2, 1, 0] } else { [0, 1, 2, 3] };
                let gap = if varied { 5 } else { 2 };
                let shift = if both && left { -3 } else { 0 };
                for n in d {
                    p.chord(4, &[n + shift, n + shift + gap]);
                }
            }
        }
        Drill::Leaps => {
            let d = [0, -2, -3, 0][phrase];
            if both && !left {
                if varied {
                    p.rest(2);
                    p.run(2, &[0, 1, 2]);
                } else {
                    p.run(4, &[2, 4]);
                }
                p.run(4, &[3, 0]);
            } else {
                p.note(4, if left { d - 7 } else { d });
                if varied {
                    p.chord(4, &[d, d + 2, d + 4]);
                    p.note(4, d);
                    p.chord(4, &[d - 3, d, d + 2]);
                } else {
                    p.note(4, d + 5);
                    p.note(4, if left { d - 4 } else { d + 2 });
                    p.note(4, d + if both { 4 } else { 7 });
                }
            }
        }
        Drill::Voicing => {
            let chords = [[0, 2, 4], [0, 3, 5], [-1, 1, 3], [0, 2, 4]];
            let chord = chords[phrase];
            if both && left {
                p.chord(8, &[root - 7, root - 3]);
                p.note(8, root - 7);
            } else if varied {
                p.chord(4, &chord);
                p.note(4, chord[2] + 1);
                p.chord(8, &chord);
            } else {
                p.chord(8, &chord);
                p.chord(8, &[chord[0], chord[1], chord[2] + 1]);
            }
        }
        Drill::Independence => {
            if (both && left != (varied && alt)) || (!both && varied && alt) {
                p.rest(2);
                p.note(4, 0);
                p.note(2, -3);
                p.rest(2);
                p.note(4, 0);
            } else if varied {
                p.run(2, &[2, 3, 4]);
                p.rest(2);
                p.note(8, if alt { 0 } else { 4 });
            } else {
                p.note(8, 0);
                p.run(2, &[2, 3, 2, 0]);
            }
        }
        Drill::Etude => match (phrase, both && left, varied) {
            (0 | 1, false, _) => {
                p.run(
                    1,
                    if alt {
                        &[7, 6, 5, 4, 3, 2, 1, 0]
                    } else {
                        &[0, 1, 2, 3, 4, 5, 6, 7]
                    },
                );
                if varied {
                    p.rest(2);
                    p.run(2, &[4, 3, 2]);
                } else {
                    p.chord(8, &[0, 2, 4]);
                }
            }
            (0 | 1, true, _) => {
                p.note(4, -7);
                p.run(2, &[0, 2, 4, 2]);
                p.note(4, -3);
            }
            (2, true, _) => p.run(4, &[-3, 1, -3, 3]),
            (2, false, _) => {
                p.rest(2);
                p.chord(4, &[-1, 1, 3]);
                p.note(2, 4);
                p.chord(8, &[-1, 1, 3]);
            }
            (_, true, _) => {
                p.note(8, -7);
                p.chord(8, &[-3, 0]);
            }
            (_, false, true) => {
                p.run(2, &[4, 2, 1, 0]);
                p.chord(8, &[0, 2, 4]);
            }
            _ => {
                p.chord(4, &[0, 2, 4]);
                p.note(4, 2);
                p.note(8, 0);
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_study_is_distinct_and_has_complete_bars() {
        let mut scores = HashSet::new();
        for i in 0..LESSON_COUNT {
            let lesson = Lesson::new(i);
            assert!(!lesson.steps.is_empty());
            assert!(
                scores.insert(
                    lesson
                        .steps
                        .iter()
                        .map(|step| (
                            step.tick,
                            step.pitches.iter().map(|p| p.midi).collect::<Vec<_>>()
                        ))
                        .collect::<Vec<_>>()
                ),
                "duplicate study {i}"
            );
            assert_eq!(lesson.info.bpm > 0, lesson.info.stage.timed());
            for &hand in lesson.info.hands.parts() {
                let mut tick = 0;
                for e in lesson.events.iter().filter(|e| e.hand == hand) {
                    assert_eq!(e.tick, tick);
                    assert!(e.tick / BAR == (e.tick + e.length - 1) / BAR);
                    for p in &e.pitches {
                        assert!((21..=108).contains(&p.midi));
                        assert!((-2..=2).contains(&p.accidental));
                    }
                    tick += e.length;
                }
                assert_eq!(tick, lesson.bars * BAR);
            }
            for tick in 0..lesson.bars * BAR {
                let mut used = HashSet::new();
                for pitch in lesson
                    .events
                    .iter()
                    .filter(|e| e.tick <= tick && tick < e.tick + e.length)
                    .flat_map(|e| &e.pitches)
                {
                    assert!(
                        used.insert(pitch.midi),
                        "unison in study {i}, tick {tick}, pitch {}",
                        pitch.name()
                    );
                }
            }
        }
    }

    #[test]
    fn scale_degrees_are_spelled_for_the_key() {
        assert_eq!(F.degree(3, Hand::Right).name(), "B♭4");
        assert_eq!(D.degree(2, Hand::Left).name(), "F♯3");
        assert_eq!(AH.degree(6, Hand::Right).name(), "G♯5");
        assert_eq!(C.degree(-1, Hand::Right).name(), "B3");
    }
}
