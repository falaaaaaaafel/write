//! The box in a dialog that says which part of the document a change is for.
use crate::{
    amount::Confirmed,
    combo::{Combo, Leaving},
    kit::labelled,
    sections::part_name,
};
use gpui::{App, Context, Div, Entity, EventEmitter, SharedString, Styled, Subscription, Window, prelude::*};
use write_session::{Scope, Session};

pub struct Reach {
    parts: Vec<(Scope, SharedString)>,
    /// There is only a box when there is something to choose.
    combo: Option<Entity<Combo>>,
}

impl Reach {
    /// With the parts that the document has now, out of these. The first one that is there is chosen.
    pub fn new<T: 'static>(s: &Session, of: &[Scope], w: &mut Window, cx: &mut Context<T>) -> Reach {
        let there = s.scopes();
        let mut parts: Vec<(Scope, SharedString)> =
            of.iter().filter(|p| there.contains(p)).map(|p| (*p, part_name(*p, s).into())).collect();
        let first = parts.first().map(|p| p.1.clone()).unwrap_or_default();
        // In the list they go from the smallest to the largest, whatever is chosen.
        parts.sort_by_key(|p| there.iter().position(|t| *t == p.0));
        let combo = (parts.len() > 1).then(|| {
            cx.new(|cx| {
                let names = parts.iter().map(|p| p.1.clone()).collect();
                let mut c = Combo::new("Apply to", names, false, Leaving::Keeps, w, cx);
                c.set(first, w, cx);
                c
            })
        });
        Reach { parts, combo }
    }

    pub fn scope(&self, cx: &App) -> Scope {
        let name = self.combo.as_ref().map(|c| c.read(cx).value(cx));
        self.parts.iter().find(|p| Some(&p.1) == name.as_ref()).map_or(Scope::Sections, |p| p.0)
    }

    /// Lets the form that this is in know of Enter, and draw itself anew for another choice.
    pub fn watch<T: EventEmitter<Confirmed>>(&self, cx: &mut Context<T>) -> Vec<Subscription> {
        let heard = |c: &Entity<Combo>| {
            [cx.subscribe(c, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)), cx.observe(c, |_, _, cx| cx.notify())]
        };
        self.combo.iter().flat_map(heard).collect()
    }

    pub fn view(&self) -> Option<Div> {
        self.combo.clone().map(|c| labelled("Apply to", c).flex_none())
    }
}
