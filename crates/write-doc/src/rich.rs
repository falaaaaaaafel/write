//! Text of which some parts look like something by themselves.
use crate::model::Props;

/// Text with the look of each of its parts. Parts beside each other never look the same.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rich(Vec<(String, Props)>);

impl Rich {
    pub fn plain(text: &str) -> Rich {
        let mut out = Rich::default();
        out.add(text, &Props::default());
        out
    }

    pub fn parts(&self) -> &[(String, Props)] {
        &self.0
    }

    pub fn text(&self) -> String {
        self.0.iter().map(|p| p.0.as_str()).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn letters(&self) -> impl Iterator<Item = (char, &Props)> {
        self.0.iter().flat_map(|(text, look)| text.chars().map(move |c| (c, look)))
    }

    pub fn push(&mut self, letter: char, look: &Props) {
        match self.0.last_mut() {
            Some(last) if last.1 == *look => last.0.push(letter),
            _ => self.0.push((letter.into(), look.clone())),
        }
    }

    pub fn add(&mut self, text: &str, look: &Props) {
        match self.0.last_mut() {
            _ if text.is_empty() => {}
            Some(last) if last.1 == *look => last.0.push_str(text),
            _ => self.0.push((text.into(), look.clone())),
        }
    }

    pub fn join(&mut self, other: &Rich) {
        other.0.iter().for_each(|(text, look)| self.add(text, look));
    }

    /// Without the blanks around it.
    pub fn trimmed(self) -> Rich {
        let text = self.text();
        let before = text.chars().take_while(|c| c.is_whitespace()).count();
        let length = text.trim().chars().count();
        let mut out = Rich::default();
        self.letters().skip(before).take(length).for_each(|(c, look)| out.push(c, look));
        out
    }
}
