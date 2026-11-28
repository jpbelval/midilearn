use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

use gtk::{gdk, glib, prelude::*};

use crate::midi::{Choice, Source};

use super::{Ui, button, column, free::slider, label, margin, row, wrapping};

pub struct Preferences {
    pub window: gtk::Window,
    input: gtk::DropDown,
    output: gtk::DropDown,
    midi_status: gtk::Label,
    audio_status: gtk::Label,
    test: gtk::Button,
    testing: Cell<bool>,
    configuring: Cell<bool>,
    input_choices: RefCell<Vec<Choice>>,
    output_choices: RefCell<Vec<Option<String>>>,
}

impl Preferences {
    pub fn new(ui: &Rc<Ui>) -> Rc<Self> {
        let window = gtk::Window::builder()
            .title("MidiLearn Settings")
            .transient_for(&ui.window)
            .modal(true)
            .destroy_with_parent(true)
            .default_width(475)
            .resizable(false)
            .build();
        window.add_css_class("midilearn");
        let root = column(16);
        margin(&root, 20, 22);
        root.append(&label("Devices & sound", "section-title"));

        let midi_card = column(8);
        midi_card.add_css_class("card");
        midi_card.append(&label("MIDI keyboard", "field-name"));
        let input = dropdown("MIDI keyboard");
        midi_card.append(&input);
        let midi_status = wrapping("", "muted-small");
        midi_card.append(&midi_status);
        let rescan = button("Refresh MIDI", "secondary");
        rescan.set_halign(gtk::Align::Start);
        ui.click(&rescan, |ui| ui.refresh_midi());
        midi_card.append(&rescan);
        root.append(&midi_card);

        let sound_card = column(10);
        sound_card.add_css_class("card");
        sound_card.append(&label("Audio output", "field-name"));
        let output = dropdown("Audio output");
        sound_card.append(&output);
        let audio_status = wrapping("", "muted-small");
        sound_card.append(&audio_status);
        let (volume_box, volume) = slider(
            "Volume",
            0.0,
            100.0,
            f64::from(ui.state.borrow().saved.volume),
            "%",
        );
        let weak = Rc::downgrade(ui);
        volume.connect_value_changed(move |volume| {
            if let Some(ui) = weak.upgrade() {
                ui.set_volume(volume.value().round() as u8);
            }
        });
        sound_card.append(&volume_box);
        let actions = row(8);
        let reload = button("Refresh audio", "secondary");
        ui.click(&reload, |ui| ui.refresh_audio());
        actions.append(&reload);
        let test = button("Test sound", "secondary");
        actions.append(&test);
        sound_card.append(&actions);
        root.append(&sound_card);

        let footer = row(12);
        let hint = wrapping(
            "No MIDI keyboard? Play using your computer keys or the on-screen piano.",
            "muted-small",
        );
        hint.set_hexpand(true);
        footer.append(&hint);
        let done = button("Done", "primary");
        let weak_window = window.downgrade();
        done.connect_clicked(move |_| {
            if let Some(window) = weak_window.upgrade() {
                window.close();
            }
        });
        footer.append(&done);
        root.append(&footer);
        window.set_child(Some(&root));

        let controller = gtk::EventControllerKey::new();
        let weak_window = window.downgrade();
        controller.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape
                && let Some(window) = weak_window.upgrade()
            {
                window.close();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        window.add_controller(controller);
        let weak = Rc::downgrade(ui);
        window.connect_close_request(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.release(Source::Preview);
                ui.preferences.replace(None);
                ui.persist();
            }
            glib::Propagation::Proceed
        });

        let prefs = Rc::new(Self {
            window,
            input,
            output,
            midi_status,
            audio_status,
            test,
            testing: Cell::new(false),
            configuring: Cell::new(false),
            input_choices: RefCell::new(Vec::new()),
            output_choices: RefCell::new(Vec::new()),
        });
        prefs.update_midi(ui);
        prefs.update_audio(ui);
        let (weak_ui, weak) = (Rc::downgrade(ui), Rc::downgrade(&prefs));
        prefs.input.connect_selected_notify(move |drop| {
            let (Some(ui), Some(prefs)) = (weak_ui.upgrade(), weak.upgrade()) else {
                return;
            };
            if prefs.configuring.get() {
                return;
            }
            let choice = prefs
                .input_choices
                .borrow()
                .get(drop.selected() as usize)
                .cloned();
            if let Some(choice) = choice {
                ui.set_input(choice);
            }
        });
        let (weak_ui, weak) = (Rc::downgrade(ui), Rc::downgrade(&prefs));
        prefs.output.connect_selected_notify(move |drop| {
            let (Some(ui), Some(prefs)) = (weak_ui.upgrade(), weak.upgrade()) else {
                return;
            };
            if prefs.configuring.get() {
                return;
            }
            let choice = prefs
                .output_choices
                .borrow()
                .get(drop.selected() as usize)
                .cloned();
            if let Some(choice) = choice {
                ui.set_output(choice);
            }
        });
        let weak = Rc::downgrade(&prefs);
        ui.click(&prefs.test, move |ui| {
            let Some(prefs) = weak.upgrade() else {
                return;
            };
            if prefs.testing.replace(true) {
                return;
            }
            prefs.test.set_sensitive(false);
            ui.press(Source::Preview, 60, 92, Instant::now());
            let (weak_ui, weak) = (Rc::downgrade(ui), Rc::downgrade(&prefs));
            glib::timeout_add_local_once(Duration::from_millis(490), move || {
                if let (Some(ui), Some(prefs)) = (weak_ui.upgrade(), weak.upgrade()) {
                    ui.release(Source::Preview);
                    prefs.testing.set(false);
                    prefs.test.set_sensitive(ui.outputs.borrow().available);
                }
            });
        });
        prefs
    }

    pub fn update_midi(&self, ui: &Ui) {
        let midi = ui.midi.borrow();
        let mut names = vec!["Automatic".to_owned(), "Off".to_owned()];
        let mut choices = vec![Choice::Automatic, Choice::Disabled];
        for port in &midi.ports {
            let duplicates = midi.ports.iter().filter(|p| p.name == port.name).count() > 1;
            names.push(if duplicates {
                format!("{} [{}]", port.name, port.id)
            } else {
                port.name.clone()
            });
            choices.push(Choice::Port(port.clone()));
        }
        let preference = &ui.state.borrow().saved.input;
        let index = choices
            .iter()
            .position(|choice| choice == preference)
            .unwrap_or_else(|| {
                if let Choice::Port(wanted) = preference {
                    if let Some(index) = midi
                        .active_port()
                        .filter(|p| p.name == wanted.name)
                        .and_then(|port| {
                            choices
                                .iter()
                                .position(|choice| choice == &Choice::Port(port.clone()))
                        })
                    {
                        return index;
                    }
                    names.push(format!("Unavailable: {}", wanted.name));
                    choices.push(preference.clone());
                    return choices.len() - 1;
                }
                0
            });
        self.input_choices.replace(choices);
        self.assign(&self.input, &names, index);
        self.midi_status.set_label(&midi.status);
    }

    pub fn update_audio(&self, ui: &Ui) {
        let report = ui.outputs.borrow();
        let mut names = vec!["System default".to_owned()];
        let mut choices = vec![None];
        for output in &report.outputs {
            let duplicates = report
                .outputs
                .iter()
                .filter(|p| p.name == output.name)
                .count()
                > 1;
            names.push(if duplicates {
                format!("{} [{}]", output.name, output.id)
            } else {
                output.name.clone()
            });
            choices.push(Some(output.id.clone()));
        }
        let preference = &ui.state.borrow().saved.output;
        let index = choices
            .iter()
            .position(|choice| choice == preference)
            .unwrap_or_else(|| {
                names.push("Previously selected output (not found)".into());
                choices.push(preference.clone());
                choices.len() - 1
            });
        self.output_choices.replace(choices);
        self.assign(&self.output, &names, index);
        self.show_audio_status(&report);
    }

    pub fn show_audio_status(&self, report: &crate::audio::Report) {
        self.audio_status.set_label(&report.status);
        self.test
            .set_sensitive(report.available && !self.testing.get());
    }

    fn assign(&self, dropdown: &gtk::DropDown, strings: &[String], index: usize) {
        let same_items = dropdown
            .model()
            .and_downcast::<gtk::StringList>()
            .is_some_and(|model| {
                model.n_items() as usize == strings.len()
                    && strings
                        .iter()
                        .enumerate()
                        .all(|(i, name)| model.string(i as u32).as_deref() == Some(name.as_str()))
            });
        if same_items && dropdown.selected() as usize == index {
            return;
        }
        self.configuring.set(true);
        {
            let _notifications = dropdown.freeze_notify();
            if !same_items {
                let names: Vec<_> = strings.iter().map(String::as_str).collect();
                dropdown.set_model(Some(&gtk::StringList::new(&names)));
            }
            dropdown.set_selected(index as u32);
        }
        self.configuring.set(false);
    }
}

fn dropdown(name: &str) -> gtk::DropDown {
    let dropdown = gtk::DropDown::from_strings(&[]);
    dropdown.set_hexpand(true);
    dropdown.update_property(&[gtk::accessible::Property::Label(name)]);
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let name = label("", "");
        name.set_ellipsize(gtk::pango::EllipsizeMode::End);
        name.set_max_width_chars(37);
        item.set_child(Some(&name));
    });
    factory.connect_bind(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        if let (Some(name), Some(value)) = (
            item.child().and_downcast::<gtk::Label>(),
            item.item().and_downcast::<gtk::StringObject>(),
        ) {
            name.set_label(&value.string());
        }
    });
    dropdown.set_factory(Some(&factory));
    dropdown.set_list_factory(Some(&factory));
    dropdown
}
