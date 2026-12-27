//! A small modal window with named fields, in the shared design of small windows.
use crate::gui::*;
use winrust_common::{kit::form::{self, Event, Form, What}, t};

pub enum Field<'a> {
    Line(&'a str, String),
    /// Several lines; the answer has them apart by '\n'.
    Lines(&'a str, String),
    /// A program or file, with a button to look for it.
    File(&'a str, String),
    /// One of these; the answer is its index.
    Pick(&'a str, &'a [&'a str], usize),
}

/// Asks for `fields`; `check` says what is wrong with the answers, then the form stays. None: cancelled.
pub fn form(owner: HWND, title: &str, fields: &[Field], check: impl Fn(&[String]) -> Result<(), String>) -> Option<Vec<String>> {
    let fields = fields.iter().map(|f| {
        let (label, text, what) = match f {
            Field::Line(l, v) | Field::File(l, v) => (l, v.clone(), What::Line),
            Field::Lines(l, v) => (l, v.replace('\n', "\r\n"), What::Lines),
            Field::Pick(l, all, at) => (l, String::new(), What::Pick(all.iter().map(|a| (*a).into()).collect(), *at)),
        };
        let browse = matches!(f, Field::File(..)).then(|| t!("Обзор…", "Browse…", ar: "استعراض…", ja: "参照…", pt: "Procurar…", zh: "浏览…", es: "Examinar…", de: "Durchsuchen…", fr: "Parcourir…", tr: "Gözat…", tw: "瀏覽…", ko: "찾아보기…", uk: "Огляд…", pl: "Przeglądaj…").into());
        form::Field { label: (*label).into(), text, what, browse, ..Default::default() }
    }).collect();
    let mut answers = None;
    form::run(owner, Form { title: title.into(), wide: 520, fields, ..Form::default() }, &mut |form, event| {
        match event {
            Event::Changed => form.say(""),
            Event::Browse(i) => if let Some(f) = open_file(form.window, "*.*|*.*|") { form.set(i, &f.to_string_lossy()); },
            Event::Ok => {
                let v: Vec<String> = form.values().into_iter().map(|v| v.replace("\r\n", "\n")).collect();
                match check(&v) {
                    Ok(()) => answers = Some(v),
                    Err(e) => form.say(&e),
                }
            }
            _ => {}
        }
        answers.is_some()
    });
    answers
}
