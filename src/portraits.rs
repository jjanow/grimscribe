//! Character portraits, from the player's own copy of the game and from the folder of the portraits mod.

use std::fs;
use std::io::{Read, Seek};
use std::path::Path;

use crate::pack::Pack;

/// Width and height of the game's portraits.
pub const SIZE: usize = 70;
/// The game has this many for each sex, numbered from 1.
pub const STOCK: u8 = 40;
/// The number of the mod's first picture. It has room for as many as the game.
pub const FIRST_CUSTOM: u8 = 42;
const CUSTOM: usize = 40;
/// Pictures a player added can be anything; larger ones are left out, as the mod does.
const LARGEST_SIDE: u32 = 4096;
const LARGEST_FILE: u64 = 64 << 20;

const HEADER: usize = 9;

/// Red, green and blue of [`SIZE`] x [`SIZE`] pixels, from the top left.
pub type Picture = Vec<[u8; 3]>;

#[derive(Default)]
pub struct Portraits {
    male: Vec<Option<Picture>>,
    female: Vec<Option<Picture>>,
    npc: Vec<Option<Picture>>,
    /// File name and picture of the mod's, in the order of their numbers.
    custom: Vec<(String, Option<Picture>)>,
}

impl Portraits {
    /// Reads the game's pictures. What is missing or damaged is left out.
    pub(crate) fn read<R: Read + Seek>(pack: &mut Pack<R>) -> Self {
        let Some(palette) = pack.data("TRUERGB.PAL").ok().and_then(|p| palette(&p)) else {
            return Self::default();
        };
        let mut all = |prefix: &str, last: u8| {
            (1..=last)
                .map(|n| {
                    let data = pack.data(&format!("{prefix}{n:03}.BMP")).ok()?;
                    decode(&data, &palette)
                })
                .collect()
        };
        Self {
            male: all("MP", STOCK),
            female: all("FP", STOCK),
            npc: all("NP", 33),
            custom: Vec::new(),
        }
    }

    /// Made-up pictures for the window's tests.
    #[cfg(test)]
    pub(crate) fn plain() -> Self {
        let grey = vec![Some(vec![[90; 3]; SIZE * SIZE]); STOCK.into()];
        Self {
            male: grey.clone(),
            female: grey,
            ..Self::default()
        }
    }

    /// Adds the pictures listed by the portraits mod in the game folder `dir`, if it is there.
    pub(crate) fn add_custom(&mut self, dir: &Path) {
        let dir = dir.join("mods").join("portraits");
        let Ok(list) = fs::read(dir.join("slots.txt")) else {
            return;
        };
        self.custom = slots(&list)
            .into_iter()
            .map(|name| {
                let picture = custom_picture(&dir, &name);
                (name, picture)
            })
            .collect();
    }

    /// The picture the game shows for this number; `sex` as in the record, 2 = female.
    pub fn picture(&self, sex: u8, number: u8) -> Option<&Picture> {
        if let Some(n) = number.checked_sub(FIRST_CUSTOM) {
            return self.custom.get(usize::from(n))?.1.as_ref();
        }
        let stock = if sex == 2 { &self.female } else { &self.male };
        stock.get(usize::from(number.checked_sub(1)?))?.as_ref()
    }

    pub fn npc_picture(&self, number: u8) -> Option<&Picture> {
        self.npc.get(usize::from(number.checked_sub(1)?))?.as_ref()
    }

    /// Numbers of the mod's pictures that can be shown, with their file names.
    pub fn custom(&self) -> impl Iterator<Item = (u8, &str)> {
        (FIRST_CUSTOM..)
            .zip(&self.custom)
            .filter(|(_, (_, picture))| picture.is_some())
            .map(|(n, (name, _))| (n, name.as_str()))
    }
}

/// 256 colours of three 6-bit values.
fn palette(data: &[u8]) -> Option<Vec<[u8; 3]>> {
    let (colours, []) = data.as_chunks::<3>() else {
        return None;
    };
    let full = |v: u8| (u16::from(v.min(63)) * 255 / 63) as u8;
    (colours.len() == 256).then(|| colours.iter().map(|c| c.map(full)).collect())
}

/// A picture of the game: width, height, 5 more bytes, then palette numbers from the bottom row up.
fn decode(data: &[u8], palette: &[[u8; 3]]) -> Option<Picture> {
    let size = SIZE as u16;
    if data.get(..4)? != [size.to_le_bytes(), size.to_le_bytes()].concat() {
        return None;
    }
    let pixels = data.get(HEADER..HEADER + SIZE * SIZE)?;
    let rows = pixels.as_chunks::<SIZE>().0.iter().rev();
    Some(rows.flatten().map(|&p| palette[usize::from(p)]).collect())
}

/// The file names in the mod's list. Line k is picture k; a line stays when its file is gone.
fn slots(list: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(list);
    text.trim_start_matches('\u{FEFF}')
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .take(CUSTOM)
        .map(str::to_owned)
        .collect()
}

/// Cut to a square and scaled, as the mod shows it.
fn custom_picture(dir: &Path, name: &str) -> Option<Picture> {
    // A plain file name, never a way out of the folder.
    if Path::new(name).file_name()? != name || name.contains(['/', '\\']) {
        return None;
    }
    let path = dir.join(name);
    if fs::metadata(&path).ok()?.len() > LARGEST_FILE {
        return None;
    }
    let mut reader = image::ImageReader::open(&path)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(LARGEST_SIDE);
    limits.max_image_height = Some(LARGEST_SIDE);
    reader.limits(limits);
    let picture = reader.decode().ok()?;
    let side = SIZE as u32;
    let picture = picture.resize_to_fill(side, side, image::imageops::FilterType::Triangle);
    let shade = |v: u8, a: u8| (u16::from(v) * u16::from(a) / 255) as u8;
    let pixels = picture.to_rgba8();
    let picture: Picture = pixels
        .pixels()
        .map(|p| [0, 1, 2].map(|i| shade(p[i], p[3])))
        .collect();
    // The window can only draw this size.
    (picture.len() == SIZE * SIZE).then_some(picture)
}

#[cfg(test)]
mod tests;
