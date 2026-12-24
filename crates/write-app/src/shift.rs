//! More or less of something than usual: which of the two, and by how much.
use crate::{
    amount::{Amount, Confirmed},
    combo::{Combo, Leaving},
};
use gpui::{App, Context, Entity, EventEmitter, SharedString, Subscription, Window, prelude::*};

/// What it is called when it is as usual, when there is more, and when there is less.
pub type Names = [&'static str; 3];

pub struct Shift {
    names: Names,
    pub kind: Entity<Combo>,
    pub by: Entity<Amount>,
    /// What there was, unless that differed.
    was: Option<f32>,
    /// What it begins with when more or less was chosen.
    first: f32,
    /// What to say when the number is missing.
    asks: &'static str,
}

impl Shift {
    /// `by` is a box for the number, without one in it.
    pub fn new<F: EventEmitter<Confirmed>>(
        name: &'static str,
        names: Names,
        (was, first): (Option<f32>, f32),
        asks: &'static str,
        by: Entity<Amount>,
        w: &mut Window,
        cx: &mut Context<F>,
    ) -> Self {
        let kind = cx.new(|cx| {
            let mut c = Combo::new(name, names.map(SharedString::from).to_vec(), false, Leaving::Keeps, w, cx);
            c.set(was.map_or("", |v| called(names, v)).into(), w, cx);
            c
        });
        by.update(cx, |a, cx| a.set(a.measure(), was.map(f32::abs).filter(|v| *v >= 0.03), cx));
        Shift { names, kind, by, was, first, asks }
    }

    /// Lets the form hear of what happens in its boxes. `part` finds this in the form.
    pub fn watch<F: EventEmitter<Confirmed>>(&self, part: fn(&F) -> &Shift, cx: &mut Context<F>) -> [Subscription; 4] {
        [
            cx.observe(&self.kind, move |f, _, cx| {
                part(f).begin(cx);
                cx.notify();
            }),
            cx.observe(&self.by, |_, _, cx| cx.notify()),
            cx.subscribe(&self.kind, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
            cx.subscribe(&self.by, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
        ]
    }

    /// Whether there is a number to give.
    pub fn is_on(&self, cx: &App) -> bool {
        ![self.names[0], ""].contains(&&*self.kind.read(cx).value(cx))
    }

    /// What the boxes say now.
    pub fn value(&self, cx: &App) -> Option<f32> {
        let by = self.by.read(cx).value(cx);
        match &*self.kind.read(cx).value(cx) {
            "" => None,
            k if k == self.names[0] => Some(0.0),
            k => by.map(|by| if k == self.names[2] { -by } else { by }),
        }
    }

    /// More and less come with a number to start from.
    fn begin(&self, cx: &mut App) {
        if self.is_on(cx) && self.by.read(cx).value(cx).is_none() {
            self.by.update(cx, |a, cx| a.offer(a.measure(), self.first, cx));
        }
    }

    /// What the user asked for, or what is wrong with it.
    pub fn changed(&self, cx: &App) -> Result<Option<f32>, SharedString> {
        let kind = self.kind.read(cx).value(cx);
        let same = kind == self.was.map_or("", |v| called(self.names, v));
        if same && (kind.is_empty() || !self.is_on(cx) || self.by.read(cx).changed(cx)?.is_none()) {
            return Ok(None);
        }
        if self.is_on(cx) {
            self.by.read(cx).changed(cx)?;
        }
        self.value(cx).ok_or(self.asks.into()).map(Some)
    }
}

fn called(names: Names, v: f32) -> &'static str {
    match v {
        v if v.abs() < 0.03 => names[0],
        v if v > 0.0 => names[1],
        _ => names[2],
    }
}
