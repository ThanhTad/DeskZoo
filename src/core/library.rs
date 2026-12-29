//! Built-in pixel pets that can be added with one click.

use std::{error::Error, path::Path};

use super::pack::{Action, Manifest};

/// One animal in the library. Frames are 16x12, facing right:
/// walk A, walk B, sit, sleep.
pub struct Builtin {
    pub folder: &'static str,
    pub english: &'static str,
    pub vietnamese: &'static str,
    /// Hand-drawn rows, or `None` for the cat, which lives in `pixel`.
    frames: Option<&'static [[&'static str; 12]; 4]>,
    palette: &'static [(u8, [u8; 3])],
}

pub const FRAME: [u32; 2] = [16, 12];

const DOG_FRAMES: [[&str; 12]; 4] = [
    [
        "................",
        "...........ooo..",
        "..o.......offfo.",
        ".oso.....osffefo",
        "ofso....offfffno",
        "ofoooooooofwwwo.",
        ".offsfsfsfffwwo.",
        ".ofsfsfsffffffo.",
        ".offfffffffffwo.",
        "..ofoofooofoofo.",
        "..ofo.ofo.ofofo.",
        "..oo..oo..oo.oo.",
    ],
    [
        "................",
        "...........ooo..",
        "..o.......offfo.",
        ".oso.....osffefo",
        "ofso....offfffno",
        "ofoooooooofwwwo.",
        ".offsfsfsfffwwo.",
        ".ofsfsfsffffffo.",
        ".offfffffffffwo.",
        "...ofofo..ofofo.",
        "..ofo.ofo.ofofo.",
        "..oo...oooo..oo.",
    ],
    [
        "................",
        "..........ooooo.",
        ".........offfffo",
        ".........osffefo",
        "........offfffno",
        "........ofwwwwo.",
        ".......offfwwo..",
        "......ofsffffo..",
        "..o..ofsffffffo.",
        ".ofooffffoffoffo",
        "ofso.offo.offo..",
        "..ooooooooooooo.",
    ],
    [
        "................",
        "................",
        "................",
        "................",
        "................",
        ".o.......ooooo..",
        "ooo.oooooosffffo",
        ".ofoffsfsffefffo",
        "..ofsfsfsfffffno",
        "..offfffffffwwwo",
        "...ooooooooooooo",
        "................",
    ],
];
const RABBIT_FRAMES: [[&str; 12]; 4] = [
    [
        ".........ooo.ooo",
        ".........opo.opo",
        ".........opo.opo",
        "........offffffo",
        "........offffefo",
        "...oooooofffffpo",
        ".oooffffffffffo.",
        "owwwoffsfffffwo.",
        "owwwoffffffffwo.",
        "..ofoofooofoofo.",
        "..ofo.ofo.ofofo.",
        "..oo..oo..oo.oo.",
    ],
    [
        ".........ooo.ooo",
        ".........opo.opo",
        ".........opo.opo",
        "........offffffo",
        "........offffefo",
        "...oooooofffffpo",
        ".oooffffffffffo.",
        "owwwoffsfffffwo.",
        "owwwoffffffffwo.",
        "...ofofo..ofofo.",
        "..ofo.ofo.ofofo.",
        "..oo...oooo..oo.",
    ],
    [
        ".........ooo.ooo",
        ".........opo.opo",
        ".........opo.opo",
        "........offffffo",
        "........offffefo",
        "........offfffpo",
        ".......offfffffo",
        "......offffffffo",
        "......offffffffo",
        "owwooffffffffffo",
        "......offooffoo.",
        ".....oooooooooo.",
    ],
    [
        "................",
        "................",
        "................",
        "................",
        "................",
        "..........oooo..",
        "......ooooppppo.",
        "....oofffffffffo",
        "..ooffffffffefpo",
        ".owwofffffffffo.",
        ".owwooooooooooo.",
        "................",
    ],
];

const DOG_PALETTE: [(u8, [u8; 3]); 7] = [
    (b'o', [58, 36, 24]),
    (b'f', [198, 139, 89]),
    (b's', [138, 90, 54]),
    (b'w', [242, 226, 196]),
    (b'e', [29, 29, 29]),
    (b'n', [17, 17, 17]),
    (b'p', [232, 122, 138]),
];

const RABBIT_PALETTE: [(u8, [u8; 3]); 5] = [
    (b'o', [74, 74, 85]),
    (b'f', [242, 242, 242]),
    (b's', [212, 212, 220]),
    (b'w', [255, 255, 255]),
    (b'e', [60, 20, 40]),
];

const CAT_PALETTE: [(u8, [u8; 3]); 6] = [
    (b'o', [58, 36, 24]),
    (b'f', [244, 162, 89]),
    (b's', [188, 108, 37]),
    (b'w', [255, 244, 224]),
    (b'e', [29, 59, 42]),
    (b'p', [232, 122, 138]),
];

const FOX_FRAMES: [[&str; 12]; 4] = [
    [
        ".ooo......o...o.",
        "owwo......ofofo.",
        "owfo......offfo.",
        "offo......ofefeo",
        ".ofoo.....offwpo",
        ".ofooooooooffwo.",
        "..offffffffffo..",
        "..offffffffffo..",
        "..offffffffwwo..",
        "..osoosooosooso.",
        "..oso.oso.ososo.",
        "..oo..oo..oo.oo.",
    ],
    [
        ".ooo......o...o.",
        "owwo......ofofo.",
        "owfo......offfo.",
        "offo......ofefeo",
        ".ofoo.....offwpo",
        ".ofooooooooffwo.",
        "..offffffffffo..",
        "..offffffffffo..",
        "..offffffffwwo..",
        "...ososo..ososo.",
        "..oso.oso.ososo.",
        "..oo...oooo..oo.",
    ],
    [
        "........o...o...",
        "........ofofo...",
        "........offfo...",
        "........ofefeo..",
        "........offwpo..",
        ".......offfwo...",
        "......offfwwo...",
        ".....offffwwo...",
        ".....offfofofo..",
        "..oo.offfofofo..",
        ".offooffoofofo..",
        "..oooooooooooo..",
    ],
    [
        "............www.",
        "..............w.",
        ".............w..",
        "............www.",
        "................",
        ".........o...o..",
        "....oooooofofo..",
        "..oofffffoffffo.",
        ".offfffffofoofo.",
        ".offfffffoffwpo.",
        "ofoooooooofffo..",
        ".ooooooooooooo..",
    ],
];

const FOX_PALETTE: [(u8, [u8; 3]); 6] = [
    (b'o', [60, 30, 20]),
    (b'f', [224, 108, 42]),
    (b's', [50, 34, 30]),
    (b'w', [250, 244, 236]),
    (b'e', [30, 30, 30]),
    (b'p', [30, 24, 24]),
];

const PIG_FRAMES: [[&str; 12]; 4] = [
    [
        "................",
        "................",
        "....ooooooooo...",
        ".oooffffffssfo..",
        "o.offfffffffffo.",
        ".offffffffffefpo",
        ".offffffffffffno",
        "..offfffffffffoo",
        "..owowwwwwofoo..",
        "...o.ooooo.o....",
        "...o.o...o.o....",
        "...o.o...o.o....",
    ],
    [
        "................",
        "................",
        "....ooooooooo...",
        ".oooffffffssfo..",
        "o.offfffffffffo.",
        ".offffffffffefpo",
        ".offffffffffffno",
        "..offfffffffffoo",
        "..oowwwwwooofo..",
        "....oofoo...o...",
        "....o.o.o...o...",
        "....o.o.o...o...",
    ],
    [
        "................",
        "......oooo......",
        "......osffo.....",
        "......offefo....",
        "....ooffffpn....",
        "...offfffffo....",
        "..offfffffo.....",
        "..offfwwffo.....",
        "o.offfwwffo.....",
        "o.offfwwffo.....",
        ".o.oofwwoo......",
        ".....ooo........",
    ],
    [
        "................",
        "................",
        "................",
        "................",
        "................",
        "......ooo.oo....",
        ".ooooofffofsoo..",
        "ooffffffffffffo.",
        "oofffffffffffepn",
        ".offffffffffffoo",
        "..oooooooooooo..",
        "................",
    ],
];

const PIG_PALETTE: [(u8, [u8; 3]); 7] = [
    (b'o', [120, 50, 70]),
    (b'f', [247, 168, 184]),
    (b's', [214, 120, 146]),
    (b'w', [252, 214, 222]),
    (b'e', [30, 20, 30]),
    (b'n', [120, 40, 70]),
    (b'p', [236, 140, 160]),
];

const HAMSTER_FRAMES: [[&str; 12]; 4] = [
    [
        "................",
        "..........o.....",
        ".......o.oo.oo..",
        "...oooofoffofo..",
        "..osssssssfffo..",
        ".offffffffffefo.",
        ".offffffffffffo.",
        "..offffffffwoo..",
        "...offfffffo....",
        "..owowooowoo....",
        "...o.o...o.o....",
        "...o.o...o.o....",
    ],
    [
        "................",
        "..........o.....",
        ".......o.oo.oo..",
        "...oooofoffofo..",
        "..osssssssfffo..",
        ".offffffffffefo.",
        ".offffffffffffo.",
        "..offffffffwoo..",
        "...offfffffo....",
        "..oowowowooo....",
        "....o.o.o...o...",
        "....o.o.o...o...",
    ],
    [
        "................",
        "......ooooo.....",
        "......offfo.....",
        "......offefo....",
        "....oofffffo....",
        "...offffwwo.....",
        "...offffffo.....",
        "..offffwwffo....",
        "...offfwwfo.....",
        "...offfwwfo.....",
        "....ooooooo.....",
        "................",
    ],
    [
        "................",
        "................",
        "................",
        "................",
        "................",
        ".........oo.oo..",
        "....oooooffofo..",
        ".ooosssssssfffo.",
        ".offfffffffffeo.",
        ".oofffffffffwfo.",
        "...ooooooooooo..",
        "................",
    ],
];

const HAMSTER_PALETTE: [(u8, [u8; 3]); 6] = [
    (b'o', [96, 64, 36]),
    (b'f', [232, 190, 120]),
    (b's', [206, 156, 90]),
    (b'w', [252, 242, 224]),
    (b'e', [30, 20, 20]),
    (b'p', [236, 130, 130]),
];

static BUILTINS: [Builtin; 6] = [
    Builtin {
        folder: "cat",
        english: "Cat",
        vietnamese: "Mèo",
        frames: None,
        palette: &CAT_PALETTE,
    },
    Builtin {
        folder: "dog",
        english: "Dog",
        vietnamese: "Chó",
        frames: Some(&DOG_FRAMES),
        palette: &DOG_PALETTE,
    },
    Builtin {
        folder: "rabbit",
        english: "Rabbit",
        vietnamese: "Thỏ",
        frames: Some(&RABBIT_FRAMES),
        palette: &RABBIT_PALETTE,
    },
    Builtin {
        folder: "fox",
        english: "Fox",
        vietnamese: "Cáo",
        frames: Some(&FOX_FRAMES),
        palette: &FOX_PALETTE,
    },
    Builtin {
        folder: "pig",
        english: "Pig",
        vietnamese: "Heo",
        frames: Some(&PIG_FRAMES),
        palette: &PIG_PALETTE,
    },
    Builtin {
        folder: "hamster",
        english: "Hamster",
        vietnamese: "Hamster",
        frames: Some(&HAMSTER_FRAMES),
        palette: &HAMSTER_PALETTE,
    },
];

pub fn all() -> &'static [Builtin] {
    &BUILTINS
}

impl Builtin {
    pub fn name(&self, vietnamese: bool) -> &'static str {
        if vietnamese {
            self.vietnamese
        } else {
            self.english
        }
    }

    /// Frames 0 and 1 walk, 2 sits, 3 sleeps.
    pub fn pixel(&self, frame: usize, x: usize, y: usize) -> Option<[u8; 3]> {
        match self.frames {
            None => super::pixel::cat_pixel(
                match frame {
                    0 | 1 => frame,
                    2 => super::pixel::SIT,
                    _ => super::pixel::SLEEP,
                },
                x as i32,
                y as i32,
                false,
            ),
            Some(frames) => {
                let key = *frames.get(frame)?.get(y)?.as_bytes().get(x)?;
                self.palette
                    .iter()
                    .find(|(c, _)| *c == key)
                    .map(|(_, rgb)| *rgb)
            }
        }
    }

    /// The sheet: row 0 walk (2 frames), row 1 sit, row 2 sleep.
    fn sheet(&self) -> (u32, u32, Vec<u8>) {
        let (w, h) = (32_usize, 36_usize);
        let mut rgba = vec![0_u8; w * h * 4];
        for (frame, (col, row)) in [(0, 0), (1, 0), (0, 1), (0, 2)].into_iter().enumerate() {
            for y in 0..12 {
                for x in 0..16 {
                    if let Some([r, g, b]) = self.pixel(frame, x, y) {
                        let at = ((row * 12 + y) * w + col * 16 + x) * 4;
                        rgba[at..at + 4].copy_from_slice(&[r, g, b, 255]);
                    }
                }
            }
        }
        (w as u32, h as u32, rgba)
    }
}

/// Writes `pets/<folder>/` for a library animal and returns the folder name.
/// An animal that is already installed is left alone, so edits to its actions
/// are never overwritten.
pub fn install(pets: &Path, builtin: &Builtin) -> Result<String, Box<dyn Error>> {
    let dir = pets.join(builtin.folder);
    if super::pack::Pack::load(&dir).is_some() {
        return Ok(builtin.folder.to_string());
    }
    std::fs::create_dir_all(&dir)?;
    let (w, h, rgba) = builtin.sheet();
    let mut encoder = png::Encoder::new(std::fs::File::create(dir.join("sheet.png"))?, w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&rgba)?;
    writer.finish()?;
    let action = |row, frames, moving, weight| Action {
        row,
        frames,
        fps: 7.0,
        moving,
        weight,
        seconds: 5.0,
        when: None,
    };
    let manifest = Manifest {
        frame: FRAME,
        height: None,
        faces_left: false,
        actions: [
            ("walk".to_string(), action(0, 2, true, 4.0)),
            ("sit".to_string(), action(1, 1, false, 1.0)),
            ("sleep".to_string(), action(2, 1, false, 1.0)),
        ]
        .into_iter()
        .collect(),
    };
    std::fs::write(dir.join("pet.json"), serde_json::to_vec_pretty(&manifest)?)?;
    Ok(builtin.folder.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_animal_has_all_four_poses_that_draw_something() {
        for animal in all() {
            for frame in 0..4 {
                let drawn = (0..12)
                    .flat_map(|y| (0..16).map(move |x| (x, y)))
                    .filter(|&(x, y)| animal.pixel(frame, x, y).is_some())
                    .count();
                assert!(
                    drawn > 40,
                    "{} frame {frame} draws only {drawn} px",
                    animal.folder
                );
            }
        }
        for animal in [
            &DOG_FRAMES,
            &RABBIT_FRAMES,
            &FOX_FRAMES,
            &PIG_FRAMES,
            &HAMSTER_FRAMES,
        ] {
            assert!(animal
                .iter()
                .all(|f| f.len() == 12 && f.iter().all(|r| r.len() == 16)));
        }
    }

    #[test]
    fn install_makes_a_loadable_pet_and_never_overwrites_edits() {
        let root = std::env::temp_dir().join(format!("deskzoo-lib-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for animal in all() {
            assert_eq!(install(&root, animal).unwrap(), animal.folder);
            let pack = super::super::pack::Pack::load(&root.join(animal.folder)).unwrap();
            assert_eq!(pack.grid(), (3, 2));
            assert_eq!(pack.manifest.actions.len(), 3);
        }
        let file = root.join("dog/pet.json");
        let edited = std::fs::read_to_string(&file)
            .unwrap()
            .replace("\"fps\": 7.0", "\"fps\": 11.0");
        std::fs::write(&file, &edited).unwrap();
        install(&root, &all()[1]).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), edited);
        let _ = std::fs::remove_dir_all(root);
    }
}
