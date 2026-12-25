//! The app's dialogs, each a plenty-ui `Dialog` on the window: a question (the Kotlin `PlentyDialogs.show`), a
//! problem (`Ui.problem`), a form with boxes (`Form`: what's wrong is said by the box the server names) and a choice
//! between a few ways (`PlentyDialogs.choose`). What a button does is kept here until it's pressed.

use std::rc::Rc;

use slint::{ModelRc, SharedString, VecModel};

use crate::words::{fill, w};
use crate::{App, ChoiceRow, FormField, MenuItem};

/// What happens when a dialog is answered.
pub type Then = Box<dyn FnOnce(&Rc<App>)>;

/// What a form does with its boxes' words (trimmed, in order).
type Submit = Box<dyn Fn(&Rc<App>, Vec<String>)>;

/// One box in a form.
pub struct Field {
    /// The name the server uses for it in its error codes.
    pub key: &'static str,
    /// Its label.
    pub label: String,
    /// The words under it.
    pub help: String,
    /// What's in it to start with.
    pub initial: String,
    /// A passphrase (hidden as it's typed).
    pub secret: bool,
    /// Several lines (a note's text).
    pub long: bool,
    /// It may be left empty.
    pub optional: bool,
    /// Shorter than this (when typed) is refused before anything is sent, with these words.
    pub min: usize,
    /// The words for too short.
    pub too_short: Option<String>,
}

impl Field {
    /// A box called `key`, labelled `label`.
    pub fn new(key: &'static str, label: String) -> Field {
        Field {
            key,
            label,
            help: String::new(),
            initial: String::new(),
            secret: false,
            long: false,
            optional: false,
            min: 0,
            too_short: None,
        }
    }
}

/// What the open dialog does.
#[derive(Default)]
pub struct Open {
    yes: Option<Then>,
    no: Option<Then>,
    fields: Vec<Field>,
    codes: Vec<(&'static str, &'static str)>,
    submit: Option<Submit>,
    choices: Vec<Option<Then>>,
    /// Big choices (two-step's numbers): what each does, and the red action's.
    big: Vec<Option<Then>>,
}

fn set(app: &App, f: impl FnOnce(&mut Open)) {
    f(&mut app.dialog.borrow_mut());
}

/// A title or a button's words with the last two words kept together, so no word sits alone on a line (Plenty
/// Core 0.34.8, the Standard 5.0.0 §0c point 12).
pub fn keep(text: &str) -> SharedString {
    plenty_ui::words::no_lone_word(text).into()
}

/// A question: `yes` when the main button is pressed, `no` when it's cancelled.
pub fn ask(
    app: &App,
    title: String,
    body: String,
    yes_words: String,
    danger: bool,
    yes: impl FnOnce(&Rc<App>) + 'static,
    no: impl FnOnce(&Rc<App>) + 'static,
) {
    let Some(win) = app.w.upgrade() else { return };
    *app.dialog.borrow_mut() = Open::default();
    set(app, |o| {
        o.yes = Some(Box::new(yes));
        o.no = Some(Box::new(no));
    });
    win.set_dialog_title(keep(&title));
    win.set_dialog_body(body.into());
    win.set_dialog_yes(keep(&yes_words));
    win.set_dialog_cancel(w("cancel").into());
    win.set_dialog_danger(danger);
    win.set_dialog(1);
}

/// A question whose Cancel has its own words (Kotlin's `no`): `yes` when the main button is pressed.
pub fn ask_with_no(
    app: &App,
    title: String,
    body: String,
    yes_words: String,
    no_words: String,
    yes: impl FnOnce(&Rc<App>) + 'static,
) {
    ask(app, title, body, yes_words, false, yes, |_| {});
    if let Some(win) = app.w.upgrade() {
        win.set_dialog_cancel(no_words.into());
    }
}

/// A dialog with `title` and what went wrong.
pub fn problem(app: &App, title: &str, words: &str) {
    let Some(win) = app.w.upgrade() else { return };
    *app.dialog.borrow_mut() = Open::default();
    win.set_dialog_title(keep(title));
    win.set_dialog_body(words.into());
    win.set_dialog_yes(w("ok").into());
    win.set_dialog_cancel(SharedString::new());
    win.set_dialog_danger(false);
    win.set_dialog(1);
}

/// The question's or problem's buttons.
pub fn answered(app: &Rc<App>, yes: bool) {
    if let Some(win) = app.w.upgrade() {
        win.set_dialog(0);
    }
    let then = {
        let mut o = app.dialog.borrow_mut();
        if yes {
            o.yes.take()
        } else {
            o.no.take()
        }
    };
    *app.dialog.borrow_mut() = Open::default();
    if let Some(f) = then {
        f(app);
    }
}

/// A form: `submit` gets the boxes' words once each is filled in as it must be. `codes` maps the server's error
/// codes to the box they're about (a code that is a box's own name needs no entry).
pub fn form(
    app: &App,
    title: String,
    intro: Option<String>,
    fields: Vec<Field>,
    yes: String,
    codes: Vec<(&'static str, &'static str)>,
    submit: impl Fn(&Rc<App>, Vec<String>) + 'static,
) {
    let Some(win) = app.w.upgrade() else { return };
    let rows: Vec<FormField> = fields
        .iter()
        .map(|f| FormField {
            label: f.label.as_str().into(),
            help: f.help.as_str().into(),
            text: f.initial.as_str().into(),
            secret: f.secret,
            long: f.long,
            problem: SharedString::new(),
        })
        .collect();
    *app.dialog.borrow_mut() = Open::default();
    set(app, |o| {
        o.fields = fields;
        o.codes = codes;
        o.submit = Some(Box::new(submit));
    });
    win.set_form_title(keep(&title));
    win.set_form_intro(intro.unwrap_or_default().into());
    win.set_form_fields(ModelRc::new(VecModel::from(rows)));
    win.set_form_problem(SharedString::new());
    win.set_form_yes(keep(&yes));
    win.set_form_busy(false);
    win.set_dialog(2);
}

fn form_say(app: &App, words: &str, field: Option<&str>) {
    let Some(win) = app.w.upgrade() else { return };
    let o = app.dialog.borrow();
    let key = field.map(|f| {
        o.codes
            .iter()
            .find(|(code, _)| *code == f)
            .map_or(f, |(_, k)| *k)
    });
    let model = win.get_form_fields();
    for (i, f) in o.fields.iter().enumerate() {
        if let Some(mut row) = slint::Model::row_data(&model, i) {
            row.problem = if Some(f.key) == key {
                words.into()
            } else {
                SharedString::new()
            };
            slint::Model::set_row_data(&model, i, row);
        }
    }
    win.set_form_problem(words.into());
}

/// The form's main button: checks each box, then sends.
pub fn form_go(app: &Rc<App>) {
    let Some(win) = app.w.upgrade() else { return };
    let model = win.get_form_fields();
    let values: Vec<String> = (0..slint::Model::row_count(&model))
        .filter_map(|i| slint::Model::row_data(&model, i))
        .map(|r| r.text.trim().to_string())
        .collect();
    let refused = {
        let o = app.dialog.borrow();
        o.fields.iter().zip(values.iter()).find_map(|(f, v)| {
            if !f.optional && v.is_empty() {
                Some((fill("cn_form_empty", &[&f.label]), f.key))
            } else if f.min > 0 && !v.is_empty() && v.chars().count() < f.min {
                Some((
                    f.too_short
                        .clone()
                        .unwrap_or_else(|| fill("cn_form_short", &[&f.label, &f.min.to_string()])),
                    f.key,
                ))
            } else {
                None
            }
        })
    };
    if let Some((words, key)) = refused {
        form_say(app, &words, Some(key));
        return;
    }
    win.set_form_busy(true);
    form_say(app, w("cn_form_checking"), None);
    let submit = app.dialog.borrow_mut().submit.take();
    if let Some(s) = submit {
        s(app, values);
        // kept for another try if the server says no
        let mut o = app.dialog.borrow_mut();
        if o.submit.is_none() && !o.fields.is_empty() {
            o.submit = Some(s);
        }
    }
}

/// What the server said to a form: None closes it, otherwise the problem by its box.
pub fn form_done(app: &App, problem: Option<connect_api::Problem>) {
    let Some(win) = app.w.upgrade() else { return };
    win.set_form_busy(false);
    match problem {
        None => {
            win.set_dialog(0);
            *app.dialog.borrow_mut() = Open::default();
        }
        Some(p) => form_say(app, &p.text, p.code.as_deref()),
    }
}

/// A box's words changed.
pub fn form_edited(app: &App, i: usize, text: SharedString) {
    let Some(win) = app.w.upgrade() else { return };
    let model = win.get_form_fields();
    if let Some(mut row) = slint::Model::row_data(&model, i) {
        row.text = text;
        slint::Model::set_row_data(&model, i, row);
    }
}

/// The form's Cancel.
pub fn form_cancel(app: &App) {
    if let Some(win) = app.w.upgrade() {
        win.set_dialog(0);
    }
    *app.dialog.borrow_mut() = Open::default();
}

/// A choice between a few ways, each with what it means; `danger` ones in red.
pub fn choose(app: &App, title: String, body: String, choices: Vec<(String, String, bool, Then)>) {
    let Some(win) = app.w.upgrade() else { return };
    *app.dialog.borrow_mut() = Open::default();
    let rows: Vec<ChoiceRow> = choices
        .iter()
        .map(|(t, i, d, _)| ChoiceRow {
            title: t.as_str().into(),
            info: i.as_str().into(),
            danger: *d,
        })
        .collect();
    set(app, |o| {
        o.choices = choices.into_iter().map(|(_, _, _, f)| Some(f)).collect()
    });
    win.set_dialog_title(keep(&title));
    win.set_dialog_body(body.into());
    win.set_choices(ModelRc::new(VecModel::from(rows)));
    win.set_dialog(3);
}

/// One of the ways was picked (or None: cancelled).
pub fn chosen(app: &Rc<App>, i: Option<usize>) {
    if let Some(win) = app.w.upgrade() {
        win.set_dialog(0);
    }
    let then = match i {
        Some(i) => app
            .dialog
            .borrow_mut()
            .choices
            .get_mut(i)
            .and_then(Option::take),
        None => app.dialog.borrow_mut().no.take(),
    };
    *app.dialog.borrow_mut() = Open::default();
    if let Some(f) = then {
        f(app);
    }
}

/// A list to pick one from (a choice row's options, "Whose device is it?"): Plenty Core's one menu, centred, the one
/// chosen now ticked; `then` gets the one picked. Cancelled (Cancel, a tap outside, Back): nothing changes, and a
/// dialog under it (Add a device's code) stays as it was.
pub fn radio(
    app: &App,
    title: String,
    names: Vec<String>,
    chosen: Option<usize>,
    then: impl FnOnce(&Rc<App>, usize) + 'static,
) {
    let Some(win) = app.w.upgrade() else { return };
    let items: Vec<MenuItem> = names
        .iter()
        .enumerate()
        .map(|(i, n)| MenuItem {
            title: n.as_str().into(),
            line: SharedString::new(),
            ticked: chosen == Some(i),
            danger: false,
        })
        .collect();
    crate::open_centred(&win, &title, items, move |picked| {
        let Some(i) = picked else { return };
        if let Some(app) = crate::APP.with(|a| a.borrow().clone()) {
            then(&app, i);
        }
    });
}

/// Big choice buttons (two-step's numbers) with a red action in words under them (the redesign's two-step dialog).
pub fn big_choices(
    app: &App,
    title: String,
    body: String,
    choices: Vec<(String, Then)>,
    danger: (String, Then),
    cancelled: impl FnOnce(&Rc<App>) + 'static,
) {
    let Some(win) = app.w.upgrade() else { return };
    *app.dialog.borrow_mut() = Open::default();
    let words: Vec<SharedString> = choices.iter().map(|(w, _)| w.as_str().into()).collect();
    {
        let mut o = app.dialog.borrow_mut();
        o.big = choices.into_iter().map(|(_, f)| Some(f)).collect();
        o.yes = Some(danger.1);
        o.no = Some(Box::new(cancelled));
    }
    win.set_dialog_title(keep(&title));
    win.set_dialog_body(body.into());
    win.set_big_choices(ModelRc::new(VecModel::from(words)));
    win.set_big_danger(danger.0.into());
    win.set_dialog(9);
}

/// A big choice (Some), the red action (None and `danger`), or closed (None).
pub fn big_picked(app: &Rc<App>, i: Option<usize>, danger: bool) {
    if let Some(win) = app.w.upgrade() {
        win.set_dialog(0);
    }
    let then = {
        let mut o = app.dialog.borrow_mut();
        match (i, danger) {
            (Some(i), _) => o.big.get_mut(i).and_then(Option::take),
            (None, true) => o.yes.take(),
            (None, false) => o.no.take(),
        }
    };
    *app.dialog.borrow_mut() = Open::default();
    if let Some(f) = then {
        f(app);
    }
}
