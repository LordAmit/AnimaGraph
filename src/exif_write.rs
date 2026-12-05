//! Camera information (EXIF) for a saved picture: the photo's own block,
//! rebuilt to fit the new file. The picture is saved upright and resized, so
//! the orientation is set to normal and the size to the new one; the camera
//! maker's private notes and the old preview picture are left out, and the
//! location is kept only when asked.

use std::sync::Arc;

use crate::exif::Reader;

/// The photo's EXIF block and what to keep of it.
#[derive(Clone, Debug)]
pub struct Metadata {
    pub raw: Arc<Vec<u8>>,
    pub location: bool,
}

impl Metadata {
    /// The block for a saved picture of `w` x `h` pixels.
    pub fn for_size(&self, w: u32, h: u32) -> Option<Vec<u8>> {
        rebuild(&self.raw, self.location, (w, h))
    }
}

const EXIF_IFD: u16 = 0x8769;
const GPS_IFD: u16 = 0x8825;
const ORIENTATION: u16 = 0x0112;
const SOFTWARE: u16 = 0x0131;
const WIDTH: u16 = 0xA002;
const HEIGHT: u16 = 0xA003;

/// Kept from the main directory (the rest describes the original file).
const MAIN_TAGS: [u16; 6] = [0x010E, 0x010F, 0x0110, 0x0132, 0x013B, 0x8298];
/// Left out of the Exif directory: maker notes (private, tied to the
/// original file), the link to another directory, and places on the
/// original picture.
const EXIF_DROP: [u16; 4] = [0x927C, 0xA005, 0x9214, 0xA214];

/// One directory entry: tag, type, count, and the value's bytes in the
/// block's byte order.
struct Entry {
    tag: u16,
    typ: u16,
    count: u32,
    data: Vec<u8>,
}

/// The rebuilt block (TIFF, without the "Exif" mark), or `None` when the
/// original cannot be read.
pub fn rebuild(raw: &[u8], location: bool, (w, h): (u32, u32)) -> Option<Vec<u8>> {
    let d = raw.strip_prefix(b"Exif\0\0").unwrap_or(raw);
    let le = match d.get(..4)? {
        [b'I', b'I', 42, 0] => true,
        [b'M', b'M', 0, 42] => false,
        _ => return None,
    };
    let r = Reader { d, le };
    let short = |v: u16| if le { v.to_le_bytes().to_vec() } else { v.to_be_bytes().to_vec() };
    let long = |v: u32| if le { v.to_le_bytes().to_vec() } else { v.to_be_bytes().to_vec() };

    // Every entry of a directory, with its value; pointers to other
    // directories are noted rather than copied.
    let read = |at: usize| {
        let mut out = Vec::new();
        let mut links = Vec::new();
        r.entries(at, &mut |tag, typ, count, field| {
            if tag == EXIF_IFD || tag == GPS_IFD {
                if let Some(p) = r.u32(field) {
                    links.push((tag, p as usize));
                }
            } else if let Some(data) = r.bytes(typ, count, field) {
                out.push(Entry { tag, typ, count, data: data.to_vec() });
            }
        });
        (out, links)
    };

    let (main_all, links) = read(r.u32(4)? as usize);
    let mut main: Vec<Entry> = main_all.into_iter().filter(|e| MAIN_TAGS.contains(&e.tag)).collect();
    main.push(Entry { tag: ORIENTATION, typ: 3, count: 1, data: short(1) });
    let software = b"Animagraph\0".to_vec();
    main.push(Entry { tag: SOFTWARE, typ: 2, count: software.len() as u32, data: software });

    let link = |tag: u16| links.iter().find(|(t, _)| *t == tag).map(|(_, p)| *p);
    let mut exif: Vec<Entry> = link(EXIF_IFD)
        .map(|p| read(p).0)
        .unwrap_or_default()
        .into_iter()
        .filter(|e| !EXIF_DROP.contains(&e.tag) && e.tag != WIDTH && e.tag != HEIGHT)
        .collect();
    exif.push(Entry { tag: WIDTH, typ: 4, count: 1, data: long(w) });
    exif.push(Entry { tag: HEIGHT, typ: 4, count: 1, data: long(h) });
    let gps: Vec<Entry> = match (location, link(GPS_IFD)) {
        (true, Some(p)) => read(p).0,
        _ => Vec::new(),
    };

    // Lay out: header, main directory and its values, Exif directory and
    // its values, then the location directory.
    let size = |n: usize| 2 + 12 * n + 4;
    let values = |es: &[Entry]| es.iter().filter(|e| e.data.len() > 4).map(|e| e.data.len().div_ceil(2) * 2).sum::<usize>();
    let main_n = main.len() + 1 + usize::from(!gps.is_empty());
    let main_at = 8;
    let exif_at = main_at + size(main_n) + values(&main);
    let gps_at = exif_at + size(exif.len()) + values(&exif);
    main.push(Entry { tag: EXIF_IFD, typ: 4, count: 1, data: long(exif_at as u32) });
    if !gps.is_empty() {
        main.push(Entry { tag: GPS_IFD, typ: 4, count: 1, data: long(gps_at as u32) });
    }

    let mut out = if le { b"II*\0".to_vec() } else { b"MM\0*".to_vec() };
    out.extend(long(main_at as u32));
    let mut dirs = vec![(main, main_at), (exif, exif_at)];
    if !gps.is_empty() {
        dirs.push((gps, gps_at));
    }
    for (mut dir, at) in dirs {
        dir.sort_by_key(|e| e.tag);
        debug_assert_eq!(out.len(), at);
        let mut extra = at + size(dir.len());
        let mut tail = Vec::new();
        out.extend(short(dir.len() as u16));
        for e in dir.iter() {
            out.extend(short(e.tag));
            out.extend(short(e.typ));
            out.extend(long(e.count));
            if e.data.len() <= 4 {
                let mut field = e.data.clone();
                field.resize(4, 0);
                out.extend(field);
            } else {
                out.extend(long(extra as u32));
                tail.extend(&e.data);
                if e.data.len() % 2 == 1 {
                    tail.push(0);
                }
                extra += e.data.len().div_ceil(2) * 2;
            }
        }
        out.extend(long(0));
        out.extend(tail);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exif::{Field, parse};
    use std::path::Path;

    /// Orientation and saved size, read back from a block.
    fn orientation_and_size(block: &[u8]) -> (Option<u16>, Option<(u32, u32)>, bool) {
        let r = Reader { d: block, le: &block[..2] == b"II" };
        let (mut orient, mut exif, mut gps) = (None, None, false);
        r.entries(r.u32(4).unwrap() as usize, &mut |tag, _, _, at| match tag {
            ORIENTATION => orient = r.u16(at),
            EXIF_IFD => exif = r.u32(at),
            GPS_IFD => gps = true,
            _ => {}
        });
        let (mut w, mut h) = (None, None);
        r.entries(exif.unwrap() as usize, &mut |tag, _, _, at| match tag {
            WIDTH => w = r.u32(at),
            HEIGHT => h = r.u32(at),
            _ => {}
        });
        (orient, w.zip(h), gps)
    }

    #[test]
    fn the_iphone_photo_keeps_its_camera_info_and_drops_location_unless_asked() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../reference/IMG_6740.JPG");
        let Some(raw) = crate::exif::read_raw(&p) else { return };
        let before = parse(&raw).unwrap();
        for location in [false, true] {
            let block = rebuild(&raw, location, (1080, 1440)).unwrap();
            let after = parse(&block).unwrap();
            for f in Field::ALL {
                assert_eq!(after.text(f), before.text(f), "{f:?}");
            }
            // This photo has no location saved, so there is none to keep.
            assert_eq!(orientation_and_size(&block), (Some(1), Some((1080, 1440)), false));
            // Much smaller: no maker notes or preview picture.
            assert!(block.len() < raw.len(), "{} vs {}", block.len(), raw.len());
        }
    }

    #[test]
    fn the_location_is_kept_only_when_asked() {
        // Main directory: a link to an (empty) Exif directory and to a
        // location directory holding "N" (northern latitude).
        let mut d = b"II*\0".to_vec();
        d.extend(8u32.to_le_bytes());
        let entry = |tag: u16, typ: u16, count: u32, value: [u8; 4]| {
            let mut e = tag.to_le_bytes().to_vec();
            e.extend(typ.to_le_bytes());
            e.extend(count.to_le_bytes());
            e.extend(value);
            e
        };
        let (exif_at, gps_at) = (8 + 2 + 24 + 4, 8 + 2 + 24 + 4 + 6);
        d.extend(2u16.to_le_bytes());
        d.extend(entry(EXIF_IFD, 4, 1, (exif_at as u32).to_le_bytes()));
        d.extend(entry(GPS_IFD, 4, 1, (gps_at as u32).to_le_bytes()));
        d.extend(0u32.to_le_bytes());
        d.extend(0u16.to_le_bytes());
        d.extend(0u32.to_le_bytes());
        d.extend(1u16.to_le_bytes());
        d.extend(entry(0x0001, 2, 2, *b"N\0\0\0"));
        d.extend(0u32.to_le_bytes());
        let kept = rebuild(&d, true, (10, 10)).unwrap();
        assert!(orientation_and_size(&kept).2);
        // The "N" survives in the rebuilt location directory.
        assert!(kept.windows(2).any(|w| w == b"N\0"));
        assert!(!orientation_and_size(&rebuild(&d, false, (10, 10)).unwrap()).2);
    }

    #[test]
    fn a_saved_jpeg_and_png_carry_the_block() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../reference/IMG_6740.JPG");
        let Some(raw) = crate::exif::read_raw(&p) else { return };
        let meta = Metadata { raw: Arc::new(raw), location: false };
        let img = image::RgbaImage::from_pixel(40, 30, image::Rgba([90, 120, 150, 255]));
        let dir = std::env::temp_dir().join(format!("animagraph_exif_write_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut formats = vec![(crate::export::Format::Jpeg, "a.jpg"), (crate::export::Format::Png, "a.png")];
        if cfg!(target_os = "macos") {
            formats.push((crate::export::Format::Heif, "a.heic"));
        }
        for (format, name) in formats {
            let target = dir.join(name);
            crate::export::save_still_with(format, &img, &target, meta.for_size(40, 30).as_deref()).unwrap();
            let raw = if format == crate::export::Format::Heif {
                crate::raw::decode_with_exif(&target).unwrap().1
            } else {
                crate::exif::read_raw(&target)
            };
            let e = parse(&raw.unwrap_or_else(|| panic!("{name} has no EXIF"))).unwrap();
            assert_eq!(e.text(Field::Camera).as_deref(), Some("iPhone 15 Pro Max"), "{name}");
            assert_eq!(e.text(Field::Shutter).as_deref(), Some("1/100s"), "{name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
