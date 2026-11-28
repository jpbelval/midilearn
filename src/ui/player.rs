use std::{cell::Cell, rc::Rc, time::Instant};

use gtk::prelude::*;

use crate::{
    curriculum::{LESSON_COUNT, LessonInfo, UNITS},
    draw,
    music::{BEAT, DisplayMode, Hand},
    notation,
    session::{FEEDBACK_DURATION, Feedback, PASS_SCORE, Phase},
};

use super::{State, Ui, button, column, label, margin, row, set_label, wrapping};

pub struct Player {
    pub root: gtk::Box,
    pub keyboard: gtk::DrawingArea,
    pub start: gtk::Button,
    back: gtk::Button,
    next: gtk::Button,
    falling: gtk::Button,
    sheet: gtk::Button,
    score: gtk::DrawingArea,
    title: gtk::Label,
    context: gtk::Label,
    tip: gtk::Label,
    pulse: gtk::Label,
    progress: gtk::ProgressBar,
    count: gtk::Label,
    right: gtk::Label,
    left: gtk::Label,
    feedback: gtk::Label,
    detail: gtk::Label,
    drawn: Cell<Option<(Phase, usize)>>,
    was_moving: Cell<bool>,
}

impl Player {
    pub fn new(mode: DisplayMode) -> Self {
        let root = column(13);
        margin(&root, 17, 25);
        let toolbar = row(14);
        let back = button("‹  Learning path", "secondary");
        toolbar.append(&back);
        let spacer = row(0);
        spacer.set_hexpand(true);
        toolbar.append(&spacer);
        let modes = row(3);
        modes.add_css_class("segmented");
        let falling = button("Falling notes", "segment");
        let sheet = button("Sheet music", "segment");
        modes.append(&falling);
        modes.append(&sheet);
        toolbar.append(&modes);
        root.append(&toolbar);

        let heading = column(4);
        let context = label("", "kicker");
        let title = label("", "page-title");
        let tip = wrapping("", "muted");
        heading.append(&context);
        heading.append(&title);
        heading.append(&tip);
        root.append(&heading);

        let status = row(9);
        let left = label("●  Left hand", "hand-left");
        let right = label("●  Right hand", "hand-right");
        status.append(&left);
        status.append(&right);
        let spacer = row(0);
        spacer.set_hexpand(true);
        status.append(&spacer);
        let pulse = label("", "pace-tag");
        status.append(&pulse);
        let count = label("", "pace-tag");
        status.append(&count);
        root.append(&status);

        let instrument = column(0);
        instrument.set_vexpand(true);
        instrument.add_css_class("instrument");
        instrument.set_overflow(gtk::Overflow::Hidden);
        let score = gtk::DrawingArea::new();
        score.set_content_height(228);
        score.set_vexpand(true);
        score.update_property(&[gtk::accessible::Property::Label("Exercise score")]);
        instrument.append(&score);
        let keyboard = gtk::DrawingArea::new();
        keyboard.set_content_height(104);
        instrument.append(&keyboard);
        root.append(&instrument);

        let progress = gtk::ProgressBar::new();
        progress.add_css_class("lesson-progress");
        progress.update_property(&[gtk::accessible::Property::Label("Exercise progress")]);
        root.append(&progress);

        let bottom = row(10);
        let hints = column(3);
        hints.set_hexpand(true);
        hints.set_valign(gtk::Align::Center);
        let feedback = wrapping("", "coach");
        let detail = wrapping("", "muted-small");
        hints.append(&feedback);
        hints.append(&detail);
        bottom.append(&hints);
        let start = button("Start exercise", "primary");
        start.set_valign(gtk::Align::Center);
        bottom.append(&start);
        let next = button("Next exercise  ›", "primary");
        next.set_valign(gtk::Align::Center);
        next.set_visible(false);
        bottom.append(&next);
        root.append(&bottom);

        let player = Self {
            root,
            keyboard,
            start,
            back,
            next,
            falling,
            sheet,
            score,
            title,
            context,
            tip,
            pulse,
            progress,
            count,
            right,
            left,
            feedback,
            detail,
            drawn: Cell::new(None),
            was_moving: Cell::new(false),
        };
        player.set_view(mode);
        player
    }

    pub fn wire(&self, ui: &Rc<Ui>) {
        ui.click(&self.back, |ui| ui.show_learn());
        ui.click(&self.start, |ui| ui.start_or_stop());
        ui.click(&self.falling, |ui| ui.set_view(DisplayMode::Falling));
        ui.click(&self.sheet, |ui| ui.set_view(DisplayMode::Sheet));
        ui.click(&self.next, |ui| {
            let next = ui
                .state
                .borrow()
                .session
                .as_ref()
                .map(|session| session.lesson.info.index + 1);
            if let Some(index) = next {
                ui.open_lesson(index);
            }
        });
        let weak = Rc::downgrade(ui);
        self.score.set_draw_func(move |_, cr, w, h| {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let state = ui.state.borrow();
            let Some(session) = &state.session else {
                return;
            };
            let (w, h) = (f64::from(w), f64::from(h));
            let now = Instant::now();
            match state.saved.view {
                DisplayMode::Falling => draw::falling(cr, w, h, state.practice_keys, session, now),
                DisplayMode::Sheet => notation::paint(cr, w, h, session, now),
            }
        });
        let weak = Rc::downgrade(ui);
        self.keyboard.set_draw_func(move |_, cr, w, h| {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let state = ui.state.borrow();
            let guidance = state
                .session
                .as_ref()
                .filter(|s| !s.timed() && state.saved.view == DisplayMode::Falling);
            draw::keyboard(
                cr,
                f64::from(w),
                f64::from(h),
                state.practice_keys,
                &state.keys,
                guidance,
            );
        });
    }

    pub fn set_view(&self, view: DisplayMode) {
        self.falling.set_css_classes(&[
            "segment",
            if view == DisplayMode::Falling {
                "selected"
            } else {
                "segment-off"
            },
        ]);
        self.sheet.set_css_classes(&[
            "segment",
            if view == DisplayMode::Sheet {
                "selected"
            } else {
                "segment-off"
            },
        ]);
        self.score.queue_draw();
        self.keyboard.queue_draw();
    }

    pub fn open(&self, info: LessonInfo, view: DisplayMode) {
        let unit = &UNITS[info.week];
        self.title.set_label(info.title);
        self.context.set_label(&format!(
            "{}  /  WEEK {:02}  /  EXERCISE {}  ·  {}",
            info.stage.name().to_uppercase(),
            info.week + 1,
            info.slot + 1,
            unit.key()
        ));
        self.tip.set_label(unit.tip);
        self.drawn.set(None);
        self.left
            .set_visible(info.hands.parts().contains(&Hand::Left));
        self.right
            .set_visible(info.hands.parts().contains(&Hand::Right));
        self.set_view(view);
        self.next.set_visible(false);
    }

    pub fn update(&self, state: &State) {
        let Some(session) = &state.session else {
            return;
        };
        let now = Instant::now();
        let phase = session.phase(now);
        let total = session.lesson.steps.len();
        let step = session.processed();
        let position = session.position(now);
        let timed = session.timed();
        let show_next = session.summary().is_some_and(|s| s.passed)
            && session.lesson.info.index + 1 < LESSON_COUNT;
        if self.next.is_visible() != show_next {
            self.next.set_visible(show_next);
        }
        let start_text = match phase {
            Phase::Ready => "Start exercise",
            Phase::CountIn(_) | Phase::Playing => "Stop",
            Phase::Finished => "Play again",
        };
        if self.start.label().as_deref() != Some(start_text) {
            self.start.set_label(start_text);
        }
        if show_next || matches!(phase, Phase::Playing | Phase::CountIn(_)) {
            if self.start.has_css_class("primary") {
                self.start.remove_css_class("primary");
                self.start.add_css_class("secondary");
            }
        } else if !self.start.has_css_class("primary") {
            self.start.remove_css_class("secondary");
            self.start.add_css_class("primary");
        }
        let pace = if timed {
            let bpm = session.lesson.info.bpm;
            match phase {
                Phase::Playing => format!(
                    "{bpm} BPM  ·  Beat {} / 4",
                    (position / f64::from(BEAT)).floor() as usize % 4 + 1
                ),
                _ => format!("{bpm} BPM"),
            }
        } else {
            "Your pace".into()
        };
        set_label(&self.pulse, &pace);
        set_label(
            &self.count,
            &format!(
                "{} / {total} {}",
                if timed { session.hit_count() } else { step },
                if timed { "hits" } else { "steps" }
            ),
        );
        if (self.progress.fraction() - step as f64 / total as f64).abs() > f64::EPSILON {
            self.progress.set_fraction(step as f64 / total as f64);
        }

        let recent = state
            .feedback
            .filter(|(_, at)| now.saturating_duration_since(*at) < FEEDBACK_DURATION);
        let (message, detail) = match phase {
            Phase::Finished => {
                let result = session.summary().unwrap();
                let heading = if result.passed {
                    "Exercise complete"
                } else {
                    "Keep practicing"
                };
                let detail = if timed {
                    format!(
                        "{} of {} onsets matched  ·  {} extra attacks{}",
                        result.matched,
                        result.total,
                        result.mistakes,
                        if result.passed {
                            String::new()
                        } else {
                            format!("  ·  {PASS_SCORE}% to pass")
                        }
                    )
                } else {
                    format!(
                        "You played all {} steps  ·  {} wrong {}",
                        result.total,
                        result.mistakes,
                        if result.mistakes == 1 {
                            "note"
                        } else {
                            "notes"
                        }
                    )
                };
                (format!("{heading}  ·  {}% accuracy", result.score), detail)
            }
            Phase::Ready => (
                if timed {
                    "Listen for the four-beat count-in."
                } else {
                    "Ready when you are."
                }
                .into(),
                if timed {
                    "Play in time with the beat. Press chord notes together."
                } else {
                    "The exercise waits for you. Use MIDI or the keys shown on the piano."
                }
                .into(),
            ),
            Phase::CountIn(beats) => (
                format!("Count-in  ·  {beats}"),
                "Follow the click. The first bar is next.".into(),
            ),
            Phase::Playing => {
                let hint = match recent.map(|(feedback, _)| feedback) {
                    Some(Feedback::Wrong) if !timed => "Try the highlighted notes again.".into(),
                    Some(Feedback::Wrong) => "Wrong note. Keep going with the beat.".into(),
                    Some(Feedback::EarlyOrLate) => "Watch the timing. Keep going.".into(),
                    _ if timed && state.saved.view == DisplayMode::Falling => {
                        "Play when the notes reach the line.".into()
                    }
                    _ if timed => "Read ahead and play on the beat.".into(),
                    _ if state.saved.view == DisplayMode::Sheet => {
                        "Play the highlighted notes on the staff.".into()
                    }
                    _ => session.expected().map_or_else(
                        || "Keep playing.".into(),
                        |step| {
                            format!(
                                "Play {}",
                                step.pitches
                                    .iter()
                                    .map(|p| p.name())
                                    .collect::<Vec<_>>()
                                    .join(" + ")
                            )
                        },
                    ),
                };
                let detail = if session
                    .expected()
                    .is_some_and(|step| step.pitches.len() > 1)
                {
                    "Press the notes together."
                } else if timed {
                    "The exercise keeps moving at this tempo."
                } else {
                    "Take your time and release the key before repeating a note."
                };
                (hint, detail.into())
            }
        };
        set_label(&self.feedback, &message);
        set_label(&self.detail, &detail);
        let changed = self.drawn.replace(Some((phase, step))) != Some((phase, step));
        // A fading Sheet marker also needs redraws while a self-paced exercise is waiting.
        let moving = session.moving(now)
            || (state.saved.view == DisplayMode::Sheet
                && session.wrong_notes(now).next().is_some());
        if self.was_moving.replace(moving) || moving || changed {
            self.score.queue_draw();
        }
        if changed {
            self.keyboard.queue_draw();
        }
    }
}
