use std::{
    cell::Cell,
    f32::consts::TAU,
    io::Cursor,
    sync::{Arc, mpsc},
    thread,
};

use cpal::{
    BufferSize, ErrorKind, FromSample, SampleFormat, SizedSample, SupportedBufferSize,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use rustysynth::{SoundFont, Synthesizer, SynthesizerSettings};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Instrument {
    #[default]
    Grand,
    Sine,
    Triangle,
    Square,
    Saw,
}

impl Instrument {
    pub const ALL: [Self; 5] = [
        Self::Grand,
        Self::Sine,
        Self::Triangle,
        Self::Square,
        Self::Saw,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Grand => "Grand piano",
            Self::Sine => "Sine wave",
            Self::Triangle => "Triangle wave",
            Self::Square => "Square wave",
            Self::Saw => "Sawtooth wave",
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Patch {
    pub instrument: Instrument,
    pub tone: u8,
    pub attack: u16,
    pub decay: u16,
    pub sustain: u8,
    pub release: u16,
}

impl Default for Patch {
    fn default() -> Self {
        Self {
            instrument: Instrument::Grand,
            tone: 100,
            attack: 12,
            decay: 180,
            sustain: 75,
            release: 230,
        }
    }
}

impl Patch {
    pub fn normalize(&mut self) {
        self.tone = self.tone.min(100);
        self.attack = self.attack.clamp(2, 350);
        self.decay = self.decay.clamp(5, 1500);
        self.sustain = self.sustain.min(100);
        self.release = self.release.clamp(30, 1500);
    }

    pub fn sustain_level(self) -> f64 {
        f64::from(self.sustain) / 100.0
    }
}

// Release drops to 0.1% of its starting level in the selected time.
pub fn release_level(fraction: f64) -> f64 {
    (-3.0 * std::f64::consts::LN_10 * fraction).exp()
}

#[derive(Clone, Copy)]
pub enum Play {
    On(u8, u8),
    Off(u8),
    Pedal(bool),
    AllOff,
    Click(bool),
    Volume(u8),
    Patch(Patch),
}

#[derive(Clone)]
pub struct Output {
    pub id: String,
    pub name: String,
}

#[derive(Default)]
pub struct Report {
    pub outputs: Vec<Output>,
    pub status: String,
    pub available: bool,
}

pub enum Update {
    Devices(Report),
    Error(String),
}
enum Request {
    Configure(u64, Option<String>),
    Play(Play),
}

/// The GTK thread never opens audio devices or renders sound itself.
pub struct Audio {
    send: mpsc::Sender<Request>,
    events: mpsc::Receiver<(u64, Update)>,
    revision: Cell<u64>,
}

impl Audio {
    pub fn new(volume: u8) -> Self {
        let (send, requests) = mpsc::channel();
        let (updates, events) = mpsc::channel();
        thread::Builder::new()
            .name("midilearn-audio".into())
            .spawn(move || run(requests, updates, volume))
            .expect("start audio worker");
        Self {
            send,
            events,
            revision: Cell::new(0),
        }
    }

    pub fn configure(&self, output: Option<String>) {
        let revision = self.revision.get() + 1;
        self.revision.set(revision);
        let _ = self.send.send(Request::Configure(revision, output));
    }

    pub fn send(&self, command: Play) {
        let _ = self.send.send(Request::Play(command));
    }

    pub fn drain(&self) -> impl Iterator<Item = Update> + '_ {
        self.events
            .try_iter()
            .filter_map(|(revision, event)| (revision == self.revision.get()).then_some(event))
    }
}

fn grand() -> Result<Arc<SoundFont>, String> {
    SoundFont::new(&mut Cursor::new(include_bytes!("../assets/GrandPiano.sf2")))
        .map(Arc::new)
        .map_err(|err| format!("Cannot load the grand piano: {err}"))
}

fn run(requests: mpsc::Receiver<Request>, updates: mpsc::Sender<(u64, Update)>, mut volume: u8) {
    let font = grand();
    let mut patch = Patch::default();
    let mut stream = None;
    while let Ok(request) = requests.recv() {
        match request {
            Request::Configure(revision, requested) => {
                drop(stream.take());
                let host = cpal::default_host();
                let devices = host
                    .output_devices()
                    .into_iter()
                    .flatten()
                    .filter_map(|device| {
                        let id = device.id().ok()?.to_string();
                        let name = device
                            .description()
                            .map_or_else(|_| id.clone(), |desc| desc.name().to_owned());
                        Some((Output { id, name }, device))
                    })
                    .collect::<Vec<_>>();
                let mut report = Report {
                    outputs: devices.iter().map(|(output, _)| output.clone()).collect(),
                    ..Report::default()
                };
                let preferred = requested
                    .as_ref()
                    .and_then(|id| devices.iter().find(|(out, _)| out.id == *id));
                let fallback = if preferred.is_none() {
                    host.default_output_device()
                } else {
                    None
                };
                let device = preferred.map(|(_, dev)| dev).or(fallback.as_ref());
                if let (Some(device), Ok(font)) = (device, &font) {
                    let (send, messages) = mpsc::channel();
                    let errors = updates.clone();
                    let on_error = move |err: cpal::Error| {
                        if !matches!(
                            err.kind(),
                            ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged
                        ) {
                            let _ = errors.send((
                                revision,
                                Update::Error(format!("Audio interrupted: {err}")),
                            ));
                        }
                    };
                    match open(device, font, volume, patch, messages, on_error) {
                        Ok(new_stream) => {
                            let name = device.description().map_or_else(
                                |_| "System default".into(),
                                |desc| desc.name().to_owned(),
                            );
                            report.status = if preferred.is_none() && requested.is_some() {
                                format!("Saved output not found; using {name}")
                            } else {
                                format!("Playing through {name}")
                            };
                            report.available = true;
                            stream = Some((new_stream, send));
                        }
                        Err(err) => report.status = format!("Could not open audio output: {err}"),
                    }
                } else if let Err(err) = &font {
                    report.status = err.clone();
                } else {
                    report.status =
                        "No audio output found. You can still practice without sound.".into();
                }
                let _ = updates.send((revision, Update::Devices(report)));
            }
            Request::Play(command) => {
                match command {
                    Play::Volume(value) => volume = value,
                    Play::Patch(value) => patch = value,
                    _ => (),
                }
                if let Some((_, sender)) = &stream {
                    let _ = sender.send(command);
                }
            }
        }
    }
}

fn open(
    device: &cpal::Device,
    font: &Arc<SoundFont>,
    volume: u8,
    patch: Patch,
    commands: mpsc::Receiver<Play>,
    on_error: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<cpal::Stream, String> {
    let supported = device
        .default_output_config()
        .map_err(|err| err.to_string())?;
    let mut config = supported.config();
    // Pulse defaults to a music-playback buffer; ask for ~20 ms total for live playing.
    let target = config.sample_rate / 100;
    config.buffer_size = BufferSize::Fixed(match supported.buffer_size() {
        SupportedBufferSize::Range { min, max } if min <= max => target.clamp(*min, *max),
        _ => target,
    });
    let engine = Engine::new(font, config.sample_rate, volume, patch)?;
    let stream = match supported.sample_format() {
        SampleFormat::I8 => build::<i8>(device, config, engine, commands, on_error),
        SampleFormat::I16 => build::<i16>(device, config, engine, commands, on_error),
        SampleFormat::I24 => build::<cpal::I24>(device, config, engine, commands, on_error),
        SampleFormat::I32 => build::<i32>(device, config, engine, commands, on_error),
        SampleFormat::I64 => build::<i64>(device, config, engine, commands, on_error),
        SampleFormat::U8 => build::<u8>(device, config, engine, commands, on_error),
        SampleFormat::U16 => build::<u16>(device, config, engine, commands, on_error),
        SampleFormat::U24 => build::<cpal::U24>(device, config, engine, commands, on_error),
        SampleFormat::U32 => build::<u32>(device, config, engine, commands, on_error),
        SampleFormat::U64 => build::<u64>(device, config, engine, commands, on_error),
        SampleFormat::F32 => build::<f32>(device, config, engine, commands, on_error),
        SampleFormat::F64 => build::<f64>(device, config, engine, commands, on_error),
        other => return Err(format!("Unsupported sample format {other:?}")),
    }
    .map_err(|err| err.to_string())?;
    stream.play().map_err(|err| err.to_string())?;
    Ok(stream)
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mut engine: Engine,
    commands: mpsc::Receiver<Play>,
    on_error: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<cpal::Stream, cpal::Error> {
    let channels = usize::from(config.channels);
    let mut left = [0.0; 256];
    let mut right = [0.0; 256];
    device.build_output_stream(
        config,
        move |samples: &mut [T], _| {
            for command in commands.try_iter() {
                engine.apply(command);
            }
            for chunk in samples.chunks_mut(channels * left.len()) {
                let l = &mut left[..chunk.len() / channels];
                let r = &mut right[..chunk.len() / channels];
                engine.render(l, r);
                for ((frame, &l), &r) in
                    chunk.chunks_exact_mut(channels).zip(l.iter()).zip(r.iter())
                {
                    for (i, sample) in frame.iter_mut().enumerate() {
                        let value = if channels == 1 {
                            (l + r) * 0.5
                        } else {
                            match i {
                                0 => l,
                                1 => r,
                                _ => 0.0,
                            }
                        };
                        *sample = T::from_sample(value);
                    }
                }
            }
        },
        on_error,
        None,
    )
}

#[derive(Clone, Copy, Default)]
struct Voice {
    key: u8,
    held: bool,
    sustained: bool,
    live: bool,
    phase: f32,
    step: f32,
    gain: f32,
    envelope: f64,
    peaked: bool,
}

#[derive(Default)]
struct Click {
    frames: usize,
    length: usize,
    phase: f32,
    step: f32,
}

struct Engine {
    piano: Synthesizer,
    voices: [Voice; 48],
    sample_rate: f32,
    patch: Patch,
    pedal: bool,
    volume: f32,
    gain: f32,
    filter: [f32; 2],
    click: Click,
}

impl Engine {
    fn new(font: &Arc<SoundFont>, rate: u32, volume: u8, patch: Patch) -> Result<Self, String> {
        let piano = Synthesizer::new(font, &SynthesizerSettings::new(rate as i32))
            .map_err(|err| err.to_string())?;
        let volume = f32::from(volume.min(100)) / 100.0;
        Ok(Self {
            piano,
            voices: [Voice::default(); 48],
            sample_rate: rate as f32,
            patch,
            pedal: false,
            volume,
            gain: volume,
            filter: [0.0; 2],
            click: Click::default(),
        })
    }

    fn silence(&mut self) {
        self.piano.reset();
        self.voices.fill(Voice::default());
        self.pedal = false;
        self.click = Click::default();
        self.filter = [0.0; 2];
    }

    fn apply(&mut self, message: Play) {
        match message {
            Play::AllOff => self.silence(),
            Play::Volume(value) => self.volume = f32::from(value.min(100)) / 100.0,
            Play::Patch(patch) => {
                if patch.instrument != self.patch.instrument {
                    self.silence();
                }
                self.patch = patch;
            }
            Play::Pedal(down) => {
                self.pedal = down;
                if !down {
                    for voice in &mut self.voices {
                        voice.sustained = false;
                    }
                }
                self.piano
                    .process_midi_message(0, 0xb0, 64, if down { 127 } else { 0 });
            }
            Play::On(key, velocity) if self.patch.instrument == Instrument::Grand => {
                self.piano.note_on(0, i32::from(key), i32::from(velocity));
            }
            Play::Off(key) if self.patch.instrument == Instrument::Grand => {
                self.piano.note_off(0, i32::from(key))
            }
            Play::On(key, velocity) => {
                let slot = self
                    .voices
                    .iter()
                    .position(|v| !v.live)
                    .or_else(|| self.voices.iter().position(|v| v.key == key && !v.held))
                    .unwrap_or_else(|| {
                        self.voices
                            .iter()
                            .enumerate()
                            .min_by(|a, b| a.1.envelope.total_cmp(&b.1.envelope))
                            .unwrap()
                            .0
                    });
                self.voices[slot] = Voice {
                    key,
                    held: true,
                    sustained: false,
                    live: true,
                    phase: 0.0,
                    step: (440.0 * 2.0_f32.powf((f32::from(key) - 69.0) / 12.0) / self.sample_rate)
                        .min(0.49),
                    gain: (f32::from(velocity) / 127.0).powf(1.4) * 0.18,
                    envelope: 0.0,
                    peaked: false,
                };
            }
            Play::Off(key) => {
                for voice in &mut self.voices {
                    if voice.key == key && voice.held {
                        voice.held = false;
                        voice.sustained = self.pedal;
                    }
                }
            }
            Play::Click(accent) => {
                let length = (self.sample_rate * 0.028) as usize;
                self.click = Click {
                    frames: length,
                    length,
                    phase: 0.0,
                    step: TAU * if accent { 1580.0 } else { 1060.0 } / self.sample_rate,
                };
            }
        }
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        if self.patch.instrument == Instrument::Grand {
            self.piano.render(left, right);
        } else {
            left.fill(0.0);
            let frames_per_ms = f64::from(self.sample_rate) / 1000.0;
            let sustain = self.patch.sustain_level();
            let rise = 1.0 / (frames_per_ms * f64::from(self.patch.attack));
            let fall = (1.0 - sustain) / (frames_per_ms * f64::from(self.patch.decay));
            let release = release_level(1.0 / (frames_per_ms * f64::from(self.patch.release)));
            for voice in self.voices.iter_mut().filter(|voice| voice.live) {
                let held = voice.held || voice.sustained;
                for sample in left.iter_mut() {
                    let p = voice.phase;
                    let wave = match self.patch.instrument {
                        Instrument::Grand => 0.0,
                        Instrument::Sine => (TAU * p).sin(),
                        Instrument::Triangle => 1.0 - (4.0 * p - 2.0).abs(),
                        Instrument::Square => {
                            (if p < 0.5 { 1.0 } else { -1.0 }) + blep(p, voice.step)
                                - blep((p + 0.5).fract(), voice.step)
                        }
                        Instrument::Saw => 2.0 * p - 1.0 - blep(p, voice.step),
                    };
                    voice.phase = (p + voice.step).fract();
                    voice.envelope = if !held {
                        voice.envelope * release
                    } else if !voice.peaked {
                        let level = (voice.envelope + rise).min(1.0);
                        voice.peaked = level == 1.0;
                        level
                    } else if voice.envelope < sustain {
                        // A higher sustain setting on a held note ramps in without a click.
                        (voice.envelope + rise).min(sustain)
                    } else {
                        (voice.envelope - fall).max(sustain)
                    };
                    *sample += wave * voice.gain * voice.envelope as f32;
                }
                if !held && voice.envelope < 0.0005 {
                    voice.live = false;
                }
            }
            right.copy_from_slice(left);
        }
        let cutoff = 240.0 * 66.0_f32.powf(f32::from(self.patch.tone) / 100.0);
        let filter = if self.patch.tone == 100 {
            1.0
        } else {
            1.0 - (-TAU * cutoff / self.sample_rate).exp()
        };
        for (l, r) in left.iter_mut().zip(right) {
            self.filter[0] += filter * (*l - self.filter[0]);
            self.filter[1] += filter * (*r - self.filter[1]);
            let click = if self.click.frames > 0 {
                let t = self.click.frames as f32 / self.click.length as f32;
                let sample = self.click.phase.sin() * t.powi(3) * 0.26;
                self.click.phase += self.click.step;
                self.click.frames -= 1;
                sample
            } else {
                0.0
            };
            self.gain += (self.volume - self.gain) * 0.004;
            *l = ((self.filter[0] + click) * self.gain).clamp(-1.0, 1.0);
            *r = ((self.filter[1] + click) * self.gain).clamp(-1.0, 1.0);
        }
    }
}

// Band-limit the discontinuities of the square and saw oscillators.
fn blep(phase: f32, step: f32) -> f32 {
    if phase < step {
        let t = phase / step;
        t + t - t * t - 1.0
    } else if phase > 1.0 - step {
        let t = (phase - 1.0) / step;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oscillator_envelope_attacks_decays_sustains_and_releases() {
        let patch = Patch {
            instrument: Instrument::Sine,
            attack: 10,
            decay: 20,
            sustain: 40,
            release: 100,
            ..Patch::default()
        };
        let font = grand().unwrap();
        let mut engine = Engine::new(&font, 48_000, 80, patch).unwrap();
        let mut level_after = |message: Option<Play>, frames: usize| {
            if let Some(message) = message {
                engine.apply(message);
            }
            engine.render(&mut vec![0.0; frames], &mut vec![0.0; frames]);
            engine.voices[0].envelope
        };
        assert!((level_after(Some(Play::On(60, 100)), 240) - 0.5).abs() < 0.001);
        assert!((level_after(None, 240) - 1.0).abs() < 0.001);
        assert!((level_after(None, 480) - 0.7).abs() < 0.001);
        assert!((level_after(None, 480) - 0.4).abs() < 0.001);
        level_after(Some(Play::Pedal(true)), 0);
        assert!((level_after(Some(Play::Off(60)), 4800) - 0.4).abs() < 0.001);
        assert!(
            (level_after(Some(Play::Pedal(false)), 2400) - 0.4 * release_level(0.5)).abs() < 0.001
        );
        level_after(None, 4800);
        assert!(!engine.voices[0].live);

        // Letting go during attack releases from the current level, not from the peak.
        engine.apply(Play::On(60, 100));
        engine.render(&mut [0.0; 240], &mut [0.0; 240]);
        engine.apply(Play::Off(60));
        engine.render(&mut [0.0; 480], &mut [0.0; 480]);
        assert!((engine.voices[0].envelope - 0.5 * release_level(0.1)).abs() < 0.001);
    }

    #[test]
    fn bundled_piano_and_oscillators_render_audible_finite_samples() {
        let font = grand().unwrap();
        let mut engine = Engine::new(&font, 48_000, 80, Patch::default()).unwrap();
        for instrument in Instrument::ALL {
            engine.apply(Play::Patch(Patch {
                instrument,
                ..Patch::default()
            }));
            engine.apply(Play::On(60, 100));
            let (mut left, mut right) = ([0.0; 4096], [0.0; 4096]);
            engine.render(&mut left, &mut right);
            assert!(left.iter().all(|value| value.is_finite()));
            assert!(
                left.iter().any(|value| value.abs() > 0.008),
                "silent {instrument:?}"
            );
            engine.apply(Play::AllOff);
            engine.render(&mut left, &mut right);
            assert!(left.iter().all(|value| value.abs() < 1e-6));
        }
    }
}
