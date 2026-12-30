//! Local, explicit image import only. Never navigate to a URI found in an image.
use std::{
    io::{Cursor, Read},
    path::Path,
};
use zeroize::{Zeroize, Zeroizing};

pub type Scan = Result<Zeroizing<String>, &'static str>;
const INVALID: &str = "Choose a PNG or JPEG screenshot with one authenticator QR code.";
const TOO_BIG: &str = "Crop the image to the QR code and try again.";
const MAX_BYTES: u64 = 16 << 20;

pub fn file(path: &Path) -> Scan {
    let mut bytes = Zeroizing::new(Vec::new());
    std::fs::File::open(path)
        .map_err(|_| INVALID)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| INVALID)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(TOO_BIG);
    }
    let reader = image::ImageReader::new(Cursor::new(&*bytes))
        .with_guessed_format()
        .map_err(|_| INVALID)?;
    if !matches!(
        reader.format(),
        Some(image::ImageFormat::Png | image::ImageFormat::Jpeg)
    ) {
        return Err(INVALID);
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(96 << 20);
    let mut reader = reader;
    reader.limits(limits);
    let image = reader.decode().map_err(|_| INVALID)?;
    let (w, h) = (image.width() as usize, image.height() as usize);
    if w * h > 12_000_000 {
        image.into_bytes().zeroize();
        return Err(TOO_BIG);
    }
    let gray = Zeroizing::new(image.to_luma8().into_raw());
    image.into_bytes().zeroize();
    decode(w, h, &gray)
}

pub fn clipboard() -> Scan {
    let image = arboard::Clipboard::new()
        .and_then(|mut c| c.get_image())
        .map_err(|_| "Copy a QR code image to the clipboard first.")?;
    let bytes = Zeroizing::new(image.bytes.into_owned());
    let pixels = image.width.saturating_mul(image.height);
    if pixels > 12_000_000 || image.width > 8192 || image.height > 8192 || bytes.len() != pixels * 4
    {
        return Err(TOO_BIG);
    }
    let gray = Zeroizing::new(
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| {
                ((u32::from(p[0]) * 77 + u32::from(p[1]) * 150 + u32::from(p[2]) * 29) >> 8) as u8
            })
            .collect::<Vec<_>>(),
    );
    decode(image.width, image.height, &gray)
}

fn decode(w: usize, h: usize, gray: &[u8]) -> Scan {
    if w < 16 || h < 16 {
        return Err(INVALID);
    }
    let mut decoder = quircs::Quirc::default();
    let mut result = None;
    for code in decoder.identify(w, h, gray).flatten() {
        let Ok(data) = code.decode() else { continue };
        let payload = Zeroizing::new(data.payload);
        let Ok(value) = std::str::from_utf8(&payload) else {
            continue;
        };
        if !valid(value) {
            continue;
        }
        if result.is_some() {
            return Err("Crop the screenshot to a single authenticator QR code.");
        }
        result = Some(Zeroizing::new(value.to_owned()));
    }
    result.ok_or(INVALID)
}

fn valid(value: &str) -> bool {
    if value.len() > 4096
        || !value.starts_with("otpauth://totp/")
        || value.chars().any(char::is_control)
    {
        return false;
    }
    let Ok(url) = url::Url::parse(value) else {
        return false;
    };
    let mut secrets = 0;
    for (key, param) in url.query_pairs() {
        match key.as_ref() {
            "secret" => {
                secrets += 1;
                if !param
                    .trim_end_matches('=')
                    .bytes()
                    .all(|c| c.is_ascii_alphabetic() || (b'2'..=b'7').contains(&c))
                {
                    return false;
                }
            }
            "period" if !param.parse::<u32>().is_ok_and(|n| (1..=300).contains(&n)) => {
                return false;
            }
            "digits" if !matches!(&*param, "6" | "7" | "8") => return false,
            "algorithm"
                if !matches!(
                    param.to_ascii_uppercase().as_str(),
                    "SHA1" | "SHA256" | "SHA512"
                ) =>
            {
                return false;
            }
            _ => (),
        }
    }
    if secrets != 1 {
        return false;
    }
    let Ok(mut totp) = value.parse::<bitwarden_vault::Totp>() else {
        return false;
    };
    let valid = !totp.secret.is_empty();
    totp.secret.zeroize();
    valid
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_one_synthetic_setup_code_from_a_png() {
        let uri = "otpauth://totp/Example:demo?secret=JBSWY3DPEHPK3PXP&issuer=Example";
        let qr = qrcode::QrCode::new(uri).unwrap();
        let width = (qr.width() + 8) as u32 * 6;
        let image = image::GrayImage::from_fn(width, width, |x, y| {
            let point = ((x / 6) as usize, (y / 6) as usize);
            let inner = 4..4 + qr.width();
            let dark = inner.contains(&point.0)
                && inner.contains(&point.1)
                && qr[(point.0 - 4, point.1 - 4)] == qrcode::Color::Dark;
            image::Luma([if dark { 0 } else { 255 }])
        });
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("synthetic.png");
        image.save(&path).unwrap();
        assert_eq!(file(&path).unwrap().as_str(), uri);
    }
    #[test]
    fn accepts_only_totp() {
        let uri = "otpauth://totp/Synthetic?secret=JBSWY3DPEHPK3PXP";
        assert!(valid(uri));
        for bad in [
            "&period=0",
            "&secret=JBSWY3DPEHPK3PXP",
            "&digits=42",
            "&algorithm=unknown",
        ] {
            assert!(!valid(&format!("{uri}{bad}")));
        }
        assert!(!valid("https://example.org"));
        assert!(!valid(&uri.replace("/totp/", "/hotp/")));
    }
}
