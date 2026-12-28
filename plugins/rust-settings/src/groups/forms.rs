//! The small windows these pages ask with, in the design all our small windows share.

use super::*;
use winrust_common::kit::form::{self, Event, Field, Form, What};

pub(super) fn line(label: &str, hint: &str) -> Field { Field { label: label.into(), hint: hint.into(), ..Default::default() } }
pub(super) fn secret(label: &str) -> Field { Field { label: label.into(), what: What::Secret, ..Default::default() } }
pub(super) fn pick(label: &str, all: Vec<String>, now: usize) -> Field { Field { label: label.into(), what: What::Pick(all, now), ..Default::default() } }

/// Asks for `fields`; what `check` says is wrong stays in the window. None: cancelled.
pub(super) fn ask(owner: HWND, title: &str, ok: &str, fields: Vec<Field>, check: impl Fn(&[String]) -> Result<(), String>) -> Option<Vec<String>> {
    let mut answers = None;
    form::run(owner, Form { title: title.into(), wide: 460, fields, ok: ok.into(), ..Form::default() }, &mut |form, event| {
        match event {
            Event::Changed => form.say(""),
            Event::Ok => {
                let v = form.values();
                match check(&v) { Ok(()) => answers = Some(v), Err(e) => form.say(&e) }
            }
            _ => {}
        }
        answers.is_some()
    });
    answers
}

/// One of `all`; None: cancelled.
pub(super) fn choose(owner: HWND, title: &str, label: &str, ok: &str, all: Vec<String>, now: usize) -> Option<usize> {
    let n = all.len();
    ask(owner, title, ok, vec![pick(label, all, now)], |_| Ok(()))?.first()?.parse().ok().filter(|&i| i < n)
}

/// Wipes answers that held a password.
pub(super) fn wipe(answers: Vec<String>) {
    for a in answers { a.into_bytes().fill(0); }
}
