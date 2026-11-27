//! QR codes rendered on the server as SVG (pure Rust `qrcode` crate).

use qrcode::render::svg;
use qrcode::{EcLevel, QrCode};

/// SVG markup of a QR code for `text` (scales to its container, quiet zone included).
pub fn svg(text: &str) -> String {
    match QrCode::with_error_correction_level(text.as_bytes(), EcLevel::M) {
        Ok(code) => code
            .render::<svg::Color>()
            .min_dimensions(200, 200)
            .dark_color(svg::Color("#111114"))
            .light_color(svg::Color("#ffffff"))
            .quiet_zone(true)
            .build()
            .replacen("<?xml version=\"1.0\" standalone=\"yes\"?>", "", 1),
        Err(_) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn renders_svg() {
        let s = super::svg("https://munsif.im/j/abc");
        assert!(s.starts_with("<svg"));
        assert!(s.contains("viewBox") || s.contains("width"));
        assert!(!s.contains("<?xml"));
    }
}
