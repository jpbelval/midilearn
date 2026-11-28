use std::rc::Rc;

use gtk::prelude::*;

use crate::{
    curriculum::{LESSON_COUNT, LESSONS_PER_WEEK, LessonInfo, Stage, UNITS},
    draw,
    store::Progress,
};

use super::{Ui, button, column, label, margin, row, wrapping};

pub struct Learn {
    pub root: gtk::ScrolledWindow,
}

impl Learn {
    pub fn new() -> Self {
        let root = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vscrollbar_policy(gtk::PolicyType::Automatic)
            .build();
        Self { root }
    }

    pub fn populate(&self, ui: &Rc<Ui>) {
        let state = ui.state.borrow();
        let stage = state.stage;
        let course = &state.saved.progress;
        let next = course.next();
        let current_week = next.map_or(UNITS.len() - 1, |id| id / LESSONS_PER_WEEK);
        let layout = column(22);
        margin(&layout, 24, 30);
        layout.append(&hero(ui, course));

        let route = column(9);
        let title_bar = row(12);
        let title = label("Your learning path", "section-title");
        title.set_hexpand(true);
        title_bar.append(&title);
        let stages = row(2);
        stages.add_css_class("segmented");
        for level in Stage::ALL {
            let choice = button(level.name(), "segment");
            if stage == level {
                choice.add_css_class("selected");
            }
            if !course.stage_unlocked(level) {
                choice.set_tooltip_text(Some(
                    "Preview this stage. Complete the previous stage to unlock it.",
                ));
            }
            ui.click(&choice, move |ui| {
                ui.state.borrow_mut().stage = level;
                ui.learn.populate(ui);
                ui.learn.root.vadjustment().set_value(0.0);
            });
            stages.append(&choice);
        }
        title_bar.append(&stages);
        route.append(&title_bar);
        let cleared: usize = stage.weeks().map(|week| course.week_count(week)).sum();
        let target = stage.weeks().len() * LESSONS_PER_WEEK;
        let sub = if course.stage_unlocked(stage) {
            stage.summary().to_owned()
        } else {
            format!(
                "{} Complete the previous stage to unlock these exercises.",
                stage.summary()
            )
        };
        let summary_bar = row(12);
        let stage_text = wrapping(&sub, "muted");
        stage_text.set_hexpand(true);
        summary_bar.append(&stage_text);
        summary_bar.append(&label(&format!("{cleared} / {target}"), "stage-count"));
        route.append(&summary_bar);
        layout.append(&route);

        let weeks = column(10);
        let expanded = if stage.weeks().contains(&current_week) {
            current_week
        } else {
            stage.weeks().start
        };
        for week in stage.weeks() {
            weeks.append(&week_card(ui, week, course, next, week == expanded));
        }
        layout.append(&weeks);
        self.root.set_child(Some(&layout));
    }
}

fn hero(ui: &Rc<Ui>, course: &Progress) -> gtk::Box {
    let panel = row(14);
    panel.add_css_class("hero");
    let message = column(8);
    message.set_hexpand(true);
    message.set_valign(gtk::Align::Center);
    message.append(&label("THE PRACTICE PATH", "hero-kicker"));
    message.append(&label("Learn piano.", "hero-title"));
    message.append(&wrapping(
        "A 26-week path from your first notes to two-hand studies.",
        "hero-copy",
    ));
    let total = course.count();
    let stats = row(14);
    stats.set_margin_top(8);
    if let Some(next) = course.next() {
        let practice = button(
            if total == 0 {
                "Start first exercise"
            } else {
                "Continue practice"
            },
            "hero-cta",
        );
        practice.set_tooltip_text(Some(LessonInfo::get(next).title));
        ui.click(&practice, move |ui| ui.open_lesson(next));
        stats.append(&practice);
    }
    let progress = column(4);
    progress.set_valign(gtk::Align::Center);
    let bar = gtk::ProgressBar::new();
    bar.set_size_request(130, -1);
    bar.add_css_class("hero-progress");
    bar.set_fraction(total as f64 / LESSON_COUNT as f64);
    bar.update_property(&[gtk::accessible::Property::Label("Course completion")]);
    progress.append(&bar);
    progress.append(&label(
        &format!("{total} / {LESSON_COUNT} exercises complete"),
        "hero-small",
    ));
    stats.append(&progress);
    message.append(&stats);
    panel.append(&message);

    let art = gtk::DrawingArea::new();
    art.set_content_width(230);
    art.set_content_height(170);
    art.set_draw_func(|_, cr, w, h| draw::hero(cr, f64::from(w), f64::from(h)));
    panel.append(&art);
    panel
}

fn week_card(
    ui: &Rc<Ui>,
    week: usize,
    course: &Progress,
    next: Option<usize>,
    open: bool,
) -> gtk::Expander {
    let u = &UNITS[week];
    let done = course.week_count(week);
    let index = week * LESSONS_PER_WEEK;
    let accessible = course.unlocked(index);
    let expander = gtk::Expander::new(None);
    expander.add_css_class("week-card");
    if next.is_some_and(|n| n / LESSONS_PER_WEEK == week) {
        expander.add_css_class("current-week");
    }
    expander.set_expanded(open);

    let headline = row(14);
    headline.set_hexpand(true);
    let week_number = label(&format!("{:02}", week + 1), "week-number");
    week_number.set_xalign(0.5);
    headline.append(&week_number);
    let meta = column(3);
    meta.set_hexpand(true);
    meta.append(&label(u.title, "week-title"));
    let info = LessonInfo::get(index);
    let pace = if info.bpm == 0 {
        "At your own pace".into()
    } else {
        format!("{} BPM", info.bpm)
    };
    meta.append(&label(
        &format!("WEEK {}  ·  {}  ·  {pace}", week + 1, u.key()),
        "week-meta",
    ));
    headline.append(&meta);
    let message = if accessible {
        format!("{done} / {LESSONS_PER_WEEK}")
    } else {
        "Locked".into()
    };
    headline.append(&label(&message, "stage-count"));
    expander.set_label_widget(Some(&headline));

    let trail = column(5);
    trail.add_css_class("trail");
    for i in 0..LESSONS_PER_WEEK {
        trail.append(&lesson_row(
            ui,
            LessonInfo::get(index + i),
            course.score(index + i),
            next == Some(index + i),
        ));
    }
    expander.set_child(Some(&trail));
    expander
}

fn lesson_row(ui: &Rc<Ui>, info: LessonInfo, score: Option<u8>, is_next: bool) -> gtk::Box {
    let line = row(12);
    line.add_css_class("lesson-row");
    if is_next {
        line.add_css_class("next-row");
    }
    let marker = label(
        &if score.is_some() {
            "✓".into()
        } else {
            format!("{}", info.slot + 1)
        },
        "marker",
    );
    marker.set_xalign(0.5);
    marker.set_valign(gtk::Align::Center);
    if is_next || score.is_some() {
        marker.add_css_class("marker-live");
    }
    line.append(&marker);

    let contents = column(3);
    contents.set_hexpand(true);
    contents.set_valign(gtk::Align::Center);
    contents.append(&label(info.title, "lesson-name"));
    contents.append(&label(info.hands.label(), "muted-small"));
    line.append(&contents);
    if is_next || score.is_some() {
        let launch = button(
            if is_next { "Start" } else { "Replay" },
            if is_next { "primary" } else { "secondary" },
        );
        launch.set_valign(gtk::Align::Center);
        launch.update_property(&[gtk::accessible::Property::Label(&format!(
            "{} {}",
            if is_next { "Start" } else { "Replay" },
            info.title
        ))]);
        if let Some(score) = score {
            launch.set_tooltip_text(Some(&if info.stage.timed() {
                format!("Best accuracy: {score}%")
            } else {
                "Completed".into()
            }));
        }
        ui.click(&launch, move |ui| ui.open_lesson(info.index));
        line.append(&launch);
    } else {
        line.append(&label("Locked", "muted-small"));
    }
    line
}
