use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

use crate::{
    curriculum::{Lesson, Stage, Step},
    music::{BAR, BEAT},
};

pub const PASS_SCORE: u8 = 80;
const COUNT_IN: i32 = 4;
const GLIDE: Duration = Duration::from_millis(170);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ready,
    CountIn(u8),
    Playing,
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feedback {
    Ignore,
    Matched,
    Wrong,
    EarlyOrLate,
}

#[derive(Clone, Copy, Debug)]
pub struct Summary {
    pub matched: usize,
    pub total: usize,
    pub mistakes: usize,
    pub score: u8,
    pub passed: bool,
}

pub struct Session {
    pub lesson: Lesson,
    first_beat: Option<Instant>,
    next: usize,
    hits: usize,
    extras: usize,
    pending: BTreeSet<u8>,
    last_click: i32,
    finished: bool,
    last_step: Option<(u16, Instant)>,
}

impl Session {
    pub fn new(lesson: Lesson) -> Self {
        Self {
            lesson,
            first_beat: None,
            next: 0,
            hits: 0,
            extras: 0,
            pending: BTreeSet::new(),
            last_click: -COUNT_IN - 1,
            finished: false,
            last_step: None,
        }
    }

    pub fn start(&mut self, now: Instant) {
        self.reset();
        self.first_beat = Some(if self.timed() {
            now + Duration::from_secs_f64(f64::from(COUNT_IN) * self.seconds_per_beat())
        } else {
            now
        });
    }

    pub fn reset(&mut self) {
        self.first_beat = None;
        self.next = 0;
        self.hits = 0;
        self.extras = 0;
        self.pending.clear();
        self.last_click = -COUNT_IN - 1;
        self.finished = false;
        self.last_step = None;
    }

    pub fn timed(&self) -> bool {
        self.lesson.info.stage.timed()
    }

    fn seconds_per_beat(&self) -> f64 {
        60.0 / f64::from(self.lesson.info.bpm)
    }
    fn seconds_per_tick(&self) -> f64 {
        self.seconds_per_beat() / f64::from(BEAT)
    }

    fn position_timed(&self, now: Instant) -> f64 {
        let Some(start) = self.first_beat else {
            return 0.0;
        };
        let seconds = if now >= start {
            (now - start).as_secs_f64()
        } else {
            -(start - now).as_secs_f64()
        };
        seconds / self.seconds_per_tick()
    }

    pub fn phase(&self, now: Instant) -> Phase {
        if self.finished {
            Phase::Finished
        } else if self.first_beat.is_none() {
            Phase::Ready
        } else if self.timed() && self.position_timed(now) < 0.0 {
            Phase::CountIn(
                ((-self.position_timed(now) / f64::from(BEAT)).ceil() as u8).min(COUNT_IN as u8),
            )
        } else {
            Phase::Playing
        }
    }

    pub fn expected(&self) -> Option<&Step> {
        self.lesson.steps.get(self.next)
    }
    pub fn processed(&self) -> usize {
        self.next
    }
    pub fn hit_count(&self) -> usize {
        self.hits
    }

    pub fn position(&self, now: Instant) -> f64 {
        if self.timed() {
            self.position_timed(now)
                .min(f64::from(self.lesson.bars * BAR))
        } else {
            let target = self
                .expected()
                .map_or(self.lesson.bars * BAR, |step| step.tick);
            if let Some((old, at)) = self.last_step {
                let t = (now.saturating_duration_since(at).as_secs_f64() / GLIDE.as_secs_f64())
                    .clamp(0.0, 1.0);
                let blend = 1.0 - (1.0 - t).powi(2);
                f64::from(old) * (1.0 - blend) + f64::from(target) * blend
            } else {
                f64::from(target)
            }
        }
    }

    pub fn moving(&self, now: Instant) -> bool {
        if self.timed() {
            matches!(self.phase(now), Phase::Playing | Phase::CountIn(_))
        } else {
            self.last_step
                .is_some_and(|(_, at)| now.saturating_duration_since(at) < GLIDE)
        }
    }

    // Do not allow adjacent onsets' timing windows to overlap at quick tempos.
    fn window(&self, index: usize) -> (f64, f64) {
        let steps = &self.lesson.steps;
        let limit = if self.lesson.info.stage == Stage::Expert {
            0.13
        } else {
            0.17
        } / self.seconds_per_tick();
        let tick = steps[index].tick;
        let bound = |delta| limit.min(f64::from(delta) * 0.48);
        let early = index
            .checked_sub(1)
            .map_or(limit, |prev| bound(tick - steps[prev].tick));
        let late = steps
            .get(index + 1)
            .map_or(limit, |next| bound(next.tick - tick));
        (f64::from(tick) - early, f64::from(tick) + late)
    }

    fn expire(&mut self, position: f64) {
        while self.expected().is_some() && position > self.window(self.next).1 {
            self.pending.clear();
            self.next += 1;
        }
        self.finished = position >= f64::from(self.lesson.bars * BAR) && self.expected().is_none();
    }

    pub fn press(&mut self, key: u8, now: Instant) -> Feedback {
        if self.first_beat.is_none() || self.finished {
            return Feedback::Ignore;
        }
        if self.timed() {
            let position = self.position_timed(now);
            self.expire(position);
            if self.finished {
                return Feedback::Ignore;
            }
            if self.expected().is_none() || position < self.window(self.next).0 {
                if position < 0.0 {
                    return Feedback::Ignore;
                }
                self.extras += 1;
                return Feedback::EarlyOrLate;
            }
        }
        let step = self.expected().expect("an active step");
        if !step.pitches.iter().any(|pitch| pitch.midi == key) {
            self.extras += 1;
            return Feedback::Wrong;
        }
        let (tick, note_count) = (step.tick, step.pitches.len());
        self.pending.insert(key);
        if self.pending.len() == note_count {
            self.last_step = Some((tick, now));
            self.pending.clear();
            self.next += 1;
            self.hits += 1;
            if !self.timed() && self.expected().is_none() {
                self.finished = true;
            }
            Feedback::Matched
        } else {
            Feedback::Ignore
        }
    }

    pub fn release(&mut self, key: u8) {
        self.pending.remove(&key);
    }

    /// Returns a metronome click (true on the downbeat) at most once per beat.
    pub fn tick(&mut self, now: Instant) -> Option<bool> {
        if self.first_beat.is_none() || !self.timed() || self.finished {
            return None;
        }
        let position = self.position_timed(now);
        self.expire(position);
        let beat = ((position + 1e-6) / f64::from(BEAT)).floor() as i32;
        if self.finished || beat <= self.last_click {
            return None;
        }
        self.last_click = beat;
        Some(beat.rem_euclid(4) == 0)
    }

    pub fn summary(&self) -> Option<Summary> {
        self.finished.then(|| {
            let total = self.lesson.steps.len();
            // A missed chord is an incomplete onset; extra attacks lower the timed score.
            let score = if self.timed() {
                (100 * self.hits / (total + self.extras)) as u8
            } else {
                100
            };
            Summary {
                matched: self.hits,
                total,
                mistakes: self.extras,
                score,
                passed: score >= PASS_SCORE,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curriculum::{LESSON_COUNT, LESSONS_PER_WEEK};

    #[test]
    fn beginner_waits_and_does_not_penalize_a_correction() {
        let mut s = Session::new(Lesson::new(0));
        let start = Instant::now();
        assert_eq!(s.press(60, start), Feedback::Ignore);
        s.start(start);
        let much_later = start + Duration::from_secs(20);
        assert_eq!(s.tick(much_later), None);
        assert_eq!(s.processed(), 0);
        assert_eq!(s.press(61, much_later), Feedback::Wrong);
        while let Some(step) = s.expected() {
            let key = step.pitches[0].midi;
            assert_eq!(s.press(key, much_later), Feedback::Matched);
            s.release(key);
        }
        assert!(s.summary().unwrap().passed);
        assert_eq!(s.summary().unwrap().mistakes, 1);
    }

    #[test]
    fn a_chord_requires_overlapping_presses_and_new_attacks() {
        let mut s = Session::new(Lesson::new(5));
        let now = Instant::now();
        s.start(now);
        let step = s.expected().unwrap();
        let (a, b) = (step.pitches[0].midi, step.pitches[1].midi);
        assert_eq!(s.press(a, now), Feedback::Ignore);
        s.release(a);
        assert_eq!(s.press(b, now), Feedback::Ignore);
        assert_eq!(s.processed(), 0);
        assert_eq!(s.press(a, now), Feedback::Matched);
        assert_eq!(s.processed(), 1);
    }

    #[test]
    fn timed_session_counts_in_and_expires_late_notes() {
        let mut s = Session::new(Lesson::new(8 * LESSONS_PER_WEEK));
        let start = Instant::now();
        s.start(start);
        assert_eq!(s.phase(start), Phase::CountIn(4));
        assert_eq!(s.tick(start), Some(true));
        assert_eq!(s.tick(start), None);
        assert_eq!(s.press(60, start), Feedback::Ignore);
        let first = s.first_beat.unwrap();
        let late = first + Duration::from_millis(240);
        s.tick(late);
        assert_eq!(s.processed(), 1);
        assert_eq!(s.press(60, late), Feedback::EarlyOrLate);
        s.tick(first + Duration::from_secs(90));
        assert!(!s.summary().unwrap().passed);
        assert_eq!(s.summary().unwrap().matched, 0);
    }

    #[test]
    fn all_timed_scores_can_be_passed_at_their_notated_onsets() {
        let now = Instant::now();
        for i in 8 * LESSONS_PER_WEEK..LESSON_COUNT {
            let mut s = Session::new(Lesson::new(i));
            s.start(now);
            let first = s.first_beat.unwrap();
            while let Some(step) = s.expected() {
                let keys: Vec<_> = step.pitches.iter().map(|p| p.midi).collect();
                let time =
                    first + Duration::from_secs_f64(f64::from(step.tick) * s.seconds_per_tick());
                for key in &keys {
                    s.press(*key, time);
                }
                for key in keys {
                    s.release(key);
                }
            }
            s.tick(first + Duration::from_secs(120));
            assert_eq!(s.summary().unwrap().score, 100);
        }
    }
}
