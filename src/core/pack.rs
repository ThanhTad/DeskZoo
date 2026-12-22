//! User pets: `pets/<name>/{pet.json, sheet.png}`, one sheet row per action.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Instant,
};

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct Action {
    pub row: u32,
    pub frames: u32,
    #[serde(default = "one")]
    pub fps: f32,
    /// The pet keeps walking during this action.
    #[serde(default)]
    pub moving: bool,
    #[serde(default = "one")]
    pub weight: f32,
    #[serde(default = "five")]
    pub seconds: f32,
    /// "cursor", "food", "click" or "held": play only on that event.
    #[serde(default)]
    pub when: Option<String>,
}
fn one() -> f32 {
    1.0
}
fn five() -> f32 {
    5.0
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Manifest {
    pub frame: [u32; 2],
    /// On-screen height in pixels at size 1.0; chosen automatically if absent.
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub faces_left: bool,
    pub actions: std::collections::BTreeMap<String, Action>,
}

pub struct Pack {
    pub manifest: Manifest,
    width: u32,
    rgba: Vec<u8>,
}

/// Whole-number upscale near 56 px for small art; large art shrinks to 64 px.
pub fn default_height(frame_height: u32) -> u32 {
    let h = frame_height.max(1);
    if h > 64 {
        64
    } else {
        h * ((56.0 / h as f32).round() as u32).max(1)
    }
}

impl Pack {
    /// On-screen (width, height) for a species size multiplier.
    pub fn size(&self, scale: f32) -> (i32, i32) {
        let [w, h] = self.manifest.frame;
        let height = self.manifest.height.unwrap_or_else(|| default_height(h));
        let tall = (height.clamp(8, 512) as f32 * scale).round().max(1.0);
        (
            (tall * w as f32 / h as f32).round().max(1.0) as i32,
            tall as i32,
        )
    }

    /// How many (rows, columns) of frames the sheet holds.
    pub fn grid(&self) -> (u32, u32) {
        let [w, h] = self.manifest.frame;
        (self.rgba.len() as u32 / 4 / self.width / h, self.width / w)
    }

    /// The action to show: an event action if one applies, else a weighted
    /// pick that stays fixed for that action's duration.
    pub fn action(&self, id: u64, time: f32, event: Option<&str>) -> Option<&Action> {
        let all = self.manifest.actions.values();
        if let Some(found) = event.and_then(|e| all.clone().find(|a| a.when.as_deref() == Some(e)))
        {
            return Some(found);
        }
        let idle: Vec<&Action> = all.filter(|a| a.when.is_none() && a.weight > 0.0).collect();
        let total: f32 = idle.iter().map(|a| a.weight).sum();
        // Lay actions end to end, each lasting weight * seconds, and loop.
        let cycle: f32 = idle.iter().map(|a| a.weight * a.seconds).sum();
        if total <= 0.0 || cycle <= 0.0 {
            return idle.first().copied();
        }
        let mut t = (time + (id % 30) as f32 * 7.0) % cycle;
        for action in &idle {
            t -= action.weight * action.seconds;
            if t < 0.0 {
                return Some(action);
            }
        }
        idle.last().copied()
    }

    /// RGBA of a pixel inside one frame of an action.
    pub fn pixel(&self, action: &Action, time: f32, x: u32, y: u32, facing_left: bool) -> [u8; 4] {
        let [w, h] = self.manifest.frame;
        let frame = (time * action.fps) as u32 % action.frames.max(1);
        let (rows, columns) = self.grid();
        if x >= w || y >= h || frame >= columns || action.row >= rows {
            return [0; 4];
        }
        let x = if facing_left != self.manifest.faces_left {
            w - 1 - x
        } else {
            x
        };
        let index = (((action.row * h + y) * self.width + frame * w + x) * 4) as usize;
        match self.rgba.get(index..index + 4) {
            Some(p) => [p[0], p[1], p[2], p[3]],
            None => [0; 4],
        }
    }

    pub(crate) fn load(dir: &std::path::Path) -> Option<Self> {
        let manifest: Manifest =
            serde_json::from_slice(&std::fs::read(dir.join("pet.json")).ok()?).ok()?;
        let [w, h] = manifest.frame;
        if !(1..=128).contains(&w) || !(1..=128).contains(&h) {
            return None;
        }
        let (width, rgba) = read_png(&dir.join("sheet.png")).ok()?;
        Some(Self {
            manifest,
            width,
            rgba,
        })
    }
}

fn read_png(path: &std::path::Path) -> Result<(u32, Vec<u8>), Box<dyn std::error::Error>> {
    let mut decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path)?));
    decoder.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info()?;
    let (w, h) = (reader.info().width, reader.info().height);
    if w > 2048 || h > 2048 {
        return Err("Sheet larger than 2048 px".into());
    }
    let mut data = vec![0; reader.output_buffer_size().ok_or("Bad PNG")?];
    let info = reader.next_frame(&mut data)?;
    data.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => data,
        png::ColorType::GrayscaleAlpha => data
            .chunks(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        _ => return Err("Unsupported PNG".into()),
    };
    Ok((w, rgba))
}

fn copy_sheet(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    // Copying a file onto itself would truncate it.
    if to.exists() && std::fs::canonicalize(from)? == std::fs::canonicalize(to)? {
        return Ok(());
    }
    std::fs::copy(from, to).map(|_| ())
}

/// Copies a sheet into `pets/<name>`. The frame size comes from a `_WxH` file
/// name suffix, otherwise frames are square. Rows become walk, sit, sleep, ...
pub fn import(
    pets: &std::path::Path,
    sheet: &std::path::Path,
) -> Result<String, Box<dyn std::error::Error>> {
    let stem = sheet
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("Bad file name")?;
    let (width, rgba) = read_png(sheet)?;
    let height = rgba.len() as u32 / 4 / width;
    let sized = stem.rsplit_once('_').and_then(|(name, size)| {
        let (w, h) = size.split_once('x')?;
        Some((name, [w.parse().ok()?, h.parse().ok()?]))
    });
    let (name, frame): (&str, [u32; 2]) = sized.unwrap_or((stem, [height, height]));
    if !(1..=128).contains(&frame[0])
        || !(1..=128).contains(&frame[1])
        || width % frame[0] != 0
        || height % frame[1] != 0
    {
        return Err("Sheet does not divide into frames (name it like duck_16x12.png)".into());
    }
    let mut actions = std::collections::BTreeMap::new();
    for row in 0..height / frame[1] {
        let frames = used_frames(&rgba, width, row, frame);
        let label = ["walk", "sit", "sleep"]
            .get(row as usize)
            .map_or(format!("action{row}"), |s| s.to_string());
        let weight = if row == 0 { 4.0 } else { 1.0 };
        actions.insert(
            label,
            Action {
                row,
                frames,
                fps: 6.0,
                moving: row == 0,
                weight,
                seconds: 5.0,
                when: None,
            },
        );
    }
    if name.trim().is_empty() || name == "." || name == ".." || name.len() > 80 {
        return Err("Pet name must be 1-80 characters (name the file like duck_16x12.png)".into());
    }
    let dir = pets.join(name);
    // Importing again only replaces the art: keep the person's edited actions.
    let keep = Pack::load(&dir).is_some_and(|old| old.manifest.frame == frame);
    std::fs::create_dir_all(&dir)?;
    copy_sheet(sheet, &dir.join("sheet.png"))?;
    if keep {
        return Ok(name.to_string());
    }
    let manifest = Manifest {
        frame,
        height: None,
        faces_left: false,
        actions,
    };
    std::fs::write(dir.join("pet.json"), serde_json::to_vec_pretty(&manifest)?)?;
    Ok(name.to_string())
}

type Cache = HashMap<String, (Instant, Option<Arc<Pack>>)>;
static CACHE: Mutex<Option<(PathBuf, Cache)>> = Mutex::new(None);

fn directory() -> Option<PathBuf> {
    CACHE.lock().ok()?.as_ref().map(|(dir, _)| dir.clone())
}

fn forget(name: &str) {
    if let Ok(mut guard) = CACHE.lock() {
        if let Some((_, cache)) = guard.as_mut() {
            cache.remove(name);
        }
    }
}

pub fn save_manifest(name: &str, manifest: &Manifest) -> Result<(), Box<dyn std::error::Error>> {
    let dir = directory().ok_or("No pet folder")?.join(name);
    std::fs::write(dir.join("pet.json"), serde_json::to_vec_pretty(manifest)?)?;
    forget(name);
    Ok(())
}

/// Frames used by a sheet row: up to the last column holding a visible pixel.
fn used_frames(rgba: &[u8], width: u32, row: u32, frame: [u32; 2]) -> u32 {
    let [fw, fh] = frame;
    (0..width / fw)
        .rev()
        .find(|column| {
            (row * fh..(row + 1) * fh).any(|y| {
                (column * fw..(column + 1) * fw)
                    .any(|x| rgba[((y * width + x) * 4 + 3) as usize] > 0)
            })
        })
        .map_or(1, |c| c + 1)
}

/// One sheet row, padded with transparent pixels to `total` pixels wide.
fn padded_row(rgba: &[u8], width: u32, height: u32, row: u32, total: u32) -> Vec<u8> {
    let mut out = vec![0_u8; (total * height * 4) as usize];
    for y in 0..height {
        let from = (((row * height + y) * width) * 4) as usize;
        let to = (y * total * 4) as usize;
        out[to..to + width as usize * 4].copy_from_slice(&rgba[from..from + width as usize * 4]);
    }
    out
}

/// Appends the rows of an image (one or more rows of frames) to the pet's
/// sheet, skipping rows the sheet already has. Returns each new row and its
/// frame count.
pub fn add_rows(
    name: &str,
    strip: &std::path::Path,
) -> Result<Vec<(u32, u32)>, Box<dyn std::error::Error>> {
    let dir = directory().ok_or("No pet folder")?.join(name);
    let pack = Pack::load(&dir).ok_or("Pet cannot be read")?;
    let [w, h] = pack.manifest.frame;
    let (strip_width, pixels) = read_png(strip)?;
    let strip_height = pixels.len() as u32 / 4 / strip_width;
    if strip_height % h != 0 || strip_width % w != 0 {
        return Err(format!("Image size must be a multiple of the frame size ({w}x{h} px)").into());
    }
    let existing = pack.grid().0;
    let total = pack.width.max(strip_width);
    let known: Vec<Vec<u8>> = (0..existing)
        .map(|r| padded_row(&pack.rgba, pack.width, h, r, total))
        .collect();
    let mut added = Vec::new();
    let mut fresh: Vec<Vec<u8>> = Vec::new();
    for r in 0..strip_height / h {
        let row = padded_row(&pixels, strip_width, h, r, total);
        if known.contains(&row) || fresh.contains(&row) {
            continue;
        }
        added.push((
            existing + fresh.len() as u32,
            used_frames(&pixels, strip_width, r, [w, h]),
        ));
        fresh.push(row);
    }
    if fresh.is_empty() {
        return Err("This sheet adds nothing: every row is already in the pet".into());
    }
    let height = (existing + fresh.len() as u32) * h;
    if total > 2048 || height > 2048 {
        return Err("Sheet would exceed 2048 px".into());
    }
    let mut sheet = Vec::with_capacity((total * height * 4) as usize);
    for r in 0..existing {
        sheet.extend_from_slice(&known[r as usize]);
    }
    for row in &fresh {
        sheet.extend_from_slice(row);
    }
    let temporary = dir.join("sheet.tmp");
    let mut encoder = png::Encoder::new(std::fs::File::create(&temporary)?, total, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&sheet)?;
    writer.finish()?;
    std::fs::rename(temporary, dir.join("sheet.png"))?;
    forget(name);
    Ok(added)
}

pub fn set_directory(pets: PathBuf) {
    *CACHE.lock().unwrap() = Some((pets, HashMap::new()));
}

/// Cached lookup by species name; re-read every 3 s so edits show up live.
pub fn get(name: &str) -> Option<Arc<Pack>> {
    let mut guard = CACHE.lock().ok()?;
    let (dir, cache) = guard.as_mut()?;
    if let Some((at, pack)) = cache.get(name) {
        if at.elapsed().as_secs() < 3 {
            return pack.clone();
        }
    }
    let pack = Pack::load(&dir.join(name)).map(Arc::new);
    cache.insert(name.to_string(), (Instant::now(), pack.clone()));
    pack
}

#[cfg(test)]
mod tests;
