//! Reads an Aseprite file (`.aseprite`, `.ase`) into what it holds, written from the
//! format's public description: the header, each frame's chunks, its layers, cels,
//! palettes, tags and slices. A file is untrusted: every count and size is checked
//! against the bytes left and against [`CANVAS_MOST`] and the other caps before anything is
//! allocated, a compressed cel is inflated into exactly the bytes its size says and no
//! more, and every problem is a sentence, never a panic.

/// The widest and tallest canvas read: an atlas's largest page.
pub(crate) const CANVAS_MOST: u32 = crate::atlas::PAGE_MOST;
/// The most frames read.
pub(crate) const FRAMES_MOST: usize = 4096;
/// The most layers read.
const LAYERS_MOST: usize = 256;
/// The widest and tallest cel read: a cel may reach past its canvas, not this far.
const CEL_MOST: u32 = 2 * CANVAS_MOST;
/// The most bytes of pixels one cel holds once inflated.
const CEL_BYTES_MOST: usize = 64 << 20;
/// The most bytes of pixels all of a file's cels hold once inflated.
const ALL_BYTES_MOST: usize = 512 << 20;

/// How a pixel is kept: four bytes RGBA, two (a grey and its alpha), or one (a palette's
/// index).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Depth {
    Rgba,
    Grey,
    Indexed,
}

impl Depth {
    pub(crate) fn bytes(self) -> usize {
        match self {
            Depth::Rgba => 4,
            Depth::Grey => 2,
            Depth::Indexed => 1,
        }
    }
}

/// A layer, in the order the file gives them (bottom first).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Layer {
    pub(crate) name: String,
    /// Its flags: 1 visible, 8 the background, 64 a reference layer.
    pub(crate) flags: u16,
    /// 0 pictures, 1 a group, 2 a tilemap.
    pub(crate) kind: u16,
    /// How deep in groups it is: 0 at the top.
    pub(crate) level: u16,
    /// Its blend mode by number: 0 is normal; 0 for a group where the file says groups'
    /// blend modes are not kept.
    pub(crate) blend: u16,
    /// 0 to 255; 255 where the file says layers' opacity is not kept.
    pub(crate) opacity: u8,
}

/// What a cel holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Pixels {
    /// Its pixels, `w` by `h`, in the file's depth.
    Own { w: u32, h: u32, bytes: Vec<u8> },
    /// The same layer's cel in the frame of this number.
    Linked(u16),
    /// Tiles of a tileset, which the cook does not read: refused where it would be drawn.
    Tiles,
}

/// A cel: one layer's picture in one frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Cel {
    pub(crate) layer: u16,
    pub(crate) x: i16,
    pub(crate) y: i16,
    pub(crate) opacity: u8,
    /// Its z-index: drawn among the frame's cels by its layer's index plus this, the lower
    /// z-index first where those are equal (the format's NOTE.5).
    pub(crate) z: i16,
    pub(crate) pixels: Pixels,
}

/// A frame: how long it shows and its cels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Frame {
    /// In milliseconds: the header's speed where the frame says 0.
    pub(crate) duration: u16,
    pub(crate) cels: Vec<Cel>,
}

/// A tag: a run of frames with a name, a direction and a repeat count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Tag {
    pub(crate) name: String,
    pub(crate) from: u16,
    pub(crate) to: u16,
    /// 0 forward, 1 reverse, 2 ping-pong, 3 ping-pong reversed.
    pub(crate) direction: u8,
    /// 0 for ever, else how many times it plays.
    pub(crate) repeat: u16,
}

/// One key of a slice: from its frame on, its bounds, its nine-slice centre and its pivot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Key {
    pub(crate) frame: u32,
    /// Left, top, width, height on the canvas.
    pub(crate) bounds: [i32; 4],
    /// The centre's left, top, width and height, from the slice's top left.
    pub(crate) centre: Option<[i32; 4]>,
    /// From the slice's top left.
    pub(crate) pivot: Option<[i32; 2]>,
}

/// A slice: a named part of the canvas, with keys by frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Slice {
    pub(crate) name: String,
    pub(crate) keys: Vec<Key>,
}

/// What an Aseprite file holds, as far as the cook reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct File {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) depth: Depth,
    /// The index that is clear in an indexed file's layers (not its background).
    pub(crate) clear: u8,
    pub(crate) layers: Vec<Layer>,
    pub(crate) frames: Vec<Frame>,
    /// RGBA by index; empty where the file has none.
    pub(crate) palette: Vec<[u8; 4]>,
    pub(crate) tags: Vec<Tag>,
    pub(crate) slices: Vec<Slice>,
}

/// Reads little-endian numbers from a run of bytes, refusing what runs past its end.
struct Bytes<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Bytes<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(count).filter(|end| *end <= self.bytes.len());
        let end = end.ok_or("it ends in the middle of what it holds")?;
        let part = &self.bytes[self.at..end];
        self.at = end;
        Ok(part)
    }
    fn byte(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn word(&mut self) -> Result<u16, String> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn short(&mut self) -> Result<i16, String> {
        Ok(self.word()? as i16)
    }
    fn dword(&mut self) -> Result<u32, String> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn long(&mut self) -> Result<i32, String> {
        Ok(self.dword()? as i32)
    }
    fn string(&mut self) -> Result<String, String> {
        let length = usize::from(self.word()?);
        String::from_utf8(self.take(length)?.to_vec()).map_err(|_| "a name in it is not UTF-8".to_owned())
    }
    fn left(&self) -> usize {
        self.bytes.len() - self.at
    }
}

/// The file's magic number, after its size.
const MAGIC: u16 = 0xA5E0;
/// Each frame's magic number, after its size.
const FRAME_MAGIC: u16 = 0xF1FA;

/// Reads an Aseprite file, or says why it cannot, as the end of a sentence about the
/// file: "it is not an Aseprite file", "frame 3: its cel of layer 2 does not inflate".
pub(crate) fn read(bytes: &[u8]) -> Result<File, String> {
    let mut at = Bytes { bytes, at: 0 };
    let head = at.take(128).map_err(|_| "it is too short to be an Aseprite file".to_owned())?;
    let mut head = Bytes { bytes: head, at: 0 };
    let _size = head.dword()?;
    if head.word()? != MAGIC {
        return Err("it is not an Aseprite file (its header has not the number 0xA5E0)".to_owned());
    }
    let frame_count = usize::from(head.word()?);
    let (width, height) = (u32::from(head.word()?), u32::from(head.word()?));
    let depth = match head.word()? {
        32 => Depth::Rgba,
        16 => Depth::Grey,
        8 => Depth::Indexed,
        other => {
            return Err(format!(
            "its colour depth is {other} bits, and the cook reads 32 (RGBA), 16 (grayscale) and 8 (indexed)"
        ))
        }
    };
    let flags = head.dword()?;
    // A frame of duration 0 lasts this (the format's first change: files from before frames
    // had durations of their own).
    let speed = head.word()?;
    head.take(8)?;
    let clear = head.byte()?;
    if frame_count == 0 {
        return Err("it has no frame".to_owned());
    }
    if frame_count > FRAMES_MOST {
        return Err(format!("it has {frame_count} frames, and the cook reads {FRAMES_MOST} at most"));
    }
    if width == 0 || height == 0 || width > CANVAS_MOST || height > CANVAS_MOST {
        return Err(format!(
            "its canvas is {width} by {height}, and the cook reads one from 1 by 1 to {CANVAS_MOST} by {CANVAS_MOST}"
        ));
    }
    let mut file = File {
        width,
        height,
        depth,
        clear,
        layers: Vec::new(),
        frames: Vec::new(),
        palette: Vec::new(),
        tags: Vec::new(),
        slices: Vec::new(),
    };
    let mut old_palette: Vec<[u8; 4]> = Vec::new();
    let mut inflated = 0usize;
    for number in 0..frame_count {
        let in_frame = |reason: String| format!("frame {number}: {reason}");
        let size = at.dword().map_err(in_frame)? as usize;
        if size < 16 || size - 4 > at.left() {
            return Err(in_frame(format!(
                "it says it is {size} bytes long, and the file has {} left",
                at.left() + 4
            )));
        }
        let mut frame = Bytes { bytes: at.take(size - 4)?, at: 0 };
        if frame.word()? != FRAME_MAGIC {
            return Err(in_frame("its header has not the number 0xF1FA".to_owned()));
        }
        let old_count = frame.word()?;
        let duration = match frame.word()? {
            0 => speed,
            duration => duration,
        };
        frame.take(2)?;
        let new_count = frame.dword()?;
        let count = if new_count == 0 { u32::from(old_count) } else { new_count };
        let mut cels = Vec::new();
        for _ in 0..count {
            if frame.left() == 0 {
                break;
            }
            let size = frame.dword().map_err(in_frame)? as usize;
            if size < 6 || size - 4 > frame.left() {
                return Err(in_frame(format!(
                    "a chunk says it is {size} bytes long, and the frame has {} left",
                    frame.left() + 4
                )));
            }
            let kind = frame.word()?;
            let mut chunk = Bytes { bytes: frame.take(size - 6)?, at: 0 };
            match kind {
                0x2004 => {
                    if file.layers.len() >= LAYERS_MOST {
                        return Err(in_frame(format!("it has more than {LAYERS_MOST} layers")));
                    }
                    file.layers.push(layer(&mut chunk, flags).map_err(in_frame)?);
                }
                0x2005 => {
                    let cel = cel(&mut chunk, &file, &mut inflated)
                        .map_err(|reason| in_frame(format!("a cel: {reason}")))?;
                    cels.push(cel);
                }
                0x2019 => palette(&mut chunk, &mut file.palette).map_err(in_frame)?,
                0x0004 | 0x0011 => old(&mut chunk, &mut old_palette, kind == 0x0011).map_err(in_frame)?,
                0x2018 => tags(&mut chunk, &mut file.tags, frame_count).map_err(in_frame)?,
                0x2022 => file.slices.push(slice(&mut chunk).map_err(in_frame)?),
                // User data, cel extras, colour profiles, external files, masks, paths and
                // tilesets: not read.
                _ => {}
            }
        }
        file.frames.push(Frame { duration, cels });
    }
    if file.palette.is_empty() {
        file.palette = old_palette;
    }
    if file.depth == Depth::Indexed && file.palette.is_empty() {
        return Err("it is indexed and has no palette".to_owned());
    }
    Ok(file)
}

fn layer(chunk: &mut Bytes<'_>, flags: u32) -> Result<Layer, String> {
    let layer_flags = chunk.word()?;
    let kind = chunk.word()?;
    let level = chunk.word()?;
    chunk.take(4)?;
    let blend = chunk.word()?;
    let opacity = chunk.byte()?;
    chunk.take(3)?;
    let name = chunk.string()?;
    // A layer's opacity is kept where the header says so; a group's blend mode and opacity
    // only where it says that too (the format's NOTE.6).
    let group_kept = kind != 1 || flags & 2 != 0;
    let kept = flags & 1 != 0 && group_kept;
    Ok(Layer {
        name,
        flags: layer_flags,
        kind,
        level,
        blend: if group_kept { blend } else { 0 },
        opacity: if kept { opacity } else { 255 },
    })
}

fn cel(chunk: &mut Bytes<'_>, file: &File, inflated: &mut usize) -> Result<Cel, String> {
    let layer = chunk.word()?;
    let (x, y) = (chunk.short()?, chunk.short()?);
    let opacity = chunk.byte()?;
    let kind = chunk.word()?;
    let z = chunk.short()?;
    chunk.take(5)?;
    let named = |what: &str| match file.layers.get(usize::from(layer)) {
        Some(found) => format!("its layer \"{}\" {what}", found.name),
        None => format!("its layer {layer} {what}"),
    };
    if usize::from(layer) >= file.layers.len() {
        return Err(format!(
            "it is of layer {layer}, and the file has {} layers before it",
            file.layers.len()
        ));
    }
    let pixels = match kind {
        1 => {
            // A link to a cel that is itself a link is made a link to what that one shows, so
            // no chain is followed again for each frame.
            let to = chunk.word()?;
            let target = file
                .frames
                .get(usize::from(to))
                .and_then(|frame| frame.cels.iter().find(|cel| cel.layer == layer));
            match target.map(|cel| &cel.pixels) {
                Some(Pixels::Linked(further)) => Pixels::Linked(*further),
                _ => Pixels::Linked(to),
            }
        }
        0 | 2 => {
            let (w, h) = (u32::from(chunk.word()?), u32::from(chunk.word()?));
            if w > CEL_MOST || h > CEL_MOST {
                return Err(named(&format!(
                    "is {w} by {h}, and the cook reads a cel of {CEL_MOST} by {CEL_MOST} at most"
                )));
            }
            let size = w as usize * h as usize * file.depth.bytes();
            if size > CEL_BYTES_MOST || *inflated + size > ALL_BYTES_MOST {
                return Err(named("holds more pixels than the cook reads"));
            }
            *inflated += size;
            let rest = chunk.take(chunk.left())?;
            let bytes = match kind {
                0 => rest.get(..size).ok_or_else(|| named("ends before its pixels do"))?.to_vec(),
                _ => inflate(rest, size).map_err(|reason| named(&reason))?,
            };
            Pixels::Own { w, h, bytes }
        }
        3 => Pixels::Tiles,
        other => return Err(named(&format!("is a cel of kind {other}, which the format does not have"))),
    };
    Ok(Cel { layer, x, y, opacity, z, pixels })
}

/// Inflates a zlib stream into exactly `size` bytes: refused when it gives more or fewer.
fn inflate(stream: &[u8], size: usize) -> Result<Vec<u8>, String> {
    let out = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(stream, size)
        .map_err(|_| format!("is compressed, and does not inflate to the {size} bytes it should"))?;
    if out.len() != size {
        return Err(format!("is compressed, and inflates to {} bytes, not the {size} it should", out.len()));
    }
    Ok(out)
}

fn palette(chunk: &mut Bytes<'_>, palette: &mut Vec<[u8; 4]>) -> Result<(), String> {
    let size = chunk.dword()? as usize;
    let (first, last) = (chunk.dword()? as usize, chunk.dword()? as usize);
    chunk.take(8)?;
    if size > 256 || first > last || last >= size.max(1) {
        return Err(format!(
            "its palette is of {size} colours, changed from {first} to {last}, which the cook does not read"
        ));
    }
    palette.resize(size, [0, 0, 0, 255]);
    for entry in &mut palette[first..=last] {
        let flags = chunk.word()?;
        let rgba = chunk.take(4)?;
        *entry = [rgba[0], rgba[1], rgba[2], rgba[3]];
        if flags & 1 != 0 {
            chunk.string()?;
        }
    }
    Ok(())
}

/// The old palette chunks: packets of colours to skip and set; `six` for 0x0011, whose
/// values are 0 to 63.
fn old(chunk: &mut Bytes<'_>, palette: &mut Vec<[u8; 4]>, six: bool) -> Result<(), String> {
    let packets = chunk.word()?;
    let mut index = 0usize;
    for _ in 0..packets {
        index += usize::from(chunk.byte()?);
        let count = match chunk.byte()? {
            0 => 256,
            count => usize::from(count),
        };
        if index + count > 256 {
            return Err("its old palette reaches past 256 colours".to_owned());
        }
        if palette.len() < index + count {
            palette.resize(index + count, [0, 0, 0, 255]);
        }
        for entry in &mut palette[index..index + count] {
            let rgb = chunk.take(3)?;
            let scale =
                |value: u8| if six { ((u32::from(value.min(63)) * 255 + 31) / 63) as u8 } else { value };
            *entry = [scale(rgb[0]), scale(rgb[1]), scale(rgb[2]), 255];
        }
        index += count;
    }
    Ok(())
}

fn tags(chunk: &mut Bytes<'_>, tags: &mut Vec<Tag>, frames: usize) -> Result<(), String> {
    let count = chunk.word()?;
    chunk.take(8)?;
    for _ in 0..count {
        let (from, to) = (chunk.word()?, chunk.word()?);
        let direction = chunk.byte()?;
        let repeat = chunk.word()?;
        chunk.take(10)?;
        let name = chunk.string()?;
        if from > to || usize::from(to) >= frames {
            return Err(format!(
                "its tag \"{name}\" runs from frame {from} to frame {to}, and the file has frames 0 to {}",
                frames - 1
            ));
        }
        if direction > 3 {
            return Err(format!(
                "its tag \"{name}\" has the direction {direction}, which the format does not have"
            ));
        }
        tags.push(Tag { name, from, to, direction, repeat });
    }
    Ok(())
}

fn slice(chunk: &mut Bytes<'_>) -> Result<Slice, String> {
    let count = chunk.dword()? as usize;
    let flags = chunk.dword()?;
    chunk.dword()?;
    let name = chunk.string()?;
    let each = 20 + if flags & 1 != 0 { 16 } else { 0 } + if flags & 2 != 0 { 8 } else { 0 };
    if count.checked_mul(each).is_none_or(|need| need > chunk.left()) {
        return Err(format!("its slice \"{name}\" says it has {count} keys, more than its bytes hold"));
    }
    let mut keys = Vec::with_capacity(count);
    for _ in 0..count {
        let frame = chunk.dword()?;
        let bounds = [chunk.long()?, chunk.long()?, chunk.dword()? as i32, chunk.dword()? as i32];
        let centre = match flags & 1 {
            0 => None,
            _ => Some([chunk.long()?, chunk.long()?, chunk.dword()? as i32, chunk.dword()? as i32]),
        };
        let pivot = match flags & 2 {
            0 => None,
            _ => Some([chunk.long()?, chunk.long()?]),
        };
        if bounds[2] <= 0 || bounds[3] <= 0 || bounds[2] > CEL_MOST as i32 || bounds[3] > CEL_MOST as i32 {
            return Err(format!("its slice \"{name}\" is {} by {} at frame {frame}", bounds[2], bounds[3]));
        }
        keys.push(Key { frame, bounds, centre, pivot });
    }
    Ok(Slice { name, keys })
}
