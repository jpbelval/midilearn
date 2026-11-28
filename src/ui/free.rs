use std::rc::Rc;

use gtk::prelude::*;

use super::{State, Ui, button, column, label, margin, row, set_label, wrapping};
use crate::{
    audio::{Instrument, Patch, Play},
    draw,
    music::midi_name,
};

pub struct Free {
    pub root: gtk::Box,
    pub keyboard: gtk::DrawingArea,
    instrument: gtk::DropDown,
    tone: gtk::Scale,
    attack: gtk::Scale,
    decay: gtk::Scale,
    sustain: gtk::Scale,
    release: gtk::Scale,
    envelope: gtk::DrawingArea,
    envelope_panel: gtk::Box,
    down: gtk::Button,
    up: gtk::Button,
    stop: gtk::Button,
    settings: gtk::Button,
    range: gtk::Label,
    last: gtk::Label,
    pedal: gtk::Label,
    synth_hint: gtk::Label,
}

impl Free {
    pub fn new(patch: Patch) -> Self {
        let root = column(16);
        margin(&root, 21, 26);
        let heading = column(5);
        heading.append(&label("THE KEYBOARD STUDIO", "kicker"));
        heading.append(&label("Free Play", "page-title"));
        heading.append(&wrapping(
            "Play anything. Connect a MIDI keyboard, use your computer keys, or click the piano.",
            "muted",
        ));
        root.append(&heading);

        let strip = row(8);
        let last = label("Play a note to start", "live-note");
        last.set_hexpand(true);
        strip.append(&last);
        let pedal = label("Sustain off", "pace-tag");
        strip.append(&pedal);
        let settings = button("Audio settings", "secondary");
        strip.append(&settings);
        root.append(&strip);

        let board = column(0);
        board.set_vexpand(true);
        board.add_css_class("instrument");
        board.set_overflow(gtk::Overflow::Hidden);
        let controls = row(8);
        controls.add_css_class("piano-toolbar");
        let down = button("−", "segment");
        down.set_tooltip_text(Some("Display one octave lower"));
        down.update_property(&[gtk::accessible::Property::Label("Octave down")]);
        let up = button("+", "segment");
        up.set_tooltip_text(Some("Display one octave higher"));
        up.update_property(&[gtk::accessible::Property::Label("Octave up")]);
        let range = label("C3 – B5", "piano-range");
        range.set_xalign(0.5);
        range.set_width_chars(10);
        controls.append(&down);
        controls.append(&range);
        controls.append(&up);
        let space = row(0);
        space.set_hexpand(true);
        controls.append(&space);
        let stop = button("All notes off", "segment");
        controls.append(&stop);
        board.append(&controls);
        let keyboard = gtk::DrawingArea::new();
        keyboard.set_content_height(143);
        keyboard.set_vexpand(true);
        board.append(&keyboard);
        root.append(&board);

        let panel = column(13);
        panel.add_css_class("card");
        let synth_heading = row(12);
        let words = column(4);
        words.set_hexpand(true);
        words.append(&label("Synthesizer", "section-title"));
        let synth_hint = wrapping("", "muted-small");
        words.append(&synth_hint);
        synth_heading.append(&words);
        let options = Instrument::ALL.map(Instrument::name);
        let instrument = gtk::DropDown::from_strings(&options);
        instrument.set_valign(gtk::Align::Center);
        instrument.set_selected(
            Instrument::ALL
                .iter()
                .position(|i| *i == patch.instrument)
                .unwrap_or(0) as u32,
        );
        instrument.update_property(&[gtk::accessible::Property::Label("Instrument")]);
        synth_heading.append(&instrument);
        panel.append(&synth_heading);

        let envelope_panel = column(5);
        envelope_panel.append(&label("Sound envelope · Level over time", "field-name"));
        let envelope = gtk::DrawingArea::builder()
            .content_height(108)
            .accessible_role(gtk::AccessibleRole::Img)
            .build();
        envelope.update_property(&[
            gtk::accessible::Property::Label("Sound envelope preview"),
            gtk::accessible::Property::Description(
                "An example note that rises during attack, falls during decay, holds at the sustain level, and fades after note off.",
            ),
        ]);
        envelope_panel.append(&envelope);
        panel.append(&envelope_panel);

        let sliders = row(12);
        sliders.set_homogeneous(true);
        let (tone_box, tone) = slider("Brightness", 0.0, 100.0, f64::from(patch.tone), "%");
        let (attack_box, attack) = slider("Attack", 2.0, 350.0, f64::from(patch.attack), " ms");
        let (decay_box, decay) = slider("Decay", 5.0, 1500.0, f64::from(patch.decay), " ms");
        let (sustain_box, sustain) = slider("Sustain", 0.0, 100.0, f64::from(patch.sustain), "%");
        let (release_box, release) =
            slider("Release", 30.0, 1500.0, f64::from(patch.release), " ms");
        attack.set_tooltip_text(Some("Time to reach full level"));
        decay.set_tooltip_text(Some("Time to fall from full level to sustain"));
        sustain.set_tooltip_text(Some("Level held after decay until the note is released"));
        release.set_tooltip_text(Some("Time for the note to fade after release"));
        for slider in [tone_box, attack_box, decay_box, sustain_box, release_box] {
            sliders.append(&slider);
        }
        panel.append(&sliders);
        root.append(&panel);

        let free = Self {
            root,
            keyboard,
            instrument,
            tone,
            attack,
            decay,
            sustain,
            release,
            envelope,
            envelope_panel,
            down,
            up,
            stop,
            settings,
            range,
            last,
            pedal,
            synth_hint,
        };
        free.set_instrument_hint(patch.instrument);
        free
    }

    fn set_instrument_hint(&self, instrument: Instrument) {
        let synth = instrument != Instrument::Grand;
        for control in [&self.attack, &self.decay, &self.sustain, &self.release] {
            control.set_sensitive(synth);
        }
        self.envelope_panel.set_visible(synth);
        self.synth_hint.set_label(if synth {
            "Shape the brightness and how a note changes as you press, hold, and release a key."
        } else {
            "A sampled grand piano. Choose a wave to view and adjust its sound envelope."
        });
    }

    pub fn wire(&self, ui: &Rc<Ui>) {
        ui.click(&self.settings, |ui| ui.show_preferences());
        ui.click(&self.stop, |ui| ui.silence());
        for (button, delta) in [(&self.down, -1), (&self.up, 1)] {
            ui.click(button, move |ui| {
                ui.release_where(|source| !matches!(source, crate::midi::Source::Midi(..)));
                let mut state = ui.state.borrow_mut();
                state.octave = (state.octave + delta).clamp(-2, 2);
                ui.redraw_keyboards();
            });
        }
        let weak = Rc::downgrade(ui);
        self.instrument.connect_selected_notify(move |dropdown| {
            if let Some(ui) = weak.upgrade()
                && let Some(&instrument) = Instrument::ALL.get(dropdown.selected() as usize)
            {
                ui.silence();
                ui.free.set_instrument_hint(instrument);
                set_patch(&ui, |patch| patch.instrument = instrument);
            }
        });
        for (control, set) in [
            (
                &self.tone,
                (|p: &mut Patch, v: u16| p.tone = v as u8) as fn(&mut Patch, u16),
            ),
            (&self.attack, |p: &mut Patch, v: u16| p.attack = v),
            (&self.decay, |p: &mut Patch, v: u16| p.decay = v),
            (&self.sustain, |p: &mut Patch, v: u16| p.sustain = v as u8),
            (&self.release, |p: &mut Patch, v: u16| p.release = v),
        ] {
            let weak = Rc::downgrade(ui);
            control.connect_value_changed(move |scale| {
                if let Some(ui) = weak.upgrade() {
                    set_patch(&ui, |patch| set(patch, scale.value().round() as u16));
                }
            });
        }
        let weak = Rc::downgrade(ui);
        self.envelope.set_draw_func(move |_, cr, w, h| {
            if let Some(ui) = weak.upgrade() {
                draw::envelope(
                    cr,
                    f64::from(w),
                    f64::from(h),
                    ui.state.borrow().saved.synth,
                );
            }
        });
        let weak = Rc::downgrade(ui);
        self.keyboard.set_draw_func(move |_, cr, w, h| {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let state = ui.state.borrow();
            draw::keyboard(
                cr,
                f64::from(w),
                f64::from(h),
                state.keyboard(),
                &state.keys,
                None,
            );
        });
    }

    pub fn update(&self, state: &State, audio_available: bool) {
        let board = state.keyboard();
        set_label(
            &self.range,
            &format!("{} – {}", midi_name(board.low), midi_name(board.high)),
        );
        self.down.set_sensitive(state.octave > -2);
        self.up.set_sensitive(state.octave < 2);
        let current = state.last_note.map_or_else(
            || "Play a note to start".into(),
            |(key, velocity)| format!("{}  ·  Velocity {velocity}", midi_name(key)),
        );
        set_label(&self.last, &current);
        set_label(
            &self.pedal,
            if state.keys.pedal() {
                "Sustain on"
            } else {
                "Sustain off"
            },
        );
        let text = if audio_available {
            "Audio settings"
        } else {
            "Audio setup"
        };
        if self.settings.label().as_deref() != Some(text) {
            self.settings.set_label(text);
        }
    }
}

fn set_patch(ui: &Ui, change: impl FnOnce(&mut Patch)) {
    let mut state = ui.state.borrow_mut();
    change(&mut state.saved.synth);
    state.dirty = Some(std::time::Instant::now());
    ui.audio.send(Play::Patch(state.saved.synth));
    ui.free.envelope.queue_draw();
}

pub fn slider(
    name: &str,
    min: f64,
    max: f64,
    value: f64,
    unit: &'static str,
) -> (gtk::Box, gtk::Scale) {
    let holder = column(4);
    holder.append(&label(name, "field-name"));
    let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, min, max, 1.0);
    scale.set_hexpand(true);
    scale.set_draw_value(true);
    scale.set_value_pos(gtk::PositionType::Right);
    scale.set_digits(0);
    scale.set_value(value);
    scale.set_format_value_func(move |_, value| format!("{value:.0}{unit}"));
    scale.update_property(&[gtk::accessible::Property::Label(name)]);
    holder.append(&scale);
    (holder, scale)
}
