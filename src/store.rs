use std::{collections::BTreeMap, fs, io, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::{
    audio::Patch,
    curriculum::{LESSON_COUNT, LESSONS_PER_WEEK, LessonInfo, Stage},
    midi::Choice,
    music::DisplayMode,
    session::PASS_SCORE,
};

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(untagged)]
enum Completion {
    Scored { accuracy: u8 },
    // Older saves assigned every completed Beginner exercise 100, even with mistakes.
    Legacy(u8),
}

#[derive(Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Progress(BTreeMap<usize, Completion>);

fn valid_score(index: usize, score: u8) -> bool {
    score <= 100 && (!LessonInfo::get(index).stage.timed() || score >= PASS_SCORE)
}

impl Progress {
    pub fn next(&self) -> Option<usize> {
        (0..LESSON_COUNT).find(|&i| !self.completed(i))
    }
    pub fn completed(&self, index: usize) -> bool {
        self.0.contains_key(&index)
    }
    pub fn score(&self, index: usize) -> Option<u8> {
        match *self.0.get(&index)? {
            Completion::Scored { accuracy } => Some(accuracy),
            Completion::Legacy(score) if LessonInfo::get(index).stage.timed() => Some(score),
            Completion::Legacy(_) => None,
        }
    }
    pub fn count(&self) -> usize {
        self.0.len()
    }

    pub fn week_count(&self, week: usize) -> usize {
        let start = week * LESSONS_PER_WEEK;
        self.0.range(start..start + LESSONS_PER_WEEK).count()
    }

    pub fn unlocked(&self, index: usize) -> bool {
        index < LESSON_COUNT && (self.completed(index) || self.next() == Some(index))
    }

    pub fn stage_unlocked(&self, stage: Stage) -> bool {
        self.unlocked(stage.weeks().start * LESSONS_PER_WEEK)
    }

    pub fn record(&mut self, index: usize, score: u8) -> bool {
        if !self.unlocked(index)
            || !valid_score(index, score)
            || self.score(index).is_some_and(|old| old >= score)
        {
            return false;
        }
        self.0.insert(index, Completion::Scored { accuracy: score });
        true
    }

    fn normalize(&mut self) {
        self.0.retain(|&index, result| {
            index < LESSON_COUNT
                && match result {
                    Completion::Scored { accuracy } => valid_score(index, *accuracy),
                    Completion::Legacy(score) => (PASS_SCORE..=100).contains(score),
                }
        });
        if let Some(next) = self.next() {
            self.0.retain(|&index, _| index < next);
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub progress: Progress,
    pub view: DisplayMode,
    pub input: Choice,
    pub output: Option<String>,
    pub volume: u8,
    pub synth: Patch,
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            progress: Progress::default(),
            view: DisplayMode::default(),
            input: Choice::default(),
            output: None,
            volume: 70,
            synth: Patch::default(),
        }
    }
}

pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new() -> Self {
        Self {
            path: gtk::glib::user_data_dir()
                .join("midilearn")
                .join("practice-v1.json"),
        }
    }

    pub fn load(&self) -> io::Result<Saved> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Saved::default()),
            Err(err) => return Err(err),
        };
        let mut state: Saved = serde_json::from_slice(&bytes)?;
        state.progress.normalize();
        state.volume = state.volume.min(100);
        state.synth.normalize();
        Ok(state)
    }

    pub fn save(&self, state: &Saved) -> io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let staging = self.path.with_extension("tmp");
        fs::write(&staging, serde_json::to_vec_pretty(state)?)?;
        fs::rename(staging, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlocks_stages_in_order_and_keeps_the_best_score() {
        let mut progress = Progress::default();
        assert!(progress.unlocked(0));
        assert!(!progress.unlocked(1));
        assert!(!progress.record(0, 101));
        assert!(!progress.record(1, 100));
        for i in 0..LESSON_COUNT {
            assert!(progress.unlocked(i));
            if i + 1 < LESSON_COUNT {
                assert!(!progress.unlocked(i + 1));
            }
            if LessonInfo::get(i).stage.timed() {
                assert!(!progress.record(i, 79));
                assert!(progress.record(i, 81));
            } else {
                assert!(progress.record(i, 79));
            }
        }
        assert_eq!(progress.next(), None);
        assert!(progress.unlocked(0));
        assert!(progress.record(0, 100));
        assert!(!progress.record(0, 90));
        assert_eq!(progress.score(0), Some(100));
    }

    #[test]
    fn progress_and_preferences_round_trip() {
        let dir = std::env::temp_dir().join(format!("midilearn-test-{}", std::process::id()));
        let store = Store {
            path: dir.join("practice-v1.json"),
        };
        let mut data = Saved {
            view: DisplayMode::Sheet,
            output: Some("test-output".into()),
            ..Saved::default()
        };
        data.synth.decay = 420;
        data.synth.sustain = 55;
        assert!(data.progress.record(0, 72));
        store.save(&data).unwrap();
        let read = store.load().unwrap();
        assert_eq!(read.view, DisplayMode::Sheet);
        assert_eq!(read.output.as_deref(), Some("test-output"));
        assert_eq!(read.synth.decay, 420);
        assert_eq!(read.synth.sustain, 55);
        assert_eq!(read.progress.next(), Some(1));
        assert_eq!(read.progress.score(0), Some(72));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn legacy_synth_settings_get_envelope_defaults() {
        let saved: Saved = serde_json::from_str(
            r#"{"synth":{"instrument":"Sine","tone":80,"attack":20,"release":200}}"#,
        )
        .unwrap();
        assert_eq!(saved.synth.attack, 20);
        assert_eq!(saved.synth.release, 200);
        assert_eq!(saved.synth.decay, Patch::default().decay);
        assert_eq!(saved.synth.sustain, Patch::default().sustain);

        let mut patch = Patch {
            decay: 0,
            sustain: 120,
            ..Patch::default()
        };
        patch.normalize();
        assert_eq!(patch.decay, 5);
        assert_eq!(patch.sustain, 100);
    }

    #[test]
    fn legacy_completions_keep_unlocks_without_claiming_perfect_beginner_accuracy() {
        let timed = 8 * LESSONS_PER_WEEK;
        let json = serde_json::to_string(
            &(0..=timed)
                .map(|i| (i, if i == timed { 86 } else { 100 }))
                .collect::<BTreeMap<_, _>>(),
        )
        .unwrap();
        let mut progress: Progress = serde_json::from_str(&json).unwrap();
        progress.normalize();
        assert_eq!(progress.next(), Some(timed + 1));
        assert_eq!(progress.score(timed), Some(86));
        assert!(progress.completed(0));
        assert_eq!(progress.score(0), None);
        assert!(progress.record(0, 67));
        assert_eq!(progress.score(0), Some(67));
    }
}
