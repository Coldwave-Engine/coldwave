//! The JPEG reader, held to the bytes it gives: the same on every machine, or a recorded
//! run and a kept shot of a game with a JPEG picture would not hold on another. The files
//! in `tests/data/jpeg` were written once by `make.py` there (Pillow) and are kept.

use frost_assets::jpeg;
use frost_assets::sha256::sha256;

fn file(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/jpeg").join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Every kept file, with the SHA-256 of the RGBA bytes it decodes to. Each was looked at
/// beside libjpeg-turbo's reading of the same file when its sum was written: no channel
/// of any pixel is more than 3 levels from it (1 for grey and CMYK).
const KEPT: [(&str, &str); 9] = [
    ("base444.jpg", "sha256:a324551a0f3edd40b995d506c046fb2150f961100ab4ca97de078cd357bd7ae6"),
    ("base422.jpg", "sha256:3e9fca981e60e63815858dc53f0714796921bee15190dc54dadd275087f19bce"),
    ("base420.jpg", "sha256:6a62f6a42c9498061d100a62fcaf1e1be631683d96605fd174066e57d60c585c"),
    // The same picture and tables as base420.jpg, sent in passes: the same pixels.
    ("prog420.jpg", "sha256:6a62f6a42c9498061d100a62fcaf1e1be631683d96605fd174066e57d60c585c"),
    ("prog444.jpg", "sha256:2d3ae60227434af29553097f77ae6a48e6809462ece6a7f0a45a2d66e2637814"),
    ("restart.jpg", "sha256:cce6bd3b1212933eeed05e9ff395c93bed03c9e6f4ccd442e9c33a8f945e89c8"),
    ("grey.jpg", "sha256:e3c7a8217d9a0932fe7a6f32d629ed6489ec4c3b43dc035459e77799e3fd3e90"),
    ("cmyk.jpg", "sha256:d8c39d965df6187feb26835fa7ce0a5c8c01478e0ba32c915d608026c8695d24"),
    // base444.jpg with an EXIF orientation of 6 ("turn it a quarter"), which glTF says a
    // reader must not follow: the same pixels, 50 by 37 and not 37 by 50.
    ("turned.jpg", "sha256:a324551a0f3edd40b995d506c046fb2150f961100ab4ca97de078cd357bd7ae6"),
];

#[test]
fn each_kind_of_jpeg_decodes_to_the_bytes_kept_for_it() {
    for (name, sum) in KEPT {
        let (width, height, rgba) = jpeg::decode(&file(name)).unwrap_or_else(|why| panic!("{name}: {why}"));
        assert_eq!((width, height, rgba.len()), (50, 37, 50 * 37 * 4), "{name}");
        assert!(rgba.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 255), "{name}: a JPEG has no alpha");
        assert_eq!(sha256(&rgba), sum, "{name} decodes to other bytes than were kept");
        assert_eq!(jpeg::size(&file(name)), Ok((50, 37)), "{name}");
    }
    // A grey file is grey in every pixel, and the pattern's first bar is red.
    let (_, _, grey) = jpeg::decode(&file("grey.jpg")).unwrap();
    assert!(grey.as_chunks::<4>().0.iter().all(|pixel| pixel[0] == pixel[1] && pixel[1] == pixel[2]));
    for name in ["base444.jpg", "base420.jpg", "prog444.jpg", "cmyk.jpg"] {
        let (_, _, rgba) = jpeg::decode(&file(name)).unwrap();
        let [r, g, b, _] = rgba[(3 * 50 + 3) * 4..][..4] else { unreachable!() };
        assert!(r > 200 && g < 80 && b < 80, "{name}: the first bar is red, and reads {r} {g} {b}");
    }
}

/// Where the frame header's marker is: the first `FF Cn` that is one, walking segments.
fn frame_marker(file: &[u8]) -> usize {
    let mut at = 2;
    loop {
        assert_eq!(file[at], 0xff);
        if matches!(file[at + 1], 0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf) {
            return at;
        }
        at += 2 + usize::from(u16::from_be_bytes([file[at + 2], file[at + 3]]));
    }
}

#[test]
fn a_jpeg_this_engine_does_not_read_is_refused_by_name_with_what_to_do() {
    let whole = file("base420.jpg");
    let at = frame_marker(&whole);
    let refused = |change: &dyn Fn(&mut Vec<u8>)| {
        let mut changed = whole.clone();
        change(&mut changed);
        let reason = jpeg::decode(&changed).unwrap_err();
        assert!(reason.contains(jpeg::REFUSED), "{reason}");
        assert_eq!(frost_assets::refusal_code(&reason), "E0534", "{reason}");
        reason
    };
    // The kinds a frame header can name that the decoder has no code for.
    let cure =
        "save it again as an ordinary JPEG (baseline or progressive, 8 bits a channel) or as a PNG file";
    for (marker, kind) in [
        (0xc3, "lossless JPEG"),
        (0xc9, "arithmetic coding"),
        (0xca, "arithmetic coding"),
        (0xc5, "hierarchical JPEG"),
    ] {
        assert_eq!(
            refused(&|file| file[at + 1] = marker),
            format!("it is a JPEG file of a kind this engine does not read ({kind}): {cure}")
        );
    }
    assert_eq!(
        refused(&|file| file[at + 4] = 12),
        format!("it is a JPEG file of a kind this engine does not read (12 bits a sample): {cure}")
    );
    // No file is taken on its word about its size: refused before anything is allocated.
    let huge = refused(&|file| file[at + 5..at + 9].copy_from_slice(&[0xff, 0xff, 0xff, 0xff]));
    assert_eq!(
        huge,
        "it is a JPEG file of 65535 by 65535 pixels, and a side must be from 1 to 8192: scale it down"
    );
    let mut sized = whole.clone();
    sized[at + 5..at + 9].copy_from_slice(&[0xff, 0xff, 0xff, 0xff]);
    assert_eq!(jpeg::size(&sized), Err(huge), "the size is refused as the pixels are");
    assert!(refused(&|file| file[at + 7..at + 9].copy_from_slice(&[0, 0])).contains("of 0 by 37 pixels"));
    // Cut short: in its headers, and in its pixels (as little as its last byte).
    let cut = "the file is cut short or damaged. Export it again from the program that made it";
    assert_eq!(
        refused(&|file| file.truncate(at + 6)),
        format!("it is a JPEG file that ends inside its header: {cut}")
    );
    for less in [200, 19, 1] {
        assert_eq!(
            refused(&|file| file.truncate(whole.len() - less)),
            format!("it is a JPEG file that ends before its pixels do: {cut}")
        );
    }
    // Whole, and damaged where only the decoder notices: a table of codes that cannot be.
    let table = whole.windows(2).position(|pair| pair == [0xff, 0xc4]).unwrap();
    let damaged = refused(&|file| file[table + 5..table + 21].fill(0xff));
    assert!(damaged.starts_with("it is a JPEG file that is damaged ("), "{damaged}");
    assert!(
        damaged.ends_with(&format!("Export it again from the program that made it, or {cure}")),
        "{damaged}"
    );
    // Bytes after its end are let be.
    let mut longer = whole.clone();
    longer.extend([0u8; 9]);
    assert_eq!(jpeg::decode(&longer), jpeg::decode(&whole));
    // And what is no JPEG at all says so, with no code of a JPEG's.
    let not = jpeg::decode(b"\x89PNG\r\n\x1a\n").unwrap_err();
    assert!(not.starts_with("it is not a JPEG file") && !not.contains(jpeg::REFUSED), "{not}");
}

/// Every prefix of every kept file, and every kept file with one bit of each byte turned,
/// is read to an answer: an error for a file cut short, a picture or an error for a turned
/// bit (a JPEG carries no checksum, so many a turned bit is another picture), the same
/// answer each time, and never a panic or a wait. About 36,000 files of 50 by 37.
#[test]
fn no_cut_or_damaged_jpeg_makes_the_reader_panic_or_wait() {
    let started = std::time::Instant::now();
    for (name, _) in KEPT {
        let whole = file(name);
        for length in 0..whole.len() {
            let cut = jpeg::decode(&whole[..length]);
            assert!(cut.is_err(), "{name} cut to {length} bytes of {} read as a picture", whole.len());
        }
        for at in 0..whole.len() {
            let mut turned = whole.clone();
            turned[at] ^= 1 << (at % 8);
            let first = jpeg::decode(&turned);
            if let Ok((width, height, rgba)) = &first {
                assert_eq!(rgba.len(), (*width * *height * 4) as usize, "{name} byte {at}");
                assert!(*width <= 8192 && *height <= 8192, "{name} byte {at}");
            }
            if at % 16 == 0 {
                assert_eq!(jpeg::decode(&turned), first, "{name} byte {at}: the same answer twice");
            }
        }
    }
    assert!(started.elapsed().as_secs() < 120, "it took {:?}", started.elapsed());
}

/// A `.glb` of one triangle whose material's base colour is the picture `picture`, inside
/// the file, said to be of `mime`.
fn glb(picture: &[u8], mime: &str) -> Vec<u8> {
    let mut bin: Vec<u8> = [0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0]
        .iter()
        .flat_map(|number| number.to_le_bytes())
        .collect();
    bin.extend(picture);
    bin.resize(bin.len().next_multiple_of(4), 0);
    let mut json = format!(
        r#"{{"asset": {{"version": "2.0"}}, "buffers": [{{"byteLength": {}}}],
        "bufferViews": [{{"buffer": 0, "byteLength": 36}}, {{"buffer": 0, "byteOffset": 36, "byteLength": 24}},
            {{"buffer": 0, "byteOffset": 60, "byteLength": {}}}],
        "accessors": [{{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"}},
            {{"bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC2"}}],
        "images": [{{"bufferView": 2, "mimeType": "{mime}"}}], "textures": [{{"source": 0}}],
        "materials": [{{"pbrMetallicRoughness": {{"baseColorTexture": {{"index": 0}}}}}}],
        "meshes": [{{"primitives": [{{"attributes": {{"POSITION": 0, "TEXCOORD_0": 1}}, "material": 0}}]}}]}}"#,
        bin.len(),
        picture.len()
    )
    .into_bytes();
    json.resize(json.len().next_multiple_of(4), b' ');
    let mut file = b"glTF".to_vec();
    for word in [2, (28 + json.len() + bin.len()) as u32, json.len() as u32, 0x4e4f_534a] {
        file.extend(word.to_le_bytes());
    }
    file.extend(json);
    file.extend((bin.len() as u32).to_le_bytes());
    file.extend(0x004e_4942u32.to_le_bytes());
    file.extend(bin);
    file
}

fn none(name: &str) -> Result<Vec<u8>, String> {
    Err(format!("no {name}"))
}

fn cooked(path: &str, source: &[u8], profile: &str) -> Result<Vec<u8>, String> {
    frost_assets::cook_uncached(path, source, profile, &none).expect("an importer takes it")
}

#[test]
fn a_jpeg_file_is_cooked_as_a_picture_whatever_its_name_says() {
    let jpeg = file("prog444.jpg");
    let (width, height, rgba) = jpeg::decode(&jpeg).unwrap();
    let picture = frost_assets::Texture::picture(width, height, rgba);
    for name in ["art/wall.jpg", "art/wall.JPEG", "art/wall.png"] {
        let texture = frost_assets::Texture::from_bytes(&cooked(name, &jpeg, "desktop").unwrap()).unwrap();
        assert_eq!(texture, picture, "{name}: one level, a colour, the reader's pixels");
        assert_eq!(cooked(name, &jpeg, "web"), cooked(name, &jpeg, "desktop"), "{name}: every profile");
    }
    // And a PNG file under a JPEG's name is the PNG it is.
    let png = frost_assets::image::encode(2, 1, &[1, 2, 3, 4, 5, 6, 7, 8]);
    let texture =
        frost_assets::Texture::from_bytes(&cooked("art/dot.jpg", &png, "desktop").unwrap()).unwrap();
    assert_eq!(texture.rgba, [1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(frost_assets::picture::size(&png), Ok((2, 1)));
    assert_eq!(frost_assets::picture::size(&jpeg), Ok((50, 37)));
    // One that cannot be read is refused with a JPEG's own code, at any name.
    let reason = cooked("art/wall.jpg", &jpeg[..jpeg.len() / 2], "desktop").unwrap_err();
    assert_eq!(frost_assets::refusal_code(&reason), "E0534", "{reason}");
}

#[test]
fn a_jpeg_inside_a_model_is_cooked_with_every_level_and_a_bad_one_refuses_the_model_by_name() {
    let jpeg = file("base420.jpg");
    let (width, height, rgba) = jpeg::decode(&jpeg).unwrap();
    let made = frost_assets::Texture::made(width, height, rgba, true, 0);
    assert_eq!(made.mips.len(), 5, "50 by 37 down to 1 by 1");
    // Whatever the file calls it: its first bytes say what it is.
    for mime in ["image/jpeg", "image/png"] {
        let model =
            frost_assets::Model::from_bytes(&cooked("crate.glb", &glb(&jpeg, mime), "desktop").unwrap());
        assert_eq!(model.unwrap().picture(0).unwrap().unwrap(), made, "{mime}");
    }
    // For the web and a phone it is the file itself, and the same levels read back.
    let web =
        frost_assets::Model::from_bytes(&cooked("crate.glb", &glb(&jpeg, "image/jpeg"), "web").unwrap());
    let web = web.unwrap();
    assert_eq!(web.images[0].cooked[20], 4, "VTEX format 4");
    assert_eq!(web.images[0].cooked[24..], jpeg, "the file's own bytes");
    assert_eq!(web.picture(0).unwrap().unwrap(), made);
    // Asked for in blocks, which 50 by 37 cannot be: the same file, not a PNG of its pixels.
    let blocks = frost_assets::profile_in_blocks("web", Some(frost_assets::Faithful::Small));
    let asked = cooked("crate.glb", &glb(&jpeg, "image/jpeg"), &blocks).unwrap();
    assert_eq!(frost_assets::Model::from_bytes(&asked).unwrap().images, web.images);
    // Cut short, of a kind not read, or a JPEG by name only: the model is refused, saying
    // which picture and what to do, with a JPEG's code.
    let mut lossless = jpeg.clone();
    let at = frame_marker(&lossless);
    lossless[at + 1] = 0xc3;
    for (picture, said) in [
        (&jpeg[..jpeg.len() - 40], "its picture 0 inside it is a JPEG file that ends before its pixels do: "),
        (
            &lossless[..],
            "its picture 0 inside it is a JPEG file of a kind this engine does not read (lossless JPEG): ",
        ),
        (
            &b"RIFFnnnnWEBP"[..],
            "its picture 0 inside it is a JPEG file by its `mimeType`, and its bytes do not start as one: ",
        ),
    ] {
        let reason = cooked("crate.glb", &glb(picture, "image/jpeg"), "desktop").unwrap_err();
        assert!(reason.starts_with(said), "{reason}");
        assert_eq!(frost_assets::refusal_code(&reason), "E0534", "{reason}");
    }
}

#[test]
fn a_ground_s_layer_may_be_a_jpeg() {
    let mut heights = Vec::new();
    let mut encoder = png::Encoder::new(&mut heights, 4, 4);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.write_header().unwrap().write_image_data(&[0; 16]).unwrap();
    let grass = file("base444.jpg");
    let beside = |name: &str| match name {
        "h.png" => Ok(heights.clone()),
        "grass.jpg" => Ok(grass.clone()),
        other => Err(format!("no {other}")),
    };
    let text = b"heights = \"h.png\"\nsize = [3, 3]\nlow = 0\nhigh = 1\nlayers = [{ image = \"grass.jpg\", tile = 2 }]\n";
    let blob =
        frost_assets::cook_uncached("art/hill.ground.toml", text, "desktop", &beside).unwrap().unwrap();
    let ground = frost_assets::Ground::from_bytes(&blob).unwrap();
    let (_, _, rgba) = jpeg::decode(&grass).unwrap();
    assert_eq!((ground.layers[0].picture.width, ground.layers[0].picture.height), (50, 37));
    assert_eq!(ground.layers[0].picture.rgba, rgba);
}
