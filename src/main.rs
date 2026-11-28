mod audio;
mod curriculum;
mod draw;
mod midi;
mod music;
mod notation;
mod session;
mod store;
mod ui;

use gtk::prelude::*;

fn main() -> gtk::glib::ExitCode {
    gtk::glib::set_application_name("MidiLearn");
    let app = gtk::Application::builder()
        .application_id(ui::APP_ID)
        .build();
    app.connect_activate(ui::activate);
    app.run()
}
