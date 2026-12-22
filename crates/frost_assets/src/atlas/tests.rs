use super::*;

fn pixel(page: &Page, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * page.texture.width + x) * 4) as usize;
    page.texture.rgba[at..at + 4].try_into().unwrap()
}

#[cfg(feature = "cook")]
mod cooked {
    use super::super::pack::{packed, Options, Picture};
    use super::*;

    const SHELVES: Options = Options { trim: false, rotate: false, most: PAGE_MOST, tight: false };

    fn solid(name: &str, w: u32, h: u32, colour: [u8; 4]) -> Picture {
        Picture { name: name.to_owned(), w, h, rgba: colour.repeat((w * h) as usize) }
    }

    /// A picture `w` by `h`, clear but for a solid rectangle `[x, y, w, h]` whose every
    /// pixel says where it is: red its column, green its row.
    fn framed(name: &str, (w, h): (u32, u32), solid: [u32; 4]) -> Picture {
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in solid[1]..solid[1] + solid[3] {
            for x in solid[0]..solid[0] + solid[2] {
                let at = ((y * w + x) * 4) as usize;
                rgba[at..at + 4].copy_from_slice(&[(x * 10) as u8, (y * 10) as u8, 99, 255]);
            }
        }
        Picture { name: name.to_owned(), w, h, rgba }
    }

    /// The pixel a frame shows at `(x, y)` of its first picture, read back off its page
    /// through its trim and turn: None outside the part kept.
    fn shown(atlas: &Atlas, name: &str, x: u32, y: u32) -> Option<[u8; 4]> {
        let frame = atlas.frame(name).unwrap();
        let (kw, kh) = frame.kept();
        let (a, b) = (x.checked_sub(frame.source[0])?, y.checked_sub(frame.source[1])?);
        if a >= kw || b >= kh {
            return None;
        }
        let (px, py) = if frame.turned { (kh - 1 - b, a) } else { (a, b) };
        Some(pixel(&atlas.pages[frame.page as usize], frame.x + px, frame.y + py))
    }

    #[test]
    fn pictures_are_packed_whole_with_their_edges_copied_out_and_read_back() {
        let atlas = packed(
            vec![
                solid("run_1", 4, 2, [255, 0, 0, 255]),
                solid("idle", 3, 5, [0, 255, 0, 255]),
                solid("run_0", 4, 2, [0, 0, 255, 128]),
            ],
            SHELVES,
        )
        .unwrap();
        let names: Vec<&str> = atlas.frames.iter().map(|frame| frame.name.as_str()).collect();
        assert_eq!(names, ["idle", "run_0", "run_1"], "by name");
        let page = &atlas.pages[0];
        assert_eq!(page.texture.width, 16, "the smallest page");
        // Tallest first: idle at the top left inside its border, run_0 beside it; run_1
        // does not fit the rest of that shelf and starts the next.
        let idle = atlas.frame("idle").unwrap();
        assert_eq!((idle.x, idle.y, idle.w, idle.h), (1, 1, 3, 5));
        let run_0 = atlas.frame("run_0").unwrap();
        assert_eq!((run_0.x, run_0.y, run_0.w, run_0.h), (6, 1, 4, 2));
        let run_1 = atlas.frame("run_1").unwrap();
        assert_eq!((run_1.x, run_1.y), (1, 8));
        assert_eq!(page.texture.height, 11, "as tall as its shelves");
        for (x, y) in [(1, 1), (3, 5), (0, 0), (4, 6), (0, 3)] {
            assert_eq!(pixel(page, x, y), [0, 255, 0, 255], "({x}, {y})");
        }
        assert_eq!(pixel(page, 5, 0), [0, 0, 255, 128], "run_0's corner, copied out");
        assert!(atlas.frames.iter().all(Frame::plain));
        let bytes = atlas.to_bytes();
        assert_eq!(&bytes[..8], b"VATL\x01\0\0\0", "an atlas of nothing new is version 1, as it always was");
        assert_eq!(Atlas::from_bytes(&bytes), Ok(atlas));
    }

    #[test]
    fn frames_past_one_page_go_on_more_and_one_larger_than_a_page_is_refused() {
        let big: Vec<_> = (0..5).map(|at| solid(&format!("wall_{at}"), 2040, 2040, [9, 9, 9, 255])).collect();
        let atlas = packed(big, SHELVES).unwrap();
        assert_eq!(atlas.pages.len(), 2, "four on the first page, one on the second");
        assert_eq!(atlas.frame("wall_4").unwrap().page, 1);
        assert_eq!(atlas.pages[1].texture.width, 2048, "the last page as small as holds it");
        let bytes = atlas.to_bytes();
        assert_eq!(&bytes[4..8], &2u32.to_le_bytes(), "two pages: version 2");
        assert_eq!(Atlas::from_bytes(&bytes), Ok(atlas));
        let huge = packed(vec![solid("sky", 4095, 10, [0; 4])], SHELVES).unwrap_err();
        assert!(huge.starts_with(TOO_LARGE), "{huge}");
        assert!(huge.ends_with("\"sky\" is 4097 by 12 with its border of a pixel"), "{huge}");
        let same =
            cook::unique(&[Frame::whole("a", [0, 0, 1, 1]), Frame::whole("a", [1, 0, 1, 1])]).unwrap_err();
        assert_eq!(same, "two of its frames are called \"a\"");
    }

    #[test]
    fn a_trimmed_turned_frame_shows_every_pixel_of_its_picture_where_it_was() {
        // On a page of 32, the wide one fits beside the tall one only turned.
        let options = Options { trim: true, rotate: true, most: 32, tight: true };
        let pictures = || {
            vec![
                framed("tall", (10, 30), [2, 1, 6, 28]),
                framed("wide", (30, 8), [1, 1, 28, 6]),
                framed("full", (6, 6), [0, 0, 6, 6]),
                framed("clear", (5, 5), [0, 0, 0, 0]),
            ]
        };
        let atlas = packed(pictures(), options).unwrap();
        let tall = atlas.frame("tall").unwrap();
        assert_eq!(tall.source, [2, 1, 10, 30], "kept from (2, 1) of a picture 10 by 30");
        assert_eq!(tall.kept(), (6, 28));
        let clear = atlas.frame("clear").unwrap();
        assert_eq!((clear.kept(), clear.source), ((1, 1), [0, 0, 5, 5]), "a clear picture keeps a pixel");
        assert!(atlas.frame("wide").unwrap().turned, "it packs tighter turned");
        assert_eq!(atlas.pages.len(), 1);
        for picture in pictures() {
            for y in 0..picture.h {
                for x in 0..picture.w {
                    let at = ((y * picture.w + x) * 4) as usize;
                    let own: [u8; 4] = picture.rgba[at..at + 4].try_into().unwrap();
                    match shown(&atlas, &picture.name, x, y) {
                        Some(found) => assert_eq!(found, own, "{} at ({x}, {y})", picture.name),
                        None => {
                            assert_eq!(own[3], 0, "{} at ({x}, {y}) is cut and was not clear", picture.name)
                        }
                    }
                }
            }
        }
        let bytes = atlas.to_bytes();
        assert_eq!(Atlas::from_bytes(&bytes), Ok(atlas.clone()));
        assert_eq!(
            packed(pictures(), options).unwrap().to_bytes(),
            bytes,
            "the same pictures, the same bytes"
        );
    }

    #[test]
    fn a_small_largest_page_spills_tight_packing_onto_more_pages() {
        let options = Options { trim: false, rotate: false, most: 32, tight: true };
        let many: Vec<_> = (0..9).map(|at| solid(&format!("f{at}"), 14, 14, [at as u8, 0, 0, 255])).collect();
        let atlas = packed(many, options).unwrap();
        // Four cells of 16 to a page of 32.
        assert_eq!(atlas.pages.len(), 3);
        assert_eq!(atlas.pages.iter().map(|page| page.texture.width).collect::<Vec<_>>(), [32, 32, 16]);
        for frame in &atlas.frames {
            let page = &atlas.pages[frame.page as usize];
            assert_eq!(pixel(page, frame.x, frame.y)[0], frame.name[1..].parse::<u8>().unwrap());
        }
    }

    #[cfg(feature = "cook")]
    fn png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = ::png::Encoder::new(&mut file, width, height);
        encoder.set_color(::png::ColorType::Rgba);
        encoder.write_header().unwrap().write_image_data(rgba).unwrap();
        file
    }

    #[test]
    fn an_atlas_file_names_its_pictures_by_patterns_or_cuts_a_sheet() {
        let listed: Vec<String> =
            ["hero/run_0.png", "hero/run_1.png", "hero/notes.txt", "coins.png"].map(str::to_owned).to_vec();
        let beside = |file: &str| match file {
            "hero/run_0.png" => Ok(png(2, 2, &[10; 16])),
            "hero/run_1.png" => Ok(png(2, 2, &[20; 16])),
            "coins.png" => Ok(png(4, 2, &(0..32).collect::<Vec<u8>>())),
            other => Err(format!("no {other}")),
        };
        let cooked = |text: &str| {
            cook::cook(text.as_bytes(), &listed, &beside).map(|bytes| Atlas::from_bytes(&bytes).unwrap())
        };
        let packed = cooked("pictures = [\"hero/*.png\"]").unwrap();
        assert_eq!(
            packed.frames.iter().map(|frame| frame.name.as_str()).collect::<Vec<_>>(),
            ["run_0", "run_1"]
        );
        assert_eq!(
            cook::files(b"pictures = [\"hero/*.png\"]", &listed).unwrap(),
            ["hero/run_0.png", "hero/run_1.png"]
        );
        let sheet = cooked("sheet = \"coins.png\"\ngrid = [2, 2]\nnames = [\"a\", \"b\"]").unwrap();
        assert_eq!(sheet.frames[1], Frame::whole("b", [2, 0, 2, 2]));
        assert_eq!(
            (sheet.pages[0].texture.width, sheet.pages[0].texture.height),
            (4, 2),
            "a sheet is kept as it is"
        );
        let pivoted =
            cooked("pictures = [\"hero/*.png\"]\n[pivots]\n\"run_*\" = [1, 2]\nrun_1 = [0.5, 1]").unwrap();
        assert_eq!(pivoted.frame("run_0").unwrap().pivot, Some([1.0, 2.0]), "by a pattern");
        assert_eq!(pivoted.frame("run_1").unwrap().pivot, Some([0.5, 1.0]), "its own name before a pattern");
        let on_sheet =
            cooked("sheet = \"coins.png\"\ngrid = [2, 2]\nnames = [\"a\"]\npivots = { a = [1, 2] }").unwrap();
        assert_eq!(on_sheet.frames[0].pivot, Some([1.0, 2.0]), "a sheet's frames take pivots too");
        let refused = |text: &str| cooked(text).unwrap_err();
        assert_eq!(refused("pictures = [\"hero/*.gif\"]"), "its pattern \"hero/*.gif\" does not end in .png");
        assert_eq!(
            refused("pictures = [\"ghosts/*.png\"]"),
            "its pattern \"ghosts/*.png\": it matches no file"
        );
        assert!(refused("sheet = \"coins.png\"\ngrid = [2, 2]\nnames = [\"a\", \"b\", \"c\"]")
            .starts_with("it names 3 cells"));
        assert!(refused("sheet = \"coins.png\"").starts_with("a `sheet` needs `grid"));
        assert!(refused("pictures = [\"hero/*.png\"]\nsheet = \"coins.png\"").starts_with("it has both"));
        assert!(refused("frames = 3").starts_with("it has `frames`"));
        assert_eq!(
            refused("sheet = \"coins.png\"\ngrid = [2, 2]\ntrim = true"),
            "`trim` goes with `pictures`: a sheet is kept as it is"
        );
        assert!(refused("pictures = [\"hero/*.png\"]\npage = 8").starts_with("`page` must be"));
        assert!(refused("pictures = [\"hero/*.png\"]\ntrim = 1").starts_with("`trim` must be"));
        assert_eq!(
            refused("pictures = [\"hero/*.png\"]\n[pivots]\n\"walk_*\" = [1, 2]"),
            "its pattern \"walk_*\" in `pivots` matches no frame"
        );
        assert_eq!(
            refused("pictures = [\"hero/*.png\"]\n[pivots]\n\"run_*\" = [1, 2]\n\"*_1\" = [0, 0]"),
            "its pattern \"*_1\" and the pattern \"run_*\" in `pivots` both give \"run_1\" a pivot: give it its own"
        );
        assert!(refused("pictures = [\"hero/*.png\"]\n[pivots]\nrun_0 = 3").contains("must be two numbers"));
    }
}

#[test]
fn a_wrong_atlas_says_why() {
    let atlas = Atlas {
        frames: vec![Frame::whole("a", [0, 0, 2, 1])],
        pages: vec![Page { texture: Texture::picture(2, 1, vec![1; 8]), blocks: None }],
    };
    let bytes = atlas.to_bytes();
    assert_eq!(Atlas::from_bytes(&bytes).unwrap(), atlas);
    assert_eq!(Atlas::from_bytes(b"VTEX").unwrap_err(), "it is not a cooked atlas");
    let mut later = bytes.clone();
    later[4] = 3;
    assert!(Atlas::from_bytes(&later).unwrap_err().contains("version 3"));
    let past = Atlas { frames: vec![Frame::whole("b", [1, 0, 2, 1])], ..atlas.clone() };
    assert_eq!(Atlas::from_bytes(&past.to_bytes()).unwrap_err(), "its frame \"b\" reaches past its page");
    let elsewhere =
        Atlas { frames: vec![Frame { page: 1, ..Frame::whole("c", [0, 0, 1, 1]) }], ..atlas.clone() };
    assert_eq!(
        Atlas::from_bytes(&elsewhere.to_bytes()).unwrap_err(),
        "its frame \"c\" is on a page it does not have"
    );
    let turned = Frame {
        turned: true,
        source: [1, 0, 2, 2],
        pivot: Some([1.5, 0.25]),
        ..Frame::whole("d", [0, 0, 2, 1])
    };
    let read = Atlas::from_bytes(&Atlas { frames: vec![turned.clone()], ..atlas }.to_bytes()).unwrap();
    assert_eq!(read.frames, [turned], "version 2 keeps the turn, the trim and the pivot");
}

/// A page whose sides are no whole number of 4 pixels goes into blocks at its own size: its
/// last blocks hold its edge again, as a lone picture's do, never clear pixels a blend at
/// the edge of its last frame would read, and a sprite of the page is the page's size.
#[cfg(feature = "cook")]
#[test]
fn an_odd_page_in_blocks_keeps_its_size_and_its_edge() {
    let rgba: Vec<u8> =
        (0..30 * 18u32).flat_map(|at| [(at % 30 * 8) as u8, (at / 30 * 12) as u8, 90, 255]).collect();
    let atlas = Atlas {
        frames: Vec::new(),
        pages: vec![Page { texture: Texture::picture(30, 18, rgba), blocks: None }],
    };
    let made =
        Atlas::from_bytes(&Atlas::in_blocks(atlas.to_bytes(), Some(crate::Faithful::Any)).unwrap()).unwrap();
    let page = &made.pages[0];
    assert_eq!((page.texture.width, page.texture.height), (30, 18), "its own size");
    let (file, _) = Texture::ktx2_in(page.blocks.as_ref().unwrap()).unwrap();
    assert_eq!(crate::ktx2::head(file).unwrap(), crate::ktx2::Head { width: 30, height: 18, levels: 1 });
}
