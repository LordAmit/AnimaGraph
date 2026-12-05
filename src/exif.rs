//! Camera information saved in a photo (EXIF): camera, lens, focal length,
//! aperture, shutter speed, ISO and date. Read from JPEG, PNG and WebP files,
//! and from RAW and HEIC files through the JPEG macOS develops them into.

use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Exif {
    pub make: Option<String>,
    pub model: Option<String>,
    pub lens: Option<String>,
    pub focal_mm: Option<f32>,
    /// Focal length for a 35 mm (full frame) camera.
    pub focal_35: Option<u32>,
    pub aperture: Option<f32>,
    pub seconds: Option<f64>,
    pub iso: Option<u32>,
    /// "2024:06:01 12:34:56"
    pub date: Option<String>,
}

/// One piece of camera information that can be shown in the caption.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Field {
    Camera,
    Lens,
    FocalLength,
    Aperture,
    Shutter,
    Iso,
    Date,
}

impl Field {
    pub const ALL: [Field; 7] =
        [Field::Camera, Field::Lens, Field::FocalLength, Field::Aperture, Field::Shutter, Field::Iso, Field::Date];

    pub fn label(self) -> &'static str {
        match self {
            Field::Camera => "Camera",
            Field::Lens => "Lens",
            Field::FocalLength => "Focal length",
            Field::Aperture => "Aperture",
            Field::Shutter => "Shutter speed",
            Field::Iso => "ISO",
            Field::Date => "Date",
        }
    }
}

impl Exif {
    /// The text for one field, when the photo has it.
    pub fn text(&self, f: Field) -> Option<String> {
        match f {
            Field::Camera => {
                let model = self.model.as_deref()?.trim();
                let make = self.make.as_deref().unwrap_or("").trim();
                let make = make.trim_end_matches(" CORPORATION").trim_end_matches(" Corporation");
                let same = model.to_lowercase().starts_with(&make.to_lowercase());
                Some(if make.is_empty() || same || make.eq_ignore_ascii_case("apple") {
                    model.to_string()
                } else {
                    format!("{make} {model}")
                })
            }
            Field::Lens => self.lens.clone(),
            Field::FocalLength => {
                let mm = self.focal_mm?;
                let own = format!("{}mm", crate::slider::text((mm * 10.0).round() as f64 / 10.0));
                match self.focal_35 {
                    Some(e) if (e as f32 - mm).abs() >= 1.0 => Some(format!("{own} ({e}mm full-frame)")),
                    _ => Some(own),
                }
            }
            Field::Aperture => self.aperture.map(|f| format!("f/{}", crate::slider::text((f * 10.0).round() as f64 / 10.0))),
            Field::Shutter => self.seconds.map(shutter),
            Field::Iso => self.iso.map(|i| format!("ISO {i}")),
            Field::Date => self.date.as_deref().and_then(|d| d.get(..10)).map(|d| d.replace(':', "-")),
        }
    }

    /// The chosen fields that the photo has, in order, on one line.
    #[cfg(test)]
    pub fn line(&self, on: &[bool; 7]) -> String {
        Field::ALL.iter().zip(on).filter(|(_, on)| **on).filter_map(|(f, _)| self.text(*f)).collect::<Vec<_>>().join("  ·  ")
    }
}

/// "1/250s", "1/8s", "0.6s", "2s".
fn shutter(t: f64) -> String {
    if t <= 0.0 {
        return "0s".into();
    }
    if t < 0.4 {
        format!("1/{}s", (1.0 / t).round())
    } else {
        format!("{}s", crate::slider::text((t * 10.0).round() / 10.0))
    }
}

/// The camera information of a photo file, when it has some.
#[cfg(test)]
pub fn read(path: &Path) -> Option<Exif> {
    parse(&read_raw(path)?)
}

/// The EXIF block of a photo file as stored (a TIFF structure).
pub fn read_raw(path: &Path) -> Option<Vec<u8>> {
    use image::ImageDecoder;
    let mut decoder = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.into_decoder().ok()?;
    let raw = decoder.exif_metadata().ok()??;
    Some(raw.strip_prefix(b"Exif\0\0").map(<[u8]>::to_vec).unwrap_or(raw))
}

/// Parse an EXIF block (a TIFF structure, with or without the "Exif" mark).
pub fn parse(data: &[u8]) -> Option<Exif> {
    let d = data.strip_prefix(b"Exif\0\0").unwrap_or(data);
    let le = match d.get(..4)? {
        [b'I', b'I', 42, 0] => true,
        [b'M', b'M', 0, 42] => false,
        _ => return None,
    };
    let r = Reader { d, le };
    let mut e = Exif::default();
    let ifd0 = r.u32(4)? as usize;
    let mut exif_ifd = None;
    r.entries(ifd0, &mut |tag, typ, count, at| match tag {
        0x010F => e.make = r.ascii(typ, count, at),
        0x0110 => e.model = r.ascii(typ, count, at),
        0x8769 => exif_ifd = r.number(typ, at).map(|v| v as usize),
        _ => {}
    });
    if let Some(ifd) = exif_ifd {
        r.entries(ifd, &mut |tag, typ, count, at| match tag {
            0x829A => e.seconds = r.number(typ, at),
            0x829D => e.aperture = r.number(typ, at).map(|v| v as f32),
            0x8827 => e.iso = r.number(typ, at).map(|v| v as u32),
            0x9003 => e.date = r.ascii(typ, count, at),
            0x920A => e.focal_mm = r.number(typ, at).map(|v| v as f32),
            0xA405 => e.focal_35 = r.number(typ, at).map(|v| v as u32).filter(|v| *v > 0),
            0xA434 => e.lens = r.ascii(typ, count, at),
            _ => {}
        });
    }
    (e != Exif::default()).then_some(e)
}

/// Reads numbers and directories of a TIFF block in its own byte order.
pub(crate) struct Reader<'a> {
    pub d: &'a [u8],
    pub le: bool,
}

impl Reader<'_> {
    pub fn u16(&self, at: usize) -> Option<u16> {
        let b: [u8; 2] = self.d.get(at..at + 2)?.try_into().ok()?;
        Some(if self.le { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) })
    }

    pub fn u32(&self, at: usize) -> Option<u32> {
        let b: [u8; 4] = self.d.get(at..at + 4)?.try_into().ok()?;
        Some(if self.le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) })
    }

    /// Each entry of the directory at `at`: tag, type, count and where its
    /// value field is.
    pub fn entries(&self, at: usize, f: &mut dyn FnMut(u16, u16, u32, usize)) {
        let Some(n) = self.u16(at) else { return };
        for i in 0..n.min(500) as usize {
            let e = at + 2 + i * 12;
            if let (Some(tag), Some(typ), Some(count)) = (self.u16(e), self.u16(e + 2), self.u32(e + 4)) {
                f(tag, typ, count, e + 8);
            }
        }
    }

    /// The bytes of a value of any type, wherever they are stored.
    pub fn bytes(&self, typ: u16, count: u32, at: usize) -> Option<&[u8]> {
        let unit = match typ {
            1 | 2 | 6 | 7 => 1,
            3 | 8 => 2,
            4 | 9 | 11 => 4,
            5 | 10 | 12 => 8,
            _ => return None,
        };
        let len = unit * count as usize;
        let start = if len <= 4 { at } else { self.u32(at)? as usize };
        self.d.get(start..start.checked_add(len)?)
    }

    /// A text value (type 2); stored in place when 4 bytes or fewer.
    fn ascii(&self, typ: u16, count: u32, at: usize) -> Option<String> {
        if typ != 2 {
            return None;
        }
        let start = if count <= 4 { at } else { self.u32(at)? as usize };
        let bytes = self.d.get(start..start.checked_add(count as usize)?)?;
        let s = String::from_utf8_lossy(bytes).trim_end_matches('\0').trim().to_string();
        (!s.is_empty()).then_some(s)
    }

    /// A number: short (3), long (4) or fraction (5, 10).
    fn number(&self, typ: u16, at: usize) -> Option<f64> {
        match typ {
            3 => self.u16(at).map(f64::from),
            4 => self.u32(at).map(f64::from),
            5 | 10 => {
                let off = self.u32(at)? as usize;
                let (n, d) = (self.u32(off)?, self.u32(off.checked_add(4)?)?);
                let (n, d) = if typ == 10 { (n as i32 as f64, d as i32 as f64) } else { (n as f64, d as f64) };
                (d != 0.0).then(|| n / d)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small little-endian EXIF block.
    fn sample() -> Vec<u8> {
        let entry = |tag: u16, typ: u16, count: u32, value: u32| {
            let mut e = tag.to_le_bytes().to_vec();
            e.extend(typ.to_le_bytes());
            e.extend(count.to_le_bytes());
            e.extend(value.to_le_bytes());
            e
        };
        let mut d = b"II*\0".to_vec();
        d.extend(8u32.to_le_bytes());
        // IFD0 at 8: make, model, pointer to the Exif directory; values after it.
        let ifd0_end = 8 + 2 + 12 * 3 + 4;
        let (make, model) = (b"SONY\0".to_vec(), b"ILCE-7M3\0".to_vec());
        let (make_at, model_at) = (ifd0_end, ifd0_end + make.len());
        let exif_at = model_at + model.len();
        d.extend(3u16.to_le_bytes());
        d.extend(entry(0x010F, 2, make.len() as u32, make_at as u32));
        d.extend(entry(0x0110, 2, model.len() as u32, model_at as u32));
        d.extend(entry(0x8769, 4, 1, exif_at as u32));
        d.extend(0u32.to_le_bytes());
        d.extend(&make);
        d.extend(&model);
        // Exif directory: 1/250 s, f/1.8, ISO 100, 35 mm, lens name.
        let values_at = exif_at + 2 + 12 * 5 + 4;
        let lens = b"FE 35mm F1.8\0".to_vec();
        d.extend(5u16.to_le_bytes());
        d.extend(entry(0x829A, 5, 1, values_at as u32));
        d.extend(entry(0x829D, 5, 1, values_at as u32 + 8));
        d.extend(entry(0x8827, 3, 1, 100));
        d.extend(entry(0x920A, 5, 1, values_at as u32 + 16));
        d.extend(entry(0xA434, 2, lens.len() as u32, values_at as u32 + 24));
        d.extend(0u32.to_le_bytes());
        for (a, b) in [(1u32, 250u32), (18, 10), (35, 1)] {
            d.extend(a.to_le_bytes());
            d.extend(b.to_le_bytes());
        }
        d.extend(&lens);
        d
    }

    #[test]
    fn camera_lens_and_settings_are_read() {
        let mut data = b"Exif\0\0".to_vec();
        data.extend(sample());
        let e = parse(&data).unwrap();
        assert_eq!(e.line(&[true; 7]), "SONY ILCE-7M3  ·  FE 35mm F1.8  ·  35mm  ·  f/1.8  ·  1/250s  ·  ISO 100");
        let some = [false, false, false, true, true, false, false];
        assert_eq!(e.line(&some), "f/1.8  ·  1/250s");
    }

    #[test]
    fn phone_names_and_small_values_read_well() {
        let e = Exif {
            make: Some("Apple".into()),
            model: Some("iPhone 15 Pro Max".into()),
            focal_mm: Some(2.22),
            focal_35: Some(13),
            seconds: Some(0.8),
            date: Some("2025:11:14 18:02:11".into()),
            ..Exif::default()
        };
        assert_eq!(e.text(Field::Camera).unwrap(), "iPhone 15 Pro Max");
        assert_eq!(e.text(Field::FocalLength).unwrap(), "2.2mm (13mm full-frame)");
        assert_eq!(e.text(Field::Shutter).unwrap(), "0.8s");
        assert_eq!(e.text(Field::Date).unwrap(), "2025-11-14");
        assert_eq!(e.text(Field::Lens), None);
        assert_eq!(shutter(1.0 / 8.0), "1/8s");
    }

    #[test]
    fn broken_blocks_give_nothing_and_do_not_crash() {
        assert_eq!(parse(b"nonsense"), None);
        let full = sample();
        for n in 0..full.len() {
            let _ = parse(&full[..n]);
        }
    }

    /// The iPhone photo in reference/, when it is there.
    #[test]
    fn reference_iphone_photo() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../reference/IMG_6740.JPG");
        if !p.exists() {
            return;
        }
        let e = read(&p).expect("the photo has EXIF");
        assert_eq!(e.text(Field::Camera).as_deref(), Some("iPhone 15 Pro Max"));
        assert_eq!(e.text(Field::Aperture).as_deref(), Some("f/2.2"));
        assert_eq!(e.text(Field::Shutter).as_deref(), Some("1/100s"));
        assert!(e.text(Field::Lens).unwrap().contains("iPhone 15 Pro Max"));
    }

    /// A HEIC photo keeps its camera information through macOS's converter.
    #[cfg(target_os = "macos")]
    #[test]
    fn reference_heic_photo() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../reference/IMG_6968.HEIC");
        if !p.exists() {
            return;
        }
        let (_, raw) = crate::raw::decode_with_exif(&p).unwrap();
        let e = parse(&raw.expect("the HEIC photo has EXIF")).unwrap();
        assert_eq!(e.text(Field::Camera).as_deref(), Some("iPhone 15 Pro Max"));
        assert!(e.text(Field::Aperture).is_some() && e.text(Field::Shutter).is_some());
    }
}
