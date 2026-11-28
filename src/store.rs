use std::{collections::BTreeMap, fs, io, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::{
    audio::Patch,
    curriculum::{LESSON_COUNT, LESSONS_PER_WEEK, Stage},
    midi::Choice,
    music::DisplayMode,
    session::PASS_SCORE,
};

#[derive(Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Progress(BTreeMap<usize, u8>);

impl Progress {
    pub fn next(&self) -> Option<usize> {
        (0..LESSON_COUNT).find(|i| !self.0.contains_key(i))
    }
    pub fn score(&self, index: usize) -> Option<u8> {
        self.0.get(&index).copied()
    }
    pub fn count(&self) -> usize {
        self.0.len()
    }

    pub fn week_count(&self, week: usize) -> usize {
        let start = week * LESSONS_PER_WEEK;
        self.0.range(start..start + LESSONS_PER_WEEK).count()
    }

    pub fn unlocked(&self, index: usize) -> bool {
        index < LESSON_COUNT && (self.0.contains_key(&index) || self.next() == Some(index))
    }

    pub fn stage_unlocked(&self, stage: Stage) -> bool {
        self.unlocked(stage.weeks().start * LESSONS_PER_WEEK)
    }

    pub fn record(&mut self, index: usize, score: u8) -> bool {
        if !(PASS_SCORE..=100).contains(&score)
            || !self.unlocked(index)
            || self.score(index).is_some_and(|old| old >= score)
        {
            return false;
        }
        self.0.insert(index, score);
        true
    }

    fn normalize(&mut self) {
        self.0
            .retain(|&index, score| index < LESSON_COUNT && (PASS_SCORE..=100).contains(score));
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
        assert!(!progress.record(0, 79));
        assert!(!progress.record(1, 100));
        for i in 0..LESSON_COUNT {
            assert!(progress.unlocked(i));
            if i + 1 < LESSON_COUNT {
                assert!(!progress.unlocked(i + 1));
            }
            assert!(progress.record(i, 81));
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
        data.progress.record(0, 100);
        store.save(&data).unwrap();
        let read = store.load().unwrap();
        assert_eq!(read.view, DisplayMode::Sheet);
        assert_eq!(read.output.as_deref(), Some("test-output"));
        assert_eq!(read.progress.next(), Some(1));
        fs::remove_dir_all(dir).unwrap();
    }
}
