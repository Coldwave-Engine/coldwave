//! The `[window]` table of a project file: the frame's size, its background, how
//! pictures are filtered and whether an exported game shows the splash.

use frost_gfx::Filter;

use super::{find, Item, Project, ProjectError, Reader};

/// The longest side of a frame, in pixels: what every graphics backend can draw into.
const LONGEST_SIDE: u64 = 4096;

impl Reader<'_> {
    /// Reads the `[window]` table into `project`.
    pub(super) fn window(&self, item: Item<'_, '_>, project: &mut Project) -> Result<(), ProjectError> {
        let window = self.table("window", item)?;
        self.only(window, "window.", &super::keys::names(super::keys::WINDOW))?;
        if let Some(item) = find(window, "fps") {
            let what = "the most pictures drawn a second (0: as many as the display shows)";
            project.display.fps =
                self.whole("window.fps", item, 0, u64::from(frost_core::FPS_MOST), what)? as u16;
        }
        if let Some(item) = find(window, "vsync") {
            let what = "true or false: whether a picture waits its turn for the display";
            project.vsync = item.get_ref().as_bool().ok_or_else(|| self.wrong("window.vsync", what, item))?;
        }
        if let Some(item) = find(window, "fit") {
            project.fill = match self.string("window.fit", item)?.as_str() {
                "letterbox" => false,
                "fill" => true,
                other => {
                    return Err(ProjectError::BadValue {
                        path: "window.fit".to_owned(),
                        problem: format!("is \"{other}\", but must be \"letterbox\" (the frame keeps its size, with bars beside it on a screen of another shape) or \"fill\" (the frame takes the screen's shape)."),
                        line: self.line(item.span().start),
                    })
                }
            };
        }
        // Read by every program with the protocol, which checks a game before it is
        // exported, and by a player that has `pixel`, which an export gives only a game
        // that asks for it: another player leaves the key as false.
        #[cfg(feature = "pixel")]
        if let Some(item) = find(window, "pixel") {
            let what = "true or false: whether the world is drawn pixel-perfect";
            project.pixel = item.get_ref().as_bool().ok_or_else(|| self.wrong("window.pixel", what, item))?;
            if project.pixel && project.space == frost_core::Space::Three {
                return Err(ProjectError::BadValue {
                    path: "window.pixel".to_owned(),
                    problem: "is true in a 3D game, but pixel-perfect drawing is a 2D game's: its world's quads on the frame's own pixels. Leave it out, or draw a 3D scene smaller with `[render] scale`.".to_owned(),
                    line: self.line(item.span().start),
                });
            }
            // A frame that takes the screen's shape has no whole number of pixels to keep.
            if project.pixel && project.fill {
                return Err(ProjectError::BadValue {
                    path: "window.pixel".to_owned(),
                    problem: "is true with `fit = \"fill\"`, but a pixel-perfect frame keeps its size, a whole number of the screen's pixels to each of its own, with bars beside it. Leave `fit` out, or `pixel`.".to_owned(),
                    line: self.line(item.span().start),
                });
            }
        }
        if let Some(item) = find(window, "safe") {
            project.under = match self.string("window.safe", item)?.as_str() {
                "inside" => Some(false),
                "under" => Some(true),
                other => {
                    return Err(ProjectError::BadValue {
                        path: "window.safe".to_owned(),
                        problem: format!("is \"{other}\", but must be \"inside\" (the frame is kept inside a phone's safe area, clear of its notch and home bar) or \"under\" (the frame is the whole screen and runs under them; `frame.safe()` says where they are)."),
                        line: self.line(item.span().start),
                    })
                }
            };
        }
        if let Some(item) = find(window, "orientation") {
            project.landscape = match self.string("window.orientation", item)?.as_str() {
                "landscape" => Some(true),
                "portrait" => Some(false),
                "any" => {
                    project.any_way = true;
                    None
                }
                other => {
                    return Err(ProjectError::BadValue {
                        path: "window.orientation".to_owned(),
                        problem: format!("is \"{other}\", but must be \"landscape\", \"portrait\" or \"any\": which way up a phone holds the game (\"any\": whichever way it is turned)."),
                        line: self.line(item.span().start),
                    })
                }
            };
        }
        if let Some(item) = find(window, "splash") {
            let what = "true or false: whether an exported game shows the engine's splash before it starts";
            project.splash =
                item.get_ref().as_bool().ok_or_else(|| self.wrong("window.splash", what, item))?;
        }
        if let Some(item) = find(window, "size") {
            let expected = "a list of two whole numbers: [width, height]";
            let sides = item.get_ref().as_array().filter(|sides| sides.len() == 2);
            let sides = sides.ok_or_else(|| self.wrong("window.size", expected, item))?;
            let side = |at: usize| {
                self.whole(&format!("window.size[{at}]"), &sides[at], 1, LONGEST_SIDE, "a side of the frame")
            };
            project.size = (side(0)? as u32, side(1)? as u32);
        }
        if let Some(item) = find(window, "background") {
            let colour = self.whole("window.background", item, 0, 0xff_ffff, "a colour (0xRRGGBB)")?;
            project.background = colour as u32;
        }
        if let Some(item) = find(window, "filter") {
            project.filter = match self.string("window.filter", item)?.as_str() {
                "nearest" => Filter::Nearest,
                "linear" => Filter::Linear,
                other => {
                    return Err(ProjectError::BadValue {
                        path: "window.filter".to_owned(),
                        problem: format!("is \"{other}\", but must be \"nearest\" or \"linear\"."),
                        line: self.line(item.span().start),
                    })
                }
            };
        }
        Ok(())
    }
}
