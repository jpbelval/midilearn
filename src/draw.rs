use std::time::Instant;

use gtk::cairo::{Context, FontSlant, FontWeight, LinearGradient};

use crate::{
    audio::{Patch, release_level},
    midi::Keys,
    music::{BEAT, Hand, Keyboard, black_key, midi_name},
    session::Session,
};

pub type Color = (f64, f64, f64);
pub const MINT: Color = (0.57, 0.89, 0.68);
pub const BLUE: Color = (0.51, 0.77, 0.99);

pub fn ink(cr: &Context, (r, g, b): Color) {
    cr.set_source_rgb(r, g, b);
}
pub fn wash(cr: &Context, (r, g, b): Color, alpha: f64) {
    cr.set_source_rgba(r, g, b, alpha);
}

pub fn rect(cr: &Context, x: f64, y: f64, w: f64, h: f64, radius: f64) {
    use std::f64::consts::{FRAC_PI_2, PI};
    let r = radius.min(w / 2.0).min(h / 2.0).max(0.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, FRAC_PI_2);
    cr.arc(x + r, y + h - r, r, FRAC_PI_2, PI);
    cr.arc(x + r, y + r, r, PI, PI + FRAC_PI_2);
    cr.close_path();
}

pub fn text(cr: &Context, value: &str, x: f64, baseline: f64, size: f64, center: bool) {
    cr.select_font_face("Sans", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(size);
    let dx = if center {
        cr.text_extents(value)
            .map_or(0.0, |m| m.width() / 2.0 + m.x_bearing())
    } else {
        0.0
    };
    cr.move_to(x - dx, baseline);
    let _ = cr.show_text(value);
}

pub fn envelope(cr: &Context, w: f64, h: f64, patch: Patch) {
    let pad = 14.0;
    let top = 12.0;
    let bottom = h - 25.0;
    if w <= 2.0 * pad || bottom <= top {
        return;
    }

    rect(cr, 0.0, 0.0, w, h, 10.0);
    ink(cr, (0.10, 0.22, 0.18));
    let _ = cr.fill();

    // Show an example note with a 300 ms hold after the decay phase.
    let attack = f64::from(patch.attack);
    let decay_end = attack + f64::from(patch.decay);
    let note_off = decay_end + 300.0;
    let end = note_off + f64::from(patch.release);
    let x = |ms: f64| pad + ms / end * (w - 2.0 * pad);
    let y = |level: f64| bottom - level * (bottom - top);

    wash(cr, MINT, 0.20);
    cr.set_line_width(1.0);
    for level in [0.0, 0.25, 0.5, 0.75, 1.0] {
        cr.move_to(x(0.0), y(level));
        cr.line_to(x(end), y(level));
    }
    let _ = cr.stroke();
    cr.set_dash(&[3.0, 3.0], 0.0);
    cr.move_to(x(note_off), top);
    cr.line_to(x(note_off), bottom);
    let _ = cr.stroke();
    cr.set_dash(&[], 0.0);

    let sustain = patch.sustain_level();
    cr.move_to(x(0.0), y(0.0));
    cr.line_to(x(attack), y(1.0));
    cr.line_to(x(decay_end), y(sustain));
    cr.line_to(x(note_off), y(sustain));
    for i in 1..=48 {
        let t = f64::from(i) / 48.0;
        cr.line_to(
            x(note_off + t * (end - note_off)),
            y(sustain * release_level(t)),
        );
    }
    let curve = cr.copy_path();
    cr.line_to(x(end), y(0.0));
    cr.close_path();
    wash(cr, MINT, 0.16);
    let _ = cr.fill();
    ink(cr, MINT);
    cr.set_line_width(2.0);
    if let Ok(curve) = curve {
        cr.append_path(&curve);
        let _ = cr.stroke();
    }
    for (ms, level) in [(attack, 1.0), (decay_end, sustain), (note_off, sustain)] {
        cr.arc(x(ms), y(level), 2.5, 0.0, std::f64::consts::TAU);
        let _ = cr.fill();
    }
    ink(cr, (0.79, 0.90, 0.83));
    text(cr, "Note on", pad, h - 8.0, 11.0, false);
    text(
        cr,
        "Note off",
        x(note_off).max(pad + 74.0).min(w - 32.0),
        h - 8.0,
        11.0,
        true,
    );
}

#[derive(Clone, Copy)]
struct Lane {
    key: u8,
    x: f64,
    width: f64,
    black: bool,
}

impl Lane {
    fn center(self) -> f64 {
        self.x + self.width / 2.0
    }
    fn contains(self, x: f64) -> bool {
        x >= self.x && x < self.x + self.width
    }
}

pub struct Layout {
    lanes: Vec<Lane>,
}

impl Layout {
    pub fn new(keyboard: Keyboard, width: f64) -> Self {
        let whites = (keyboard.low..=keyboard.high)
            .filter(|&key| !black_key(key))
            .count();
        let span = width / whites.max(1) as f64;
        let mut position = 0;
        let lanes = (keyboard.low..=keyboard.high)
            .map(|key| {
                let x = f64::from(position) * span;
                if black_key(key) {
                    Lane {
                        key,
                        x: x - span * 0.31,
                        width: span * 0.62,
                        black: true,
                    }
                } else {
                    position += 1;
                    Lane {
                        key,
                        x,
                        width: span,
                        black: false,
                    }
                }
            })
            .collect();
        Self { lanes }
    }

    fn find(&self, key: u8) -> Option<Lane> {
        self.lanes.iter().find(|lane| lane.key == key).copied()
    }

    pub fn hit(&self, x: f64, y: f64, height: f64) -> Option<u8> {
        if !(0.0..=height).contains(&y) {
            return None;
        }
        self.lanes
            .iter()
            .find(|lane| lane.black && y < height * 0.63 && lane.contains(x))
            .or_else(|| {
                self.lanes
                    .iter()
                    .find(|lane| !lane.black && lane.contains(x))
            })
            .map(|lane| lane.key)
    }
}

pub fn keyboard(
    cr: &Context,
    w: f64,
    h: f64,
    board: Keyboard,
    keys: &Keys,
    lesson: Option<&Session>,
) {
    ink(cr, (0.10, 0.17, 0.16));
    let _ = cr.paint();
    let layout = Layout::new(board, w);
    for black in [false, true] {
        for lane in layout.lanes.iter().filter(|lane| lane.black == black) {
            let pressed = keys.held(lane.key);
            let expected_hand = lesson.and_then(|s| {
                let tick = s.expected()?.tick;
                s.lesson
                    .events
                    .iter()
                    .find(|e| e.tick == tick && e.pitches.iter().any(|p| p.midi == lane.key))
                    .map(|e| e.hand)
            });
            let tint = match expected_hand {
                Some(Hand::Left) => BLUE,
                _ => MINT,
            };
            let end = if black { h * 0.63 } else { h - 2.0 };
            let trim = if black { 0.0 } else { 0.8 };
            let base = if pressed {
                tint
            } else if black {
                (0.13, 0.21, 0.21)
            } else {
                (0.99, 0.98, 0.94)
            };
            rect(
                cr,
                lane.x + trim,
                if black { -4.0 } else { -5.0 },
                lane.width - 2.0 * trim,
                end + 5.0,
                4.0,
            );
            let gradient = LinearGradient::new(0.0, 0.0, 0.0, end);
            let (r, g, b) = base;
            gradient.add_color_stop_rgb(
                0.0,
                r * if black { 0.68 } else { 0.95 },
                g * 0.95,
                b * 0.95,
            );
            gradient.add_color_stop_rgb(0.9, r, g, b);
            gradient.add_color_stop_rgb(1.0, r * 0.86, g * 0.86, b * 0.86);
            let _ = cr.set_source(&gradient);
            let _ = cr.fill();

            if expected_hand.is_some() && !pressed {
                ink(
                    cr,
                    if black {
                        tint
                    } else if expected_hand == Some(Hand::Left) {
                        (0.22, 0.48, 0.80)
                    } else {
                        (0.18, 0.55, 0.34)
                    },
                );
                rect(cr, lane.center() - 3.0, end - 9.0, 6.0, 4.0, 2.0);
                let _ = cr.fill();
            }
            if lane.width > 18.0 {
                let label_y = end
                    - if expected_hand.is_some() && !pressed {
                        17.0
                    } else {
                        11.0
                    };
                if lane.key % 12 == 0 && !black {
                    ink(cr, (0.16, 0.34, 0.28));
                    text(
                        cr,
                        &midi_name(lane.key),
                        lane.center(),
                        label_y - 16.0,
                        11.0,
                        true,
                    );
                }
                if let Some(key) = board.char_for_note(lane.key) {
                    ink(
                        cr,
                        if black && !pressed {
                            (0.81, 0.85, 0.84)
                        } else {
                            (0.30, 0.40, 0.38)
                        },
                    );
                    text(cr, &key.to_string(), lane.center(), label_y, 11.0, true);
                }
            }
        }
    }
}

pub fn falling(cr: &Context, w: f64, h: f64, board: Keyboard, session: &Session, now: Instant) {
    let gradient = LinearGradient::new(0.0, 0.0, 0.0, h);
    gradient.add_color_stop_rgb(0.0, 0.08, 0.16, 0.15);
    gradient.add_color_stop_rgb(1.0, 0.12, 0.23, 0.21);
    let _ = cr.set_source(&gradient);
    let _ = cr.paint();
    let layout = Layout::new(board, w);
    let hit = h - 10.0;
    let position = session.position(now);
    let pixels = (h / 4.7).clamp(35.0, 74.0) / f64::from(BEAT);
    for lane in layout.lanes.iter().filter(|lane| !lane.black) {
        wash(
            cr,
            (0.81, 0.96, 0.90),
            if lane.key % 12 == 0 { 0.17 } else { 0.067 },
        );
        cr.set_line_width(1.0);
        cr.move_to(lane.x, 0.0);
        cr.line_to(lane.x, hit);
        let _ = cr.stroke();
    }
    for beat in (position / f64::from(BEAT)).floor() as i32
        ..=(position / f64::from(BEAT)).floor() as i32 + 13
    {
        let y = hit - (f64::from(beat) * f64::from(BEAT) - position) * pixels;
        if y < 0.0 {
            break;
        }
        wash(
            cr,
            (0.75, 0.93, 0.83),
            if beat.rem_euclid(4) == 0 { 0.20 } else { 0.08 },
        );
        cr.move_to(0.0, y);
        cr.line_to(w, y);
        let _ = cr.stroke();
    }
    let _ = cr.save();
    cr.rectangle(0.0, 0.0, w, hit + 2.0);
    cr.clip();
    // Draw the later bars first, so the current target stays on top at the strike line.
    for e in session.lesson.events.iter().rev() {
        let bottom = hit - (f64::from(e.tick) - position) * pixels;
        let top = bottom - f64::from(e.length) * pixels + 3.0;
        if bottom < 0.0 || top > hit + 2.0 {
            continue;
        }
        let color = if e.hand == Hand::Left { BLUE } else { MINT };
        let current = session.expected().is_some_and(|step| step.tick == e.tick);
        for pitch in &e.pitches {
            let Some(lane) = layout.find(pitch.midi) else {
                continue;
            };
            let width = (lane.width * 0.64).max(5.0);
            rect(
                cr,
                lane.center() - width / 2.0,
                top,
                width,
                (bottom - top).max(2.0),
                width.min(7.0),
            );
            wash(
                cr,
                color,
                if current {
                    1.0
                } else if f64::from(e.tick) < position {
                    0.25
                } else {
                    0.76
                },
            );
            let _ = cr.fill();
            if width >= 24.0
                && bottom.min(hit + 2.0) - top > 21.0
                && f64::from(e.tick) >= position - 0.2
            {
                ink(cr, (0.07, 0.19, 0.16));
                text(
                    cr,
                    &pitch.name(),
                    lane.center(),
                    bottom.min(hit) - 9.0,
                    10.0,
                    true,
                );
            }
        }
    }
    let _ = cr.restore();
    wash(cr, MINT, 0.85);
    cr.set_line_width(1.6);
    cr.move_to(0.0, hit + 0.5);
    cr.line_to(w, hit + 0.5);
    let _ = cr.stroke();
}

pub fn hero(cr: &Context, w: f64, h: f64) {
    let scale = (w / 256.0).min(h / 158.0);
    cr.translate(w * 0.53, h * 0.52);
    cr.scale(scale, scale);
    wash(cr, MINT, 0.14);
    cr.set_line_width(1.0);
    for i in -2..=2 {
        let y = f64::from(i) * 9.0;
        cr.move_to(-124.0, y + 29.0);
        cr.curve_to(-55.0, y - 34.0, 42.0, y + 55.0, 124.0, y - 35.0);
        let _ = cr.stroke();
    }
    let _ = cr.save();
    cr.translate(6.0, 27.0);
    cr.rotate(-0.19);
    wash(cr, (0.01, 0.11, 0.08), 0.45);
    rect(cr, -92.0, -36.0, 190.0, 80.0, 15.0);
    let _ = cr.fill();
    ink(cr, (0.11, 0.32, 0.26));
    rect(cr, -96.0, -43.0, 190.0, 80.0, 14.0);
    let _ = cr.fill_preserve();
    wash(cr, MINT, 0.29);
    cr.set_line_width(1.1);
    let _ = cr.stroke();
    for i in 0..7 {
        let x = -85.0 + f64::from(i) * 24.0;
        ink(
            cr,
            if i == 2 || i == 4 {
                MINT
            } else {
                (0.94, 0.97, 0.89)
            },
        );
        rect(cr, x, -27.0, 22.0, 53.0, 4.0);
        let _ = cr.fill();
    }
    for i in [1, 2, 4, 5, 6] {
        ink(cr, (0.06, 0.18, 0.15));
        rect(cr, -93.0 + f64::from(i) * 24.0, -28.0, 14.0, 31.0, 3.0);
        let _ = cr.fill();
    }
    let _ = cr.restore();
    for (x, y, opacity) in [
        (-63.0, -25.0, 0.84),
        (25.0, -45.0, 0.9),
        (90.0, -36.0, 0.62),
    ] {
        wash(cr, MINT, opacity);
        let _ = cr.save();
        cr.translate(x, y);
        cr.rotate(-0.21);
        cr.scale(1.4, 1.0);
        cr.arc(0.0, 0.0, 4.0, 0.0, std::f64::consts::TAU);
        let _ = cr.fill();
        let _ = cr.restore();
        cr.set_line_width(2.0);
        cr.move_to(x + 4.6, y - 1.0);
        cr.line_to(x + 4.6, y - 23.0);
        cr.rel_line_to(8.0, 4.0);
        let _ = cr.stroke();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_keys_take_precedence_only_where_drawn() {
        let board = Keyboard::free(0);
        let layout = Layout::new(board, 630.0);
        let sharp = layout.find(49).unwrap();
        assert_eq!(layout.hit(sharp.center(), 8.0, 100.0), Some(49));
        assert_eq!(layout.hit(sharp.center() - 1.0, 90.0, 100.0), Some(48));
        assert_eq!(layout.hit(-5.0, 8.0, 100.0), None);
        assert_eq!(board.note_for_char('Q'), Some(60));
        assert_eq!(board.note_for_char('z'), Some(48));
    }
}
