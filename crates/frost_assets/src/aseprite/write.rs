//! A small Aseprite file writer, for tests and fixtures: written from the format's public
//! description, as the reader is, so a test needs no art tool and no file from elsewhere.

/// A layer to write.
#[derive(Clone, Debug)]
pub(crate) struct Layer {
    pub(crate) name: String,
    pub(crate) flags: u16,
    pub(crate) kind: u16,
    pub(crate) level: u16,
    pub(crate) blend: u16,
    pub(crate) opacity: u8,
}

impl Layer {
    /// A visible normal layer of pictures at the top level.
    pub(crate) fn new(name: &str) -> Self {
        Self { name: name.to_owned(), flags: 1 | 2, kind: 0, level: 0, blend: 0, opacity: 255 }
    }
}

/// How a cel's pixels are written.
#[derive(Clone, Debug)]
pub(crate) enum Pixels {
    Raw {
        w: u16,
        h: u16,
        bytes: Vec<u8>,
    },
    Compressed {
        w: u16,
        h: u16,
        bytes: Vec<u8>,
    },
    Linked(u16),
    /// A chunk's body given whole, after the cel's common fields.
    Other {
        kind: u16,
        body: Vec<u8>,
    },
}

/// A cel to write.
#[derive(Clone, Debug)]
pub(crate) struct Cel {
    pub(crate) layer: u16,
    pub(crate) x: i16,
    pub(crate) y: i16,
    pub(crate) opacity: u8,
    pub(crate) z: i16,
    pub(crate) pixels: Pixels,
}

impl Cel {
    pub(crate) fn new(layer: u16, x: i16, y: i16, pixels: Pixels) -> Self {
        Self { layer, x, y, opacity: 255, z: 0, pixels }
    }
}

/// A frame to write.
#[derive(Clone, Debug, Default)]
pub(crate) struct Frame {
    pub(crate) duration: u16,
    pub(crate) cels: Vec<Cel>,
}

/// A tag to write.
#[derive(Clone, Debug)]
pub(crate) struct Tag {
    pub(crate) name: String,
    pub(crate) from: u16,
    pub(crate) to: u16,
    pub(crate) direction: u8,
    pub(crate) repeat: u16,
}

/// A slice key to write: frame, bounds, centre, pivot.
pub(crate) type Key = (u32, [i32; 4], Option<[i32; 4]>, Option<[i32; 2]>);

/// A slice to write.
#[derive(Clone, Debug)]
pub(crate) struct Slice {
    pub(crate) name: String,
    pub(crate) keys: Vec<Key>,
}

/// A whole file to write.
#[derive(Clone, Debug)]
pub(crate) struct Sprite {
    pub(crate) width: u16,
    pub(crate) height: u16,
    /// 32, 16 or 8.
    pub(crate) depth: u16,
    pub(crate) flags: u32,
    pub(crate) clear: u8,
    pub(crate) layers: Vec<Layer>,
    pub(crate) frames: Vec<Frame>,
    /// RGBA, written as a new palette chunk in the first frame where not empty.
    pub(crate) palette: Vec<[u8; 4]>,
    /// RGB, written as an old palette chunk (0x0004) in the first frame where not empty.
    pub(crate) old_palette: Vec<[u8; 3]>,
    pub(crate) tags: Vec<Tag>,
    pub(crate) slices: Vec<Slice>,
    /// Chunks written into the first frame as they are: kind and body (user data, a
    /// colour profile).
    pub(crate) extra: Vec<(u16, Vec<u8>)>,
}

impl Sprite {
    /// An RGBA sprite of this size with no frame.
    pub(crate) fn new(width: u16, height: u16) -> Self {
        Self {
            width,
            height,
            depth: 32,
            flags: 1,
            clear: 0,
            layers: Vec::new(),
            frames: Vec::new(),
            palette: Vec::new(),
            old_palette: Vec::new(),
            tags: Vec::new(),
            slices: Vec::new(),
            extra: Vec::new(),
        }
    }

    /// The file's bytes.
    pub(crate) fn bytes(&self) -> Vec<u8> {
        let mut frames = Vec::new();
        for (number, frame) in self.frames.iter().enumerate() {
            let mut chunks: Vec<(u16, Vec<u8>)> = Vec::new();
            if number == 0 {
                if !self.old_palette.is_empty() {
                    let mut body = Vec::new();
                    put16(&mut body, 1);
                    body.push(0);
                    body.push(if self.old_palette.len() == 256 { 0 } else { self.old_palette.len() as u8 });
                    for rgb in &self.old_palette {
                        body.extend(rgb);
                    }
                    chunks.push((0x0004, body));
                }
                for layer in &self.layers {
                    let mut body = Vec::new();
                    for word in [layer.flags, layer.kind, layer.level, 0, 0, layer.blend] {
                        put16(&mut body, word);
                    }
                    body.push(layer.opacity);
                    body.extend([0; 3]);
                    string(&mut body, &layer.name);
                    if layer.kind == 2 {
                        put32(&mut body, 0);
                    }
                    chunks.push((0x2004, body));
                }
                if !self.palette.is_empty() {
                    let mut body = Vec::new();
                    put32(&mut body, self.palette.len() as u32);
                    put32(&mut body, 0);
                    put32(&mut body, self.palette.len() as u32 - 1);
                    body.extend([0; 8]);
                    for rgba in &self.palette {
                        put16(&mut body, 0);
                        body.extend(rgba);
                    }
                    chunks.push((0x2019, body));
                }
                if !self.tags.is_empty() {
                    let mut body = Vec::new();
                    put16(&mut body, self.tags.len() as u16);
                    body.extend([0; 8]);
                    for tag in &self.tags {
                        put16(&mut body, tag.from);
                        put16(&mut body, tag.to);
                        body.push(tag.direction);
                        put16(&mut body, tag.repeat);
                        body.extend([0; 6]);
                        body.extend([0, 0, 0]);
                        body.push(0);
                        string(&mut body, &tag.name);
                    }
                    chunks.push((0x2018, body));
                }
                for slice in &self.slices {
                    let mut body = Vec::new();
                    let centre = slice.keys.iter().any(|key| key.2.is_some());
                    let pivot = slice.keys.iter().any(|key| key.3.is_some());
                    put32(&mut body, slice.keys.len() as u32);
                    put32(&mut body, u32::from(centre) | u32::from(pivot) << 1);
                    put32(&mut body, 0);
                    string(&mut body, &slice.name);
                    for (frame, bounds, centre_of, pivot_of) in &slice.keys {
                        put32(&mut body, *frame);
                        for value in bounds {
                            put32(&mut body, *value as u32);
                        }
                        if centre {
                            for value in centre_of.unwrap_or_default() {
                                put32(&mut body, value as u32);
                            }
                        }
                        if pivot {
                            for value in pivot_of.unwrap_or_default() {
                                put32(&mut body, value as u32);
                            }
                        }
                    }
                    chunks.push((0x2022, body));
                }
                chunks.extend(self.extra.iter().cloned());
            }
            for cel in &frame.cels {
                let mut body = Vec::new();
                put16(&mut body, cel.layer);
                put16(&mut body, cel.x as u16);
                put16(&mut body, cel.y as u16);
                body.push(cel.opacity);
                let kind = match &cel.pixels {
                    Pixels::Raw { .. } => 0,
                    Pixels::Linked(_) => 1,
                    Pixels::Compressed { .. } => 2,
                    Pixels::Other { kind, .. } => *kind,
                };
                put16(&mut body, kind);
                put16(&mut body, cel.z as u16);
                body.extend([0; 5]);
                match &cel.pixels {
                    Pixels::Raw { w, h, bytes } => {
                        put16(&mut body, *w);
                        put16(&mut body, *h);
                        body.extend(bytes);
                    }
                    Pixels::Compressed { w, h, bytes } => {
                        put16(&mut body, *w);
                        put16(&mut body, *h);
                        body.extend(miniz_oxide::deflate::compress_to_vec_zlib(bytes, 6));
                    }
                    Pixels::Linked(to) => put16(&mut body, *to),
                    Pixels::Other { body: rest, .. } => body.extend(rest),
                }
                chunks.push((0x2005, body));
            }
            let mut out = Vec::new();
            let size: usize = 16 + chunks.iter().map(|(_, body)| body.len() + 6).sum::<usize>();
            put32(&mut out, size as u32);
            put16(&mut out, 0xF1FA);
            put16(&mut out, chunks.len().min(0xFFFF) as u16);
            put16(&mut out, frame.duration);
            out.extend([0; 2]);
            put32(&mut out, chunks.len() as u32);
            for (kind, body) in chunks {
                put32(&mut out, body.len() as u32 + 6);
                put16(&mut out, kind);
                out.extend(body);
            }
            frames.push(out);
        }
        let mut head = Vec::new();
        let size: usize = 128 + frames.iter().map(Vec::len).sum::<usize>();
        put32(&mut head, size as u32);
        put16(&mut head, 0xA5E0);
        put16(&mut head, self.frames.len() as u16);
        put16(&mut head, self.width);
        put16(&mut head, self.height);
        put16(&mut head, self.depth);
        put32(&mut head, self.flags);
        put16(&mut head, 100);
        head.extend([0; 8]);
        head.push(self.clear);
        head.extend([0; 3]);
        put16(&mut head, self.palette.len().max(self.old_palette.len()) as u16);
        head.extend([1, 1]);
        put16(&mut head, 0);
        put16(&mut head, 0);
        put16(&mut head, 16);
        put16(&mut head, 16);
        head.resize(128, 0);
        head.extend(frames.concat());
        head
    }
}

fn put16(out: &mut Vec<u8>, value: u16) {
    out.extend(value.to_le_bytes());
}

fn put32(out: &mut Vec<u8>, value: u32) {
    out.extend(value.to_le_bytes());
}

fn string(out: &mut Vec<u8>, text: &str) {
    put16(out, text.len() as u16);
    out.extend(text.as_bytes());
}

/// RGBA pixels of one colour, `w` by `h`.
pub(crate) fn fill(w: u16, h: u16, rgba: [u8; 4]) -> Vec<u8> {
    rgba.repeat(usize::from(w) * usize::from(h))
}
