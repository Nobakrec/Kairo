//! Kairo: a PDF attachment shown in the viewer, read once and drawn a page
//! at a time on the processor by hayro. Only the file's bytes are kept
//! while it's open; each page is drawn when it's shown, at the width it
//! shows at, and let go of when another is.

use std::sync::Arc;

use hayro::{
    PixmapSettings, RenderCache, RenderSettings, hayro_interpret::InterpreterSettings,
    hayro_syntax::Pdf, vello_cpu::color::palette::css::WHITE,
};

use crate::chat::{Picture, Pixels};

/// The most a PDF is downloaded to.
pub const MOST_BYTES: usize = 64 * 1024 * 1024;

/// A page's tallest drawing, in pixels, whatever the width asked.
const TALLEST: f32 = 8_000.0;

/// An open PDF: its parsed file and how many pages it has.
pub struct Document {
    pdf: Pdf,
    pub pages: usize,
}

impl std::fmt::Debug for Document {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Document {{ pages: {} }}", self.pages)
    }
}

impl Document {
    /// The PDF in `data`; none when it isn't one, is locked with a
    /// password, or has no pages.
    pub fn open(data: Vec<u8>) -> Option<Arc<Self>> {
        let pdf = Pdf::new(data).ok()?;
        let pages = pdf.pages().len();
        (pages > 0).then(|| Arc::new(Self { pdf, pages }))
    }

    /// Page `index`, counted from 0, drawn `width` pixels wide on white;
    /// a very tall page narrower, so it stays under [`TALLEST`].
    pub fn page(&self, index: usize, width: u32) -> Option<Picture> {
        let page = self.pdf.pages().get(index)?;
        let (page_width, page_height) = page.render_dimensions();
        if !(page_width > 0.0 && page_height > 0.0) {
            return None;
        }
        let scale = (width.max(1) as f32 / page_width).min(TALLEST / page_height);
        let pixmap = hayro::render(
            page,
            &RenderCache::new(),
            &InterpreterSettings::default(),
            &RenderSettings::default(),
            &PixmapSettings {
                x_scale: scale,
                y_scale: scale,
                bg_color: WHITE,
            },
        );
        let (width, height) = (u32::from(pixmap.width()), u32::from(pixmap.height()));
        if width == 0 || height == 0 {
            return None;
        }
        // On white every pixel is opaque, so premultiplied is straight.
        let rgba = pixmap.data_as_u8_slice().to_vec();
        Some(Picture {
            width,
            height,
            rgba: Pixels::new(width, height, rgba),
            animation: None,
        })
    }
}

/// Whether an attachment named `name` is a PDF.
pub fn is_pdf(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("pdf"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-page PDF, 200 by 100 points, with a black square on it.
    fn square() -> Vec<u8> {
        let content = "0 0 0 rg 50 25 50 50 re f";
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R >>".to_owned(),
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ),
        ];
        let mut pdf = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            pdf.extend(format!("{} 0 obj\n{object}\nendobj\n", index + 1).bytes());
        }
        let xref = pdf.len();
        pdf.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
        for offset in offsets {
            pdf.extend(format!("{offset:010} 00000 n \n").bytes());
        }
        pdf.extend(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objects.len() + 1
            )
            .bytes(),
        );
        pdf
    }

    #[test]
    fn a_page_is_drawn_at_the_width_asked_on_white() {
        let document = Document::open(square()).unwrap();
        assert_eq!(document.pages, 1);
        let page = document.page(0, 400).unwrap();
        assert_eq!((page.width, page.height), (400, 200));
        let rgba = page.rgba.straight_rgba();
        let at = |x: u32, y: u32| {
            let i = ((y * page.width + x) * 4) as usize;
            [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
        };
        assert_eq!(at(10, 10), [255, 255, 255, 255], "white ground");
        assert_eq!(at(150, 100), [0, 0, 0, 255], "the square");
        assert!(document.page(1, 400).is_none());
    }

    #[test]
    fn only_pdfs_open() {
        assert!(Document::open(b"not a pdf".to_vec()).is_none());
        assert!(is_pdf("Notes.PDF") && is_pdf("a.b.pdf"));
        assert!(!is_pdf("pdf") && !is_pdf("photo.png"));
    }
}
