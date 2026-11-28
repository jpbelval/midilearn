//! Engraves the same score used for playback and grading, on one or two staves.
use std::{collections::BTreeMap, time::Instant};

use gtk::cairo::Context;
use ttf_parser::{Face, OutlineBuilder};

use crate::{
    curriculum::Lesson,
    draw::{self, Color},
    music::{BAR, BEAT, Event, Hand, Pitch},
    session::Session,
};

const PAPER: Color = (0.99, 0.984, 0.958);
const INK: Color = (0.12, 0.18, 0.17);
const LINE: Color = (0.47, 0.51, 0.47);
const GREEN: Color = (0.06, 0.43, 0.26);
const BLUE: Color = (0.15, 0.36, 0.67);
const WRONG: Color = (0.76, 0.15, 0.16);
const FONT: &[u8] = include_bytes!("../assets/Bravura.otf");

struct Staff {
    hand: Hand,
    base: i16,
    bottom: f64,
    gap: f64,
    feedback_bounds: (f64, f64),
}

impl Staff {
    fn top(&self) -> f64 {
        self.bottom - 4.0 * self.gap
    }
    fn y(&self, step: i16) -> f64 {
        self.bottom - f64::from(step - self.base) * self.gap / 2.0
    }
    fn tint(&self) -> Color {
        if self.hand == Hand::Left { BLUE } else { GREEN }
    }
}

struct Measures {
    first: u16,
    count: u16,
    left: f64,
    width: f64,
}

impl Measures {
    fn x(&self, tick: f64) -> f64 {
        let relative =
            (tick - f64::from(self.first * BAR)).clamp(0.0, f64::from(self.count * BAR) - 0.02);
        let bar = (relative / f64::from(BAR)).floor();
        self.left
            + bar * self.width
            + 25.0
            + relative % f64::from(BAR) / f64::from(BAR) * (self.width - 39.0)
    }
}

pub fn paint(cr: &Context, w: f64, h: f64, session: &Session, now: Instant) {
    draw::ink(cr, PAPER);
    let _ = cr.paint();
    let Ok(font) = Face::parse(FONT, 0) else {
        return;
    };
    let lesson = &session.lesson;
    let next = session.expected().map(|step| step.tick);
    let cursor = if session.timed() {
        session.position(now)
    } else {
        next.map_or(f64::from(lesson.bars * BAR), f64::from)
    };
    let bar = ((cursor.max(0.0) / f64::from(BAR)) as u16).min(lesson.bars - 1);
    let very_short = lesson
        .events
        .iter()
        .any(|e| e.length == 1 && !e.pitches.is_empty());
    let dense = lesson
        .events
        .iter()
        .any(|e| e.length <= 2 && !e.pitches.is_empty());
    let count = if w
        >= if very_short {
            1060.0
        } else if dense {
            735.0
        } else {
            580.0
        } {
        2
    } else {
        1
    };
    let first = bar.min(lesson.bars - count);
    let measures = Measures {
        first,
        count,
        left: 82.0,
        width: (w - 103.0) / f64::from(count),
    };

    let extents: Vec<_> = lesson
        .info
        .hands
        .parts()
        .iter()
        .map(|&hand| {
            let base = if hand == Hand::Right { 30 } else { 18 }; // E4 and G2
            let mut above = 7.0_f64;
            let mut below = 3.4_f64;
            for e in lesson.events.iter().filter(|e| e.hand == hand) {
                for p in &e.pitches {
                    let spaces = f64::from(p.staff_step - base) * 0.5;
                    above = above.max(spaces + 3.7);
                    below = below.max(-spaces + 3.7);
                }
            }
            (hand, base, above, below)
        })
        .collect();
    let spaces: f64 = extents.iter().map(|(_, _, a, b)| a + b).sum();
    let gap = ((h - 33.0) / spaces).clamp(2.0, 9.1);
    let mut y = (h - spaces * gap) / 2.0 + 6.0;
    let staff_count = extents.len();
    let staves: Vec<_> = extents
        .into_iter()
        .enumerate()
        .map(|(i, (hand, base, above, below))| {
            let ceiling = if i == 0 { 24.0 } else { y };
            let bottom = y + above * gap;
            y = bottom + below * gap;
            let floor = if i + 1 == staff_count { h } else { y };
            Staff {
                hand,
                base,
                bottom,
                gap,
                feedback_bounds: (ceiling + 11.0, floor - gap),
            }
        })
        .collect();
    let scale = gap * 4.0 / f64::from(font.units_per_em());
    let engrave = Engraver { cr, font, scale };
    let top = staves[0].top();
    let bottom = staves[staves.len() - 1].bottom;

    if next.is_some() {
        let x = measures.x(cursor);
        draw::wash(cr, GREEN, 0.095);
        cr.rectangle(
            x - gap * 0.9,
            top - 2.5 * gap,
            1.8 * gap,
            bottom - top + 5.0 * gap,
        );
        let _ = cr.fill();
        draw::wash(cr, GREEN, 0.35);
        line(cr, x, top - 2.5 * gap, x, top - 1.5 * gap, 1.2);
    }
    draw::ink(cr, LINE);
    for i in 0..count {
        draw::text(
            cr,
            &(first + i + 1).to_string(),
            measures.left + f64::from(i) * measures.width + 4.0,
            21.0,
            11.0,
            false,
        );
    }
    for staff in &staves {
        draw::ink(cr, LINE);
        for i in 0..5 {
            let y = staff.bottom - f64::from(i) * gap;
            line(cr, 20.0, y, w - 20.0, y, 0.85);
        }
        let (clef, anchor) = if staff.hand == Hand::Right {
            ('\u{e050}', 1.0)
        } else {
            ('\u{e062}', 3.0)
        };
        draw::ink(cr, INK);
        engrave.glyph(clef, 27.0, staff.bottom - anchor * gap);
        if first == 0 {
            engrave.centered('\u{e084}', 69.0, staff.bottom - gap * 3.0);
            engrave.centered('\u{e084}', 69.0, staff.bottom - gap);
        }
        for b in first..first + count {
            let events: Vec<_> = lesson
                .events
                .iter()
                .filter(|e| e.hand == staff.hand && e.tick / BAR == b)
                .collect();
            engrave.measure(staff, &measures, &events, next);
        }
    }
    draw::ink(cr, LINE);
    line(cr, 20.0, top, 20.0, bottom, 1.2);
    for i in 1..=count {
        let x = measures.left + f64::from(i) * measures.width;
        line(cr, x, top, x, bottom, 1.15);
        if first + i == lesson.bars {
            line(cr, x - 4.0, top, x - 4.0, bottom, 0.9);
        }
    }

    for note in session.wrong_notes(now) {
        let bar = ((note.position / f64::from(BAR)) as u16).min(lesson.bars - 1);
        if !(first..first + count).contains(&bar) {
            continue;
        }
        let Some((hand, pitch)) = wrong_pitch(lesson, note.key, note.position) else {
            continue;
        };
        let staff = staves.iter().find(|staff| staff.hand == hand).unwrap();
        // Keep the target readable when the played note is on the same line or space.
        let barline = measures.left + f64::from(bar - first + 1) * measures.width;
        let x = (measures.x(note.position) + 2.3 * gap).min(barline - gap);
        let opacity = 0.68 * (note.remaining(now).as_secs_f64() / 0.2).min(1.0);
        engrave.wrong_note(staff, x, pitch, opacity);
    }
}

fn wrong_pitch(lesson: &Lesson, key: u8, position: f64) -> Option<(Hand, Pitch)> {
    // MIDI cannot tell us which hand played. Use the nearest written pitch's staff,
    // favoring the nearest onset when two written pitches are equally close.
    let (event, pitch) = lesson
        .events
        .iter()
        .flat_map(|e| e.pitches.iter().map(move |p| (e, p)))
        .min_by(|(e0, p0), (e1, p1)| {
            p0.midi
                .abs_diff(key)
                .cmp(&p1.midi.abs_diff(key))
                .then_with(|| {
                    (f64::from(e0.tick) - position)
                        .abs()
                        .total_cmp(&(f64::from(e1.tick) - position).abs())
                })
        })?;
    let pitch = if pitch.midi == key {
        *pitch
    } else {
        Pitch::from_midi(key)
    };
    Some((event.hand, pitch))
}

fn line(cr: &Context, x0: f64, y0: f64, x1: f64, y1: f64, width: f64) {
    cr.set_line_width(width);
    cr.move_to(x0, y0);
    cr.line_to(x1, y1);
    let _ = cr.stroke();
}

#[derive(Default)]
struct Accidentals(BTreeMap<i16, i8>);

impl Accidentals {
    fn sign(&mut self, pitch: Pitch) -> Option<char> {
        let before = self
            .0
            .insert(pitch.staff_step, pitch.accidental)
            .unwrap_or(0);
        if before == pitch.accidental {
            return None;
        }
        Some(accidental_glyph(pitch.accidental))
    }
}

fn accidental_glyph(accidental: i8) -> char {
    match accidental {
        -2 => '\u{e264}',
        -1 => '\u{e260}',
        1 => '\u{e262}',
        2 => '\u{e263}',
        _ => '\u{e261}',
    }
}

struct Engraver<'a> {
    cr: &'a Context,
    font: Face<'static>,
    scale: f64,
}

impl Engraver<'_> {
    fn glyph(&self, character: char, x: f64, y: f64) {
        let Some(id) = self.font.glyph_index(character) else {
            return;
        };
        self.cr.new_path();
        let mut outline = Path {
            cr: self.cr,
            x,
            y,
            scale: self.scale,
            pen: (0.0, 0.0),
        };
        let _ = self.font.outline_glyph(id, &mut outline);
        let _ = self.cr.fill();
    }

    fn centered(&self, character: char, x: f64, y: f64) {
        let shift = self
            .font
            .glyph_index(character)
            .and_then(|id| self.font.glyph_bounding_box(id))
            .map_or(0.0, |bbox| {
                (f64::from(bbox.x_min) + f64::from(bbox.x_max)) * self.scale * 0.5
            });
        self.glyph(character, x - shift, y);
    }

    fn ledgers(&self, staff: &Staff, x: f64, step: i16) {
        let dy = step - staff.base;
        let gap = staff.gap;
        for n in 1..=(-dy / 2) {
            let y = staff.bottom + f64::from(n) * gap;
            line(self.cr, x - gap, y, x + gap, y, 0.9);
        }
        for n in 5..=(dy / 2) {
            let y = staff.bottom - f64::from(n) * gap;
            line(self.cr, x - gap, y, x + gap, y, 0.9);
        }
    }

    fn wrong_note(&self, staff: &Staff, x: f64, pitch: Pitch, opacity: f64) {
        let (top, bottom) = staff.feedback_bounds;
        let y = staff.y(pitch.staff_step);
        draw::wash(self.cr, WRONG, opacity);
        if !(top..=bottom).contains(&y) {
            // Leave the score in place if a very high or low note would be clipped.
            let (arrow, baseline) = if y < top {
                ("↑", top)
            } else {
                ("↓", bottom)
            };
            draw::text(
                self.cr,
                &format!("{arrow} {}", pitch.name()),
                x - staff.gap,
                baseline,
                11.0,
                true,
            );
            return;
        }
        self.ledgers(staff, x, pitch.staff_step);
        // Include even a natural sign so the ghost is unambiguous beside written accidentals.
        self.centered(accidental_glyph(pitch.accidental), x - 1.35 * staff.gap, y);
        self.centered('\u{e0a4}', x, y);
    }

    fn measure(&self, staff: &Staff, measures: &Measures, events: &[&Event], next: Option<u16>) {
        let mut signs = Accidentals::default();
        let mut i = 0;
        while i < events.len() {
            let e = events[i];
            let mut end = i + 1;
            if e.length < BEAT && !e.pitches.is_empty() {
                while end < events.len()
                    && events[end].tick / BEAT == e.tick / BEAT
                    && events[end].length == e.length
                    && !events[end].pitches.is_empty()
                {
                    end += 1;
                }
            }
            if end - i > 1 {
                let group = &events[i..end];
                let mut ymin = f64::INFINITY;
                let mut ymax = f64::NEG_INFINITY;
                for p in group.iter().flat_map(|e| &e.pitches) {
                    ymin = ymin.min(staff.y(p.staff_step));
                    ymax = ymax.max(staff.y(p.staff_step));
                }
                let up = (ymin + ymax) / 2.0 >= staff.bottom - 2.0 * staff.gap;
                let beam = if up {
                    ymin - 3.2 * staff.gap
                } else {
                    ymax + 3.2 * staff.gap
                };
                for event in group {
                    self.note(
                        staff,
                        event,
                        measures.x(f64::from(event.tick)),
                        &mut signs,
                        next == Some(event.tick),
                        Some((up, beam)),
                    );
                }
                let dx = stem_offset(staff.gap, up);
                let x0 = measures.x(f64::from(e.tick)) + dx;
                let x1 = measures.x(f64::from(events[end - 1].tick)) + dx;
                draw::ink(self.cr, INK);
                line(self.cr, x0, beam, x1, beam, 0.48 * staff.gap);
                if e.length == 1 {
                    let y = beam
                        + if up {
                            0.8 * staff.gap
                        } else {
                            -0.8 * staff.gap
                        };
                    line(self.cr, x0, y, x1, y, 0.44 * staff.gap);
                }
            } else {
                let x = if e.pitches.is_empty() && e.length == BAR {
                    measures.x(f64::from(e.tick + BAR / 2))
                } else {
                    measures.x(f64::from(e.tick))
                };
                self.note(staff, e, x, &mut signs, next == Some(e.tick), None);
            }
            i = end;
        }
    }

    fn note(
        &self,
        staff: &Staff,
        event: &Event,
        x: f64,
        signs: &mut Accidentals,
        active: bool,
        beam: Option<(bool, f64)>,
    ) {
        let gap = staff.gap;
        let color = if active { staff.tint() } else { INK };
        if event.pitches.is_empty() {
            let (glyph, line) = match event.length {
                16 => ('\u{e4e3}', 3.0),
                8 => ('\u{e4e4}', 2.0),
                4 => ('\u{e4e5}', 2.0),
                2 => ('\u{e4e6}', 2.0),
                _ => ('\u{e4e7}', 2.0),
            };
            draw::ink(self.cr, INK);
            self.centered(glyph, x, staff.bottom - gap * line);
            return;
        }

        let head = match event.length {
            16 => '\u{e0a2}',
            8 => '\u{e0a3}',
            _ => '\u{e0a4}',
        };
        let mut ymin = f64::INFINITY;
        let mut ymax = f64::NEG_INFINITY;
        let mut last_acc = None::<i16>;
        let mut col = 0.0;
        for &p in &event.pitches {
            let y = staff.y(p.staff_step);
            ymin = ymin.min(y);
            ymax = ymax.max(y);
            draw::ink(self.cr, INK);
            self.ledgers(staff, x, p.staff_step);
            draw::ink(self.cr, color);
            if let Some(sign) = signs.sign(p) {
                col = if last_acc.is_some_and(|last| (p.staff_step - last).abs() < 5) {
                    col + 1.0
                } else {
                    0.0
                };
                self.centered(sign, x - (1.35 + col * 0.85) * gap, y);
                last_acc = Some(p.staff_step);
            }
            self.centered(head, x, y);
        }
        if event.length == 16 {
            return;
        }
        let (up, tip) = beam.unwrap_or_else(|| {
            let up = (ymin + ymax) / 2.0 >= staff.bottom - 2.0 * gap;
            (
                up,
                if up {
                    ymin - gap * 3.35
                } else {
                    ymax + gap * 3.35
                },
            )
        });
        let sx = x + stem_offset(gap, up);
        draw::ink(self.cr, color);
        line(
            self.cr,
            sx,
            if up { ymax } else { ymin },
            sx,
            tip,
            (0.14 * gap).max(0.8),
        );
        if beam.is_none() && event.length < BEAT {
            let flag = match (event.length, up) {
                (2, true) => '\u{e240}',
                (2, false) => '\u{e241}',
                (_, true) => '\u{e242}',
                (_, false) => '\u{e243}',
            };
            self.glyph(flag, sx - 0.5, tip);
        }
    }
}

fn stem_offset(gap: f64, up: bool) -> f64 {
    if up { gap * 0.52 } else { -gap * 0.52 }
}

struct Path<'a> {
    cr: &'a Context,
    x: f64,
    y: f64,
    scale: f64,
    pen: (f32, f32),
}

impl Path<'_> {
    fn point(&self, x: f32, y: f32) -> (f64, f64) {
        (
            self.x + f64::from(x) * self.scale,
            self.y - f64::from(y) * self.scale,
        )
    }
}

impl OutlineBuilder for Path<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let (u, v) = self.point(x, y);
        self.cr.move_to(u, v);
        self.pen = (x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let (u, v) = self.point(x, y);
        self.cr.line_to(u, v);
        self.pen = (x, y);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let k = 2.0 / 3.0;
        self.curve_to(
            self.pen.0 + k * (x1 - self.pen.0),
            self.pen.1 + k * (y1 - self.pen.1),
            x + k * (x1 - x),
            y + k * (y1 - y),
            x,
            y,
        );
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (u1, v1) = self.point(x1, y1);
        let (u2, v2) = self.point(x2, y2);
        let (u, v) = self.point(x, y);
        self.cr.curve_to(u1, v1, u2, v2, u, v);
        self.pen = (x, y);
    }
    fn close(&mut self) {
        self.cr.close_path();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        curriculum::{LESSON_COUNT, LESSONS_PER_WEEK},
        session::{FEEDBACK_DURATION, Feedback},
    };
    use gtk::cairo::{Format, ImageSurface};

    #[test]
    fn a_written_natural_cancels_an_accidental_in_the_measure() {
        let mut signs = Accidentals::default();
        let sharp = Pitch::spelled(28, 61);
        let natural = Pitch::spelled(28, 60);
        assert_eq!(signs.sign(sharp), Some('\u{e262}'));
        assert_eq!(signs.sign(sharp), None);
        assert_eq!(signs.sign(natural), Some('\u{e261}'));
        assert_eq!(Accidentals::default().sign(natural), None);
    }

    #[test]
    fn wrong_pitches_use_the_nearest_staff_and_prefer_written_spellings() {
        let lesson = Lesson::new(3 * LESSONS_PER_WEEK + 5); // Two-handed F major
        let (hand, pitch) = wrong_pitch(&lesson, 70, 0.0).unwrap();
        assert_eq!((hand, pitch.name()), (Hand::Right, "B♭4".into()));
        let (hand, pitch) = wrong_pitch(&lesson, 58, 0.0).unwrap();
        assert_eq!((hand, pitch.name()), (Hand::Left, "B♭3".into()));
        let (hand, pitch) = wrong_pitch(&lesson, 66, 0.0).unwrap();
        assert_eq!((hand, pitch.name()), (Hand::Right, "F♯4".into()));
    }

    #[test]
    fn wrong_notes_are_visible_and_clear_without_advancing_the_sheet() {
        fn render(session: &Session, now: Instant) -> Vec<u8> {
            let mut surface = ImageSurface::create(Format::ARgb32, 600, 215).unwrap();
            let cr = Context::new(&surface).unwrap();
            paint(&cr, 600.0, 215.0, session, now);
            drop(cr);
            surface.data().unwrap().to_vec()
        }

        let now = Instant::now();
        let mut session = Session::new(Lesson::new(0));
        let original = render(&session, now);
        for key in [61, 0, 127] {
            session.start(now);
            assert_eq!(session.press(key, now), Feedback::Wrong);
            let overlay = render(&session, now);
            assert!(
                overlay.as_chunks::<4>().0.iter().any(|&pixel| {
                    let argb = u32::from_ne_bytes(pixel);
                    let red = (argb >> 16) & 0xff;
                    red > ((argb >> 8) & 0xff) + 40 && red > (argb & 0xff) + 40
                }),
                "no visible red overlay for MIDI {key}"
            );
            assert_eq!(render(&session, now + FEEDBACK_DURATION), original);
        }
    }

    #[test]
    fn engraves_every_score_at_small_and_large_sizes() {
        let font = Face::parse(FONT, 0).unwrap();
        assert!(font.glyph_index('\u{e062}').is_some());
        let now = Instant::now();
        let surface = ImageSurface::create(Format::ARgb32, 1100, 350).unwrap();
        let cr = Context::new(&surface).unwrap();
        for i in 0..LESSON_COUNT {
            let session = Session::new(Lesson::new(i));
            paint(&cr, 600.0, 215.0, &session, now);
            paint(&cr, 1080.0, 340.0, &session, now);
        }
        assert!(cr.status().is_ok());
    }
}
