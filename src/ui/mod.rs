mod free;
mod learn;
mod player;
mod preferences;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

use gtk::{gdk, gio, glib, prelude::*};

use crate::{
    audio::{self, Audio, Patch, Play},
    curriculum::{LESSONS_PER_WEEK, Lesson, Stage},
    draw,
    midi::{self, Keys, Midi, Source},
    music::{DisplayMode, Keyboard},
    session::{Feedback, Phase, Session},
    store::{Saved, Store},
};

pub const APP_ID: &str = "org.midilearn.MidiLearn";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Learn,
    Practice,
    Free,
}

struct State {
    saved: Saved,
    page: Page,
    stage: Stage,
    session: Option<Session>,
    practice_keys: Keyboard,
    session_saved: bool,
    keys: Keys,
    octave: i8,
    last_note: Option<(u8, u8)>,
    feedback: Option<(Feedback, Instant)>,
    dirty: Option<Instant>,
}

impl State {
    fn keyboard(&self) -> Keyboard {
        if self.page == Page::Practice {
            self.practice_keys
        } else {
            Keyboard::free(self.octave)
        }
    }

    fn record_result(&mut self, now: Instant) -> bool {
        if self.session_saved {
            return false;
        }
        let Some(session) = &self.session else {
            return false;
        };
        let Some(summary) = session.summary() else {
            return false;
        };
        self.session_saved = true;
        if summary.passed
            && self
                .saved
                .progress
                .record(session.lesson.info.index, summary.score)
        {
            self.dirty = Some(now);
            true
        } else {
            false
        }
    }
}

struct Ui {
    window: gtk::ApplicationWindow,
    stack: gtk::Stack,
    learn_button: gtk::Button,
    free_button: gtk::Button,
    device_button: gtk::Button,
    settings_button: gtk::Button,
    notice: gtk::Label,
    learn: learn::Learn,
    player: player::Player,
    free: free::Free,
    preferences: RefCell<Option<Rc<preferences::Preferences>>>,
    state: RefCell<State>,
    midi: RefCell<Midi>,
    next_scan: Cell<Instant>,
    audio: Audio,
    outputs: RefCell<audio::Report>,
    store: Store,
    timer: RefCell<Option<glib::SourceId>>,
}

pub fn activate(app: &gtk::Application) {
    if let Some(window) = app.active_window() {
        window.present();
        return;
    }
    let css = gtk::CssProvider::new();
    css.load_from_data(include_str!("style.css"));
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
    Ui::new(app).window.present();
}

impl Ui {
    fn new(app: &gtk::Application) -> Rc<Self> {
        let store = Store::new();
        let (saved, load_problem) = match store.load() {
            Ok(saved) => (saved, None),
            Err(err) => (
                Saved::default(),
                Some(format!("Saved practice data could not be read: {err}")),
            ),
        };
        let stage = saved.progress.next().map_or(Stage::Expert, |index| {
            Stage::for_week(index / LESSONS_PER_WEEK)
        });
        let audio = Audio::new(saved.volume);
        audio.configure(saved.output.clone());
        let free = free::Free::new(saved.synth);
        let player = player::Player::new(saved.view);
        let learn = learn::Learn::new();

        let window = gtk::ApplicationWindow::builder()
            .application(app)
            .title("MidiLearn")
            .default_width(1000)
            .default_height(740)
            .build();
        window.set_icon_name(Some(APP_ID));
        window.add_css_class("midilearn");

        let header = gtk::HeaderBar::new();
        header.add_css_class("app-header");
        let brand = gtk::Box::new(gtk::Orientation::Horizontal, 9);
        let mark = label("♫", "brand-mark");
        mark.set_xalign(0.5);
        mark.set_valign(gtk::Align::Center);
        brand.append(&mark);
        brand.append(&label("MidiLearn", "wordmark"));
        header.pack_start(&brand);
        let navigation = gtk::Box::new(gtk::Orientation::Horizontal, 3);
        navigation.add_css_class("segmented");
        let learn_button = button("Learn", "segment");
        let free_button = button("Free Play", "segment");
        navigation.append(&learn_button);
        navigation.append(&free_button);
        header.set_title_widget(Some(&navigation));
        let device_button = button("MIDI", "device-pill");
        let settings_button = gtk::Button::from_icon_name("emblem-system-symbolic");
        settings_button.add_css_class("icon-button");
        settings_button.set_tooltip_text(Some("Settings"));
        settings_button.update_property(&[gtk::accessible::Property::Label("Settings")]);
        header.pack_end(&settings_button);
        header.pack_end(&device_button);
        window.set_titlebar(Some(&header));

        let stack = gtk::Stack::builder()
            .vexpand(true)
            .hexpand(true)
            .vhomogeneous(false)
            .hhomogeneous(false)
            .transition_type(gtk::StackTransitionType::Crossfade)
            .transition_duration(140)
            .build();
        stack.add_named(&learn.root, Some("learn"));
        stack.add_named(&player.root, Some("practice"));
        stack.add_named(&free.root, Some("free"));
        let notice = label("", "notice");
        notice.set_halign(gtk::Align::Fill);
        notice.set_visible(false);
        let root = column(0);
        root.append(&stack);
        root.append(&notice);
        window.set_child(Some(&root));

        let ui = Rc::new(Self {
            window,
            stack,
            learn_button,
            free_button,
            device_button,
            settings_button,
            notice,
            learn,
            player,
            free,
            preferences: RefCell::new(None),
            state: RefCell::new(State {
                saved,
                page: Page::Learn,
                stage,
                session: None,
                practice_keys: Keyboard::free(0),
                session_saved: false,
                keys: Keys::default(),
                octave: 0,
                last_note: None,
                feedback: None,
                dirty: None,
            }),
            midi: RefCell::new(Midi::default()),
            next_scan: Cell::new(Instant::now()),
            audio,
            outputs: RefCell::new(audio::Report {
                status: "Opening audio…".into(),
                ..audio::Report::default()
            }),
            store,
            timer: RefCell::new(None),
        });
        ui.wire();
        ui.refresh_midi();
        ui.learn.populate(&ui);
        ui.navigate();
        if let Some(error) = load_problem {
            ui.show_notice(&error);
        }

        let owner = ui.clone();
        let timer = glib::timeout_add_local(Duration::from_millis(12), move || {
            owner.tick();
            glib::ControlFlow::Continue
        });
        ui.timer.replace(Some(timer));
        ui
    }

    fn wire(self: &Rc<Self>) {
        self.click(&self.learn_button, |ui| ui.show_learn());
        self.click(&self.free_button, |ui| ui.show_free());
        self.click(&self.device_button, |ui| ui.show_preferences());
        self.click(&self.settings_button, |ui| ui.show_preferences());
        self.player.wire(self);
        self.free.wire(self);
        self.wire_piano(&self.player.keyboard);
        self.wire_piano(&self.free.keyboard);

        let action = gio::SimpleAction::new("preferences", None);
        let weak = Rc::downgrade(self);
        action.connect_activate(move |_, _| {
            if let Some(ui) = weak.upgrade() {
                ui.show_preferences();
            }
        });
        self.window.add_action(&action);
        if let Some(app) = self.window.application() {
            app.set_accels_for_action("win.preferences", &["<Primary>comma"]);
        }

        let controller = gtk::EventControllerKey::new();
        controller.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(self);
        controller.connect_key_pressed(move |_, key, _, modifiers| {
            let Some(ui) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if modifiers.intersects(
                gdk::ModifierType::CONTROL_MASK
                    | gdk::ModifierType::ALT_MASK
                    | gdk::ModifierType::SUPER_MASK,
            ) {
                return glib::Propagation::Proceed;
            }
            let page = ui.state.borrow().page;
            if page == Page::Learn || ui.preferences.borrow().is_some() {
                return glib::Propagation::Proceed;
            }
            if key == gdk::Key::Escape && page == Page::Practice {
                ui.show_learn();
                return glib::Propagation::Stop;
            }
            let Some(ch) = key.to_unicode().map(|c| c.to_ascii_lowercase()) else {
                return glib::Propagation::Proceed;
            };
            let pitch = ui.state.borrow().keyboard().note_for_char(ch);
            if let Some(note) = pitch {
                ui.press(Source::Computer(ch), note, 84, Instant::now());
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        let weak = Rc::downgrade(self);
        controller.connect_key_released(move |_, key, _, _| {
            if let (Some(ui), Some(ch)) = (weak.upgrade(), key.to_unicode()) {
                ui.release(Source::Computer(ch.to_ascii_lowercase()));
            }
        });
        self.window.add_controller(controller);

        let weak = Rc::downgrade(self);
        self.window.connect_is_active_notify(move |window| {
            if !window.is_active()
                && let Some(ui) = weak.upgrade()
            {
                ui.release_where(|source| !matches!(source, Source::Midi(..)));
            }
        });
        let weak = Rc::downgrade(self);
        self.window.connect_close_request(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.silence();
                ui.persist();
                if let Some(timer) = ui.timer.borrow_mut().take() {
                    timer.remove();
                }
            }
            glib::Propagation::Proceed
        });
    }

    fn wire_piano(self: &Rc<Self>, keyboard: &gtk::DrawingArea) {
        keyboard.update_property(&[gtk::accessible::Property::Label(
            "Piano keyboard. Play with MIDI, the printed computer keys, or a pointer.",
        )]);
        let gesture = gtk::GestureClick::new();
        gesture.set_button(1);
        let weak = Rc::downgrade(self);
        gesture.connect_pressed(move |gesture, _, x, y| {
            let (Some(ui), Some(widget)) = (weak.upgrade(), gesture.widget()) else {
                return;
            };
            let board = ui.state.borrow().keyboard();
            let layout = draw::Layout::new(board, f64::from(widget.width()));
            ui.release(Source::Pointer);
            if let Some(pitch) = layout.hit(x, y, f64::from(widget.height())) {
                ui.press(Source::Pointer, pitch, 88, Instant::now());
            }
        });
        let weak = Rc::downgrade(self);
        gesture.connect_released(move |_, _, _, _| {
            if let Some(ui) = weak.upgrade() {
                ui.release(Source::Pointer);
            }
        });
        let weak = Rc::downgrade(self);
        gesture.connect_cancel(move |_, _| {
            if let Some(ui) = weak.upgrade() {
                ui.release(Source::Pointer);
            }
        });
        keyboard.add_controller(gesture);
    }

    fn click(self: &Rc<Self>, button: &gtk::Button, do_it: impl Fn(&Rc<Self>) + 'static) {
        let weak = Rc::downgrade(self);
        button.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                do_it(&ui);
            }
        });
    }

    fn show_notice(&self, message: &str) {
        self.notice.set_label(message);
        self.notice.set_visible(!message.is_empty());
    }

    fn navigate(&self) {
        let page = self.state.borrow().page;
        self.learn_button.set_css_classes(&[
            "segment",
            if page == Page::Free {
                "segment-off"
            } else {
                "selected"
            },
        ]);
        self.free_button.set_css_classes(&[
            "segment",
            if page == Page::Free {
                "selected"
            } else {
                "segment-off"
            },
        ]);
        self.stack.set_visible_child_name(match page {
            Page::Learn => "learn",
            Page::Practice => "practice",
            Page::Free => "free",
        });
    }

    fn show_learn(self: &Rc<Self>) {
        if self.state.borrow().page == Page::Learn {
            return;
        }
        self.silence();
        {
            let mut state = self.state.borrow_mut();
            state.page = Page::Learn;
            state.session = None;
        }
        self.audio.send(Play::Patch(Patch::default()));
        self.learn.populate(self);
        self.navigate();
    }

    fn show_free(&self) {
        if self.state.borrow().page == Page::Free {
            return;
        }
        self.silence();
        let patch = {
            let mut state = self.state.borrow_mut();
            state.page = Page::Free;
            state.session = None;
            state.last_note = None;
            state.saved.synth
        };
        self.audio.send(Play::Patch(patch));
        self.navigate();
        self.paint_input();
    }

    fn open_lesson(&self, index: usize) {
        if !self.state.borrow().saved.progress.unlocked(index) {
            return;
        }
        let lesson = Lesson::new(index);
        self.silence();
        self.audio.send(Play::Patch(Patch::default()));
        {
            let mut state = self.state.borrow_mut();
            state.page = Page::Practice;
            state.stage = lesson.info.stage;
            state.practice_keys = Keyboard::practice(&lesson.events);
            self.player.open(lesson.info, state.saved.view);
            state.session = Some(Session::new(lesson));
            state.session_saved = false;
        }
        self.navigate();
        self.paint_input();
        self.player.start.grab_focus();
    }

    fn start_or_stop(&self) {
        let now = Instant::now();
        self.silence();
        let mut state = self.state.borrow_mut();
        let Some(session) = state.session.as_mut() else {
            return;
        };
        if matches!(session.phase(now), Phase::Playing | Phase::CountIn(_)) {
            session.reset();
        } else {
            session.start(now);
        }
        state.session_saved = false;
        drop(state);
        self.paint_input();
    }

    fn set_view(&self, view: DisplayMode) {
        let mut state = self.state.borrow_mut();
        state.saved.view = view;
        state.dirty = Some(Instant::now());
        drop(state);
        self.player.set_view(view);
        self.paint_input();
    }

    fn show_preferences(self: &Rc<Self>) {
        if let Some(preferences) = self.preferences.borrow().as_ref() {
            preferences.window.present();
            return;
        }
        // A running timed exercise cannot continue behind a modal device picker.
        let stop = self.state.borrow().session.as_ref().is_some_and(|session| {
            session.timed()
                && matches!(
                    session.phase(Instant::now()),
                    Phase::Playing | Phase::CountIn(_)
                )
        });
        if stop {
            self.start_or_stop();
        }
        self.release_where(|source| !matches!(source, Source::Midi(..)));
        let preferences = preferences::Preferences::new(self);
        self.preferences.replace(Some(preferences.clone()));
        preferences.window.present();
    }

    fn refresh_midi(&self) {
        self.next_scan.set(Instant::now() + Duration::from_secs(2));
        let (changed, diff, connected, status) = {
            let state = self.state.borrow();
            let mut midi = self.midi.borrow_mut();
            let (previous_ports, previous_status) = (midi.ports.clone(), midi.status.clone());
            let changed = midi.refresh(&state.saved.input);
            (
                changed,
                midi.ports != previous_ports || midi.status != previous_status,
                midi.connected(),
                midi.status.clone(),
            )
        };
        if changed {
            self.release_where(|source| matches!(source, Source::Midi(..)));
            for ch in 0..16 {
                self.pedal(ch, false);
            }
        }
        if diff {
            self.device_button.set_label(if connected {
                "•  MIDI connected"
            } else {
                "MIDI setup"
            });
            if connected {
                self.device_button.add_css_class("connected");
            } else {
                self.device_button.remove_css_class("connected");
            }
            self.device_button.set_tooltip_text(Some(&status));
            if let Some(prefs) = self.preferences.borrow().as_ref() {
                prefs.update_midi(self);
            }
        }
    }

    fn set_input(&self, input: midi::Choice) {
        {
            let mut state = self.state.borrow_mut();
            if state.saved.input == input {
                return;
            }
            state.saved.input = input;
            state.dirty = Some(Instant::now());
        }
        self.refresh_midi();
    }

    fn set_output(&self, output: Option<String>) {
        {
            let mut state = self.state.borrow_mut();
            if state.saved.output == output {
                return;
            }
            state.saved.output = output;
            state.dirty = Some(Instant::now());
        }
        self.refresh_audio();
    }

    fn refresh_audio(&self) {
        self.silence();
        self.audio
            .configure(self.state.borrow().saved.output.clone());
        {
            let mut report = self.outputs.borrow_mut();
            report.status = "Opening audio…".into();
            report.available = false;
            if let Some(prefs) = self.preferences.borrow().as_ref() {
                prefs.show_audio_status(&report);
            }
        }
    }

    fn set_volume(&self, value: u8) {
        let mut state = self.state.borrow_mut();
        state.saved.volume = value;
        state.dirty = Some(Instant::now());
        self.audio.send(Play::Volume(value));
    }

    fn press(&self, source: Source, pitch: u8, velocity: u8, at: Instant) {
        let in_settings = self.preferences.borrow().is_some();
        let mut state = self.state.borrow_mut();
        if state.page == Page::Learn && !in_settings {
            return;
        }
        if state.keys.press(source, pitch) {
            self.audio.send(Play::On(pitch, velocity));
            state.last_note = Some((pitch, velocity));
            if !in_settings && let Some(session) = &mut state.session {
                match session.press(pitch, at) {
                    Feedback::Ignore => (),
                    Feedback::Matched => state.feedback = None,
                    feedback => state.feedback = Some((feedback, at)),
                }
            }
            let completed = state.record_result(at);
            drop(state);
            self.redraw_keyboards();
            if completed {
                self.persist();
            }
        }
    }

    fn release_keys(&self, pitches: Vec<u8>) {
        if pitches.is_empty() {
            return;
        }
        let mut state = self.state.borrow_mut();
        for pitch in pitches {
            self.audio.send(Play::Off(pitch));
            if let Some(session) = &mut state.session {
                session.release(pitch);
            }
        }
        self.redraw_keyboards();
    }

    fn release(&self, source: Source) {
        let pitch = self.state.borrow_mut().keys.release(source);
        if let Some(pitch) = pitch {
            self.release_keys(vec![pitch]);
        }
    }

    fn release_where(&self, matches: impl Fn(Source) -> bool) {
        let pitches = self.state.borrow_mut().keys.release_where(matches);
        self.release_keys(pitches);
    }

    fn pedal(&self, channel: u8, down: bool) {
        if let Some(value) = self.state.borrow_mut().keys.set_pedal(channel, down) {
            self.audio.send(Play::Pedal(value));
        }
    }

    fn silence(&self) {
        self.release_where(|_| true);
        let mut state = self.state.borrow_mut();
        state.keys = Keys::default();
        state.feedback = None;
        self.audio.send(Play::AllOff);
    }

    fn midi_message(&self, at: Instant, message: midi::Message) {
        match message {
            midi::Message::On {
                channel,
                key,
                velocity,
            } => self.press(Source::Midi(channel, key), key, velocity, at),
            midi::Message::Off { channel, key } => self.release(Source::Midi(channel, key)),
            midi::Message::Sustain { channel, down } => self.pedal(channel, down),
            midi::Message::Clear { channel } => {
                self.release_where(|source| matches!(source, Source::Midi(ch, _) if ch == channel));
                self.pedal(channel, false);
            }
        }
    }

    fn redraw_keyboards(&self) {
        self.player.keyboard.queue_draw();
        self.free.keyboard.queue_draw();
    }

    fn paint_input(&self) {
        let state = self.state.borrow();
        match state.page {
            Page::Learn => (),
            Page::Practice => self.player.update(&state),
            Page::Free => self.free.update(&state, self.outputs.borrow().available),
        }
    }

    fn persist(&self) {
        let mut state = self.state.borrow_mut();
        if state.dirty.take().is_none() {
            return;
        }
        match self.store.save(&state.saved) {
            Ok(()) => self.show_notice(""),
            Err(err) => {
                // Keep the in-memory progress and try again during the next change or on close.
                self.show_notice(&format!("Could not save practice data: {err}"));
                state.dirty = Some(Instant::now() + Duration::from_secs(15));
            }
        }
    }

    fn tick(&self) {
        let mut audio_changed = false;
        for update in self.audio.drain() {
            audio_changed = true;
            match update {
                audio::Update::Devices(report) => {
                    self.outputs.replace(report);
                }
                audio::Update::Error(status) => {
                    let mut report = self.outputs.borrow_mut();
                    report.status = status;
                    report.available = false;
                }
            }
        }
        if audio_changed && let Some(prefs) = self.preferences.borrow().as_ref() {
            prefs.update_audio(self);
        }
        for (at, message) in self.midi.borrow().drain() {
            self.midi_message(at, message);
        }
        let now = Instant::now();
        let changed = {
            let mut state = self.state.borrow_mut();
            if let Some(session) = state.session.as_mut()
                && let Some(accent) = session.tick(now)
            {
                self.audio.send(Play::Click(accent));
            }
            state.record_result(now)
        };
        if now >= self.next_scan.get() {
            self.refresh_midi();
        }
        if changed
            || self
                .state
                .borrow()
                .dirty
                .is_some_and(|at| now.saturating_duration_since(at) >= Duration::from_millis(450))
        {
            self.persist();
        }
        self.paint_input();
    }
}

fn column(spacing: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, spacing)
}
fn row(spacing: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Horizontal, spacing)
}

fn label(text: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    if !class.is_empty() {
        label.add_css_class(class);
    }
    label
}

fn wrapping(text: &str, class: &str) -> gtk::Label {
    let label = label(text, class);
    label.set_wrap(true);
    label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    label
}

fn button(text: &str, class: &str) -> gtk::Button {
    let button = gtk::Button::with_label(text);
    if !class.is_empty() {
        button.add_css_class(class);
    }
    button
}

fn margin(widget: &impl IsA<gtk::Widget>, vertical: i32, horizontal: i32) {
    widget.set_margin_top(vertical);
    widget.set_margin_bottom(vertical);
    widget.set_margin_start(horizontal);
    widget.set_margin_end(horizontal);
}

fn set_label(label: &gtk::Label, text: &str) {
    if label.label() != text {
        label.set_label(text);
    }
}
