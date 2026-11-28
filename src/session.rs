use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

use crate::{
    curriculum::{Lesson, Stage, Step},
    music::{BAR, BEAT},
};

pub const PASS_SCORE: u8 = 80;
pub const FEEDBACK_DURATION: Duration = Duration::from_millis(650);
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

#[derive(Clone, Copy, Debug)]
pub struct WrongNote {
    pub key: u8,
    pub position: f64,
    at: Instant,
}

impl WrongNote {
    pub fn remaining(self, now: Instant) -> Duration {
        FEEDBACK_DURATION.saturating_sub(now.saturating_duration_since(self.at))
    }
}

pub struct Session {
    pub lesson: Lesson,
    first_beat: Option<Instant>,
    next: usize,
    hits: usize,
    extras: usize,
    wrong_notes: Vec<WrongNote>,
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
            wrong_notes: Vec::new(),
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
        self.wrong_notes.clear();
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

    pub fn wrong_notes(&self, now: Instant) -> impl Iterator<Item = &WrongNote> {
        self.wrong_notes
            .iter()
            .filter(move |note| !note.remaining(now).is_zero())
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
        let position = self.timed().then(|| self.position_timed(now));
        if let Some(position) = position {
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
            let position = position.unwrap_or(f64::from(step.tick)).max(0.0);
            self.extras += 1;
            self.wrong_notes
                .retain(|note| note.key != key && !note.remaining(now).is_zero());
            self.wrong_notes.push(WrongNote {
                key,
                position,
                at: now,
            });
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
            // A missed chord is an incomplete onset; extra attacks lower accuracy at any pace.
            let score = (100 * self.hits / (total + self.extras)) as u8;
            Summary {
                matched: self.hits,
                total,
                mistakes: self.extras,
                score,
                passed: !self.timed() || score >= PASS_SCORE,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curriculum::{LESSON_COUNT, LESSONS_PER_WEEK};

    #[test]
    fn beginner_mistakes_lower_accuracy_without_blocking_completion() {
        let mut s = Session::new(Lesson::new(0));
        let start = Instant::now();
        assert_eq!(s.press(61, start), Feedback::Ignore);
        for mistakes in [4, 0] {
            s.start(start);
            let much_later = start + Duration::from_secs(20);
            assert_eq!(s.tick(much_later), None);
            for _ in 0..mistakes {
                assert_eq!(s.press(61, much_later), Feedback::Wrong);
                s.release(61);
            }
            assert_eq!(s.processed(), 0);
            assert!(s.summary().is_none());
            while let Some(step) = s.expected() {
                let key = step.pitches[0].midi;
                assert_eq!(s.press(key, much_later), Feedback::Matched);
                s.release(key);
            }
            let result = s.summary().unwrap();
            assert_eq!(result.mistakes, mistakes);
            assert_eq!(result.score, if mistakes == 0 { 100 } else { 66 });
            assert!(result.passed);
        }
    }

    #[test]
    fn wrong_note_markers_keep_their_pitch_and_position_until_they_expire() {
        let mut s = Session::new(Lesson::new(0));
        let now = Instant::now();
        assert_eq!(s.press(61, now), Feedback::Ignore);
        assert_eq!(s.wrong_notes(now).count(), 0);
        s.start(now);
        assert_eq!(s.press(60, now), Feedback::Matched);
        let tick = f64::from(s.expected().unwrap().tick);
        assert_eq!(s.press(61, now), Feedback::Wrong);
        assert_eq!(s.press(65, now), Feedback::Wrong);
        s.release(61);
        s.release(65);
        assert_eq!(s.press(62, now), Feedback::Matched);
        assert_eq!(
            s.wrong_notes(now)
                .map(|note| (note.key, note.position))
                .collect::<Vec<_>>(),
            vec![(61, tick), (65, tick)]
        );
        assert_eq!(s.wrong_notes(now + FEEDBACK_DURATION).count(), 0);
        s.reset();
        assert_eq!(s.wrong_notes(now).count(), 0);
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
        assert_eq!(s.wrong_notes(late).count(), 0);
        s.tick(first + Duration::from_secs(90));
        assert!(!s.summary().unwrap().passed);
        assert_eq!(s.summary().unwrap().matched, 0);
    }

    #[test]
    fn timed_score_counts_wrong_pitches_and_mistimed_attacks() {
        let mut s = Session::new(Lesson::new(8 * LESSONS_PER_WEEK));
        s.start(Instant::now());
        let first = s.first_beat.unwrap();
        assert_eq!(s.press(61, first), Feedback::Wrong);
        assert_eq!(s.wrong_notes(first).next().unwrap().key, 61);
        assert_eq!(s.press(60, first), Feedback::Matched);
        s.release(60);
        assert_eq!(s.press(60, first), Feedback::EarlyOrLate);
        while let Some(step) = s.expected() {
            let key = step.pitches[0].midi;
            let at = first + Duration::from_secs_f64(f64::from(step.tick) * s.seconds_per_tick());
            assert_eq!(s.press(key, at), Feedback::Matched);
            s.release(key);
        }
        s.tick(first + Duration::from_secs(90));
        let result = s.summary().unwrap();
        assert_eq!(result.matched, result.total);
        assert_eq!(result.mistakes, 2);
        assert_eq!(
            usize::from(result.score),
            100 * result.total / (result.total + 2)
        );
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
