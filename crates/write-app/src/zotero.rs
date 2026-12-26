//! Waits for a Zotero that runs on the same computer while the writer works with its windows.
use crate::{
    act::{Act, Do},
    desk::Stay,
    kit::{button, strong, tile},
    net::{self, Fault, Places},
    popup::{Question, Weight},
    size::px,
    theme::{floating, theme},
    window::Shell,
};
use async_channel::{Sender, unbounded};
use gpui::{Context, FocusHandle, IntoElement, Role, Task, Window, div, prelude::*};
use serde_json::{Value, json};
use write_doc::{Errand, Talk, Turn};

/// A talk with Zotero that goes on.
pub struct Talking {
    talk: Talk,
    /// To the thread that talks. Nothing means that there is no more to say.
    say: Sender<Option<Value>>,
    pub focus: FocusHandle,
    _hear: Task<()>,
    _stay: Stay,
}

/// What the thread that talks tells the window.
enum Heard {
    Said(Value),
    End(Result<(), Fault>),
}

/// What to do when nothing came of it.
fn why(fault: Fault) -> &'static str {
    match fault {
        Fault::Closed => {
            "Zotero is not open. Start it on this computer, and try again. If it is open, check that \
             Settings, Advanced allows other programs on this computer to communicate with it."
        }
        Fault::Busy => {
            "Zotero is still busy with another document. Close its open windows and try again. If that does not help, restart Zotero."
        }
        _ => "Zotero stopped answering, so the document stays as it was. Try again, or start Zotero anew.",
    }
}

impl Shell {
    /// Asks Zotero for something, and waits.
    pub(crate) fn ask_zotero(&mut self, errand: Errand, w: &mut Window, cx: &mut Context<Self>) {
        let Some((desk, _)) = self.desk.clone() else { return };
        let stay = desk.update(cx, |d, cx| d.stay(cx));
        let begun = desk.update(cx, |d, cx| d.show(false, cx, |s| s.talk_with_zotero(errand)));
        let talk = match begun {
            Ok(talk) => talk,
            Err(e) => return self.problem = Some(e.to_string().into()),
        };
        self.problem = None;
        let place = Places::of(cx).zotero;
        let (tell, heard) = unbounded();
        let (say, answers) = unbounded::<Option<Value>>();
        std::thread::spawn(move || {
            let done = net::talk(&place, errand, |said| {
                // Once nobody listens any more, it still has to come to its end.
                let sent = tell.send_blocking(Heard::Said(said.clone())).is_ok();
                let answer = if sent { answers.recv_blocking().ok() } else { None };
                answer.unwrap_or_else(|| net::give_up(&said))
            });
            let _ = tell.send_blocking(Heard::End(done));
        });
        let hear = cx.spawn_in(w, async move |me, cx| {
            while let Ok(heard) = heard.recv().await {
                let more = me.update_in(cx, |me, w, cx| match heard {
                    Heard::Said(said) => me.hear_zotero(&said, w, cx),
                    Heard::End(done) => me.part_from_zotero(done, w, cx),
                });
                if more.is_err() {
                    return;
                }
            }
        });
        let focus = cx.focus_handle();
        w.focus(&focus, cx);
        self.zotero = Some(Talking { talk, say, focus, _hear: hear, _stay: stay });
        cx.notify();
    }

    /// Hears what Zotero says next.
    fn hear_zotero(&mut self, said: &Value, w: &mut Window, cx: &mut Context<Self>) {
        let Some(z) = &mut self.zotero else { return };
        let answer = match z.talk.hear(said) {
            Turn::Say(answer) => Some(answer),
            Turn::Front => {
                w.activate_window();
                Some(Value::Null)
            }
            Turn::Show(range) => {
                if let Some((desk, _)) = &self.desk {
                    desk.update(cx, |d, cx| d.show(true, cx, |s| s.select(range.start, range.end)));
                }
                Some(Value::Null)
            }
            Turn::Ask { text, answers } => {
                w.activate_window();
                let weight = |i| if i == 0 { Weight::Main } else { Weight::Other };
                let answers = answers.all().iter().enumerate();
                let answers = answers.map(|(i, (name, n))| (*name, Act::TellZotero(*n), weight(i))).collect();
                self.question = Some(Question::new("Zotero Asks", text, answers, w, cx));
                return cx.notify();
            }
            Turn::Done => None,
        };
        // If the thread is gone, it has told why.
        let _ = z.say.try_send(answer);
    }

    /// Gives Zotero the answer to its question.
    pub(crate) fn tell_zotero(&mut self, answer: i64, w: &mut Window, cx: &mut Context<Self>) {
        self.question = None;
        if let Some(z) = &self.zotero {
            let _ = z.say.try_send(Some(json!(answer)));
            w.focus(&z.focus, cx);
        }
        cx.notify();
    }

    /// Zotero is through, or it never began.
    fn part_from_zotero(&mut self, done: Result<(), Fault>, w: &mut Window, cx: &mut Context<Self>) {
        let Some(z) = self.zotero.take() else { return };
        self.question = None;
        match (done, &self.desk) {
            (Ok(()), Some((desk, _))) => {
                desk.update(cx, |d, cx| d.edit(cx, |s| s.heed_zotero(&z.talk)));
            }
            (Err(fault), _) => self.problem = Some(why(fault).into()),
            _ => {}
        }
        self.leave(w, cx);
    }

    /// Stops to wait. The document stays as it is, whatever is done in the windows of Zotero from now on.
    pub(crate) fn leave_zotero(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.zotero = None;
        self.question = None;
        self.leave(w, cx);
    }

    /// What lies over the window meanwhile.
    pub(crate) fn waiting(&self) -> Option<impl IntoElement + use<>> {
        let z = self.zotero.as_ref()?;
        let t = theme();
        let stop =
            button("Stop Waiting", false).on_click(|_, w, cx| w.dispatch_action(Box::new(Do(Act::LeaveZotero)), cx));
        let text = "Go on in the window of Zotero. This document waits for it, and changes once you are done there.";
        let card = div()
            .id("zotero")
            .role(Role::Dialog)
            .aria_label("Waiting for Zotero")
            .aria_description(text)
            .debug_selector(|| "zotero".into())
            .track_focus(&z.focus)
            .occlude()
            .w(px(340.0))
            .p(px(24.0))
            .rounded(px(30.0))
            .bg(t.sheet)
            .shadow(floating())
            .flex()
            .flex_col()
            .items_center()
            .gap(px(12.0))
            .text_center()
            .child(tile("plugs-connected", t.rose, 46.0))
            .child(strong(div()).text_size(px(16.0)).line_height(px(22.0)).child("Waiting for Zotero"))
            .child(div().text_color(t.quiet).child(text))
            .child(div().pt(px(6.0)).child(stop));
        Some(card)
    }
}
