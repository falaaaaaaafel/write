//! Text that is stretched until it fills a shape, as in a watermark.
use super::{Outline, Step, geometry::Contour};
use crate::fonts::Fonts;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Words {
    pub text: String,
    pub font: Arc<str>,
    pub bold: bool,
    pub italic: bool,
}

impl Words {
    /// The outline of the letters (GB-05). In a PDF file that Word wrote they take the whole width with the room beside
    /// them, and the height is one font size, down to the lowest letters.
    pub fn outline(&self, fonts: &mut Fonts) -> Outline {
        let own = fonts.named(&self.font, self.bold, self.italic);
        let mut steps = Vec::new();
        let mut x = 0.0;
        for c in self.text.chars() {
            let has = own.filter(|f| fonts.face(*f).has(c));
            let Some(id) = has.or_else(|| fonts.fallback(c, self.bold, self.italic)).or(own) else { continue };
            let face = fonts.face(id);
            let base = 1.0 - face.descent;
            let Some(glyph) = face.glyph(c) else { continue };
            steps.extend(face.outline(glyph).into_iter().map(|s| s.map(|a, up| (x + a, base - up))));
            x += face.font.glyph_metrics().h_advance(glyph.into()) / face.upem;
        }
        if x <= 0.0 || steps.is_empty() {
            return Outline::Free([].into());
        }
        let steps: Vec<Step> = steps.into_iter().map(|s| s.map(|a, b| (a / x, b))).collect();
        Outline::Free([Contour { steps, shade: Some(0.0), lined: true }].into())
    }
}
