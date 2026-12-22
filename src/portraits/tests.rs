use super::*;
use crate::pack::tests::{keys, pack_file, xor};
use std::io::Cursor;
use std::path::PathBuf;

/// A grey ramp, 6 bits a colour.
fn grey() -> Vec<u8> {
    (0..=255_u8).flat_map(|n| [n / 4; 3]).collect()
}

/// A picture whose bottom row has colour 252 and the rest colour 4.
fn picture() -> Vec<u8> {
    let mut data = vec![70, 0, 70, 0, 0, 0, 0, 0, 0];
    data.extend([252; SIZE]);
    data.extend([4; SIZE * (SIZE - 1)]);
    data
}

fn read(entries: &[(&str, Vec<u8>)]) -> Portraits {
    let entries: Vec<_> = entries.iter().map(|(n, d)| (*n, false, xor(d))).collect();
    Portraits::read(&mut Pack::open(Cursor::new(pack_file(&entries)), keys()).unwrap())
}

#[test]
fn the_games_pictures_stand_upright() {
    let mut cut = picture();
    cut.pop();
    let all = read(&[
        ("TRUERGB.PAL", grey()),
        ("MP001.BMP", picture()),
        ("FP002.BMP", picture()),
        ("NP033.BMP", picture()),
        ("MP003.BMP", cut),
    ]);
    let first = all.picture(1, 1).unwrap();
    assert_eq!(first.len(), SIZE * SIZE);
    assert_eq!((first[0], first[SIZE * SIZE - 1]), ([4; 3], [255; 3]));
    assert!(all.picture(2, 2).is_some() && all.npc_picture(33).is_some());
    for (sex, number) in [(2, 1), (1, 0), (1, 3), (1, 41), (1, 42), (1, 255)] {
        assert!(all.picture(sex, number).is_none(), "{sex} {number}");
    }
    assert!(all.npc_picture(0).is_none());
}

#[test]
fn no_palette_no_pictures() {
    assert!(read(&[("MP001.BMP", picture())]).picture(1, 1).is_none());
    let short = read(&[("MP001.BMP", picture()), ("TRUERGB.PAL", vec![0; 700])]);
    assert!(short.picture(1, 1).is_none());
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_mods_pictures_go_by_their_line() {
    let name = format!("grimscribe-portraits-{}", std::process::id());
    let scratch = Scratch(std::env::temp_dir().join(name));
    let dir = scratch.0.join("mods").join("portraits");
    fs::create_dir_all(&dir).unwrap();
    let mut wide = image::RgbaImage::from_pixel(300, 100, image::Rgba([200, 100, 50, 255]));
    wide.put_pixel(0, 0, image::Rgba([0, 0, 0, 0]));
    wide.save(dir.join("sun.png")).unwrap();
    fs::write(dir.join("broken.bmp"), b"BM nothing").unwrap();
    fs::write(
        scratch.0.join("outside.png"),
        fs::read(dir.join("sun.png")).unwrap(),
    )
    .unwrap();
    let list = "\u{FEFF}# a comment\r\ngone.png\r\nsun.png\r\nbroken.bmp\r\n../../outside.png\r\n";
    fs::write(dir.join("slots.txt"), list).unwrap();

    let mut all = Portraits::default();
    all.add_custom(&scratch.0);
    let custom: Vec<_> = all.custom().collect();
    assert_eq!(custom, [(43, "sun.png")]);
    let sun = all.picture(2, 43).unwrap();
    assert_eq!(
        (sun.len(), sun[SIZE * 35 + 35]),
        (SIZE * SIZE, [200, 100, 50])
    );
    assert!(all.picture(1, 42).is_none() && all.picture(1, 81).is_none());
}
