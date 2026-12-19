//! Prototype pixel-art sprites (currently just a walking cat).

pub const WIDTH: i32 = 16;
pub const HEIGHT: i32 = 12;
pub const SCALE: i32 = 4;

// Facing right. o = outline, f = fur, s = stripe, w = white, e = eye, p = nose.
const BODY: [&str; 9] = [
    "..........o...o.",
    ".oo.......ofofo.",
    "ofo.......offfo.",
    "ofo.......ofefeo",
    ".ofo......offwpo",
    ".ofooooooooffwo.",
    "..offsfsfsfffo..",
    "..ofsfsfsffffo..",
    "..offffffffwwo..",
];
const LEGS: [[&str; 3]; 2] = [
    ["..ofoofooofoofo.", "..ofo.ofo.ofofo.", "..oo..oo..oo.oo."],
    ["...ofofo..ofofo.", "..ofo.ofo.ofofo.", "..oo...oooo..oo."],
];

/// The 16x16 cat face used for the tray icon.
pub const ICON: [&str; 16] = [
    "................",
    "..o..........o..",
    "..oo........oo..",
    "..opo......opo..",
    "..oppo....oppo..",
    "..offooooooffo..",
    ".offffsffsffffo.",
    ".offffsffsffffo.",
    ".offeeffffeeffo.",
    ".offeeffffeeffo.",
    ".offfffppfffffo.",
    ".offwwwoowwwffo.",
    "..ofwwwwwwwwfo..",
    "...oowwwwwwoo...",
    ".....oooooo.....",
    "................",
];

/// Color of one icon pixel, or `None` when transparent.
pub fn icon_pixel(x: usize, y: usize) -> Option<[u8; 3]> {
    match ICON.get(y)?.as_bytes().get(x)? {
        b'o' => Some([0x3a, 0x24, 0x18]),
        b'f' => Some([0xf4, 0xa2, 0x59]),
        b's' => Some([0xbc, 0x6c, 0x25]),
        b'w' => Some([0xff, 0xf4, 0xe0]),
        b'e' => Some([0x1d, 0x3b, 0x2a]),
        b'p' => Some([0xe8, 0x7a, 0x8a]),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pose {
    Walk,
    Sit,
    Sleep,
}

/// A repeating 30 s routine, offset per animal so they don't move in unison.
pub fn pose(id: u64, phase: f32) -> Pose {
    match (phase + (id % 30) as f32 * 7.0) % 30.0 {
        t if t < 18.0 => Pose::Walk,
        t if t < 23.0 => Pose::Sit,
        _ => Pose::Sleep,
    }
}

/// Frames 0 and 1 walk, then sitting and sleeping.
pub const SIT: usize = 2;
pub const SLEEP: usize = 3;

const SITTING: [&str; 12] = [
    "........o...o...",
    "........ofofo...",
    "........offfo...",
    "........ofefeo..",
    "........offwpo..",
    ".......offfwo...",
    "......ofsfwwo...",
    ".....ofsffwwo...",
    ".....offfofofo..",
    "..oo.offfofofo..",
    ".offooffoofofo..",
    "..oooooooooooo..",
];
const SLEEPING: [&str; 12] = [
    "............www.",
    "..............w.",
    ".............w..",
    "............www.",
    "................",
    ".........o...o..",
    "....oooooofofo..",
    "..oofsfsfoffffo.",
    ".ofsfsfsfofoofo.",
    ".offfffffoffwpo.",
    "ofoooooooofffo..",
    ".ooooooooooooo..",
];

/// Color of one sprite pixel, or `None` when transparent.
pub fn cat_pixel(frame: usize, x: i32, y: i32, facing_left: bool) -> Option<[u8; 3]> {
    if !(0..WIDTH).contains(&x) || !(0..HEIGHT).contains(&y) {
        return None;
    }
    let column = if facing_left { WIDTH - 1 - x } else { x } as usize;
    let row = y as usize;
    let line = match (frame, row.checked_sub(BODY.len())) {
        (SIT, _) => SITTING[row],
        (SLEEP, _) => SLEEPING[row],
        (_, Some(leg)) => LEGS[frame % 2][leg],
        (_, None) => BODY[row],
    };
    match line.as_bytes()[column] {
        b'o' => Some([0x3a, 0x24, 0x18]),
        b'f' => Some([0xf4, 0xa2, 0x59]),
        b's' => Some([0xbc, 0x6c, 0x25]),
        b'w' => Some([0xff, 0xf4, 0xe0]),
        b'e' => Some([0x1d, 0x3b, 0x2a]),
        b'p' => Some([0xe8, 0x7a, 0x8a]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_icon_is_16_by_16_and_not_empty() {
        assert!(ICON.iter().all(|row| row.len() == 16));
        let drawn = (0..16)
            .flat_map(|y| (0..16).map(move |x| (x, y)))
            .filter(|&(x, y)| icon_pixel(x, y).is_some())
            .count();
        assert!(drawn > 100 && drawn < 256, "{drawn}");
    }

    #[test]
    fn rows_have_full_width_and_flip_mirrors() {
        assert!(BODY
            .iter()
            .chain(LEGS.iter().flatten())
            .chain(&SITTING)
            .chain(&SLEEPING)
            .all(|line| line.len() == WIDTH as usize));
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                assert_eq!(
                    cat_pixel(0, x, y, false),
                    cat_pixel(0, WIDTH - 1 - x, y, true)
                );
            }
        }
    }
}
