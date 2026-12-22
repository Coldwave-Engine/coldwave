//! The `[skins]` table of a project file: 2D skins, pictures bent by a skeleton's bones
//! (`frost_render`'s `skin2d.rs`).

use super::{find, Item, ProjectError, Reader};

/// A bone that moves a point: its name, the point's place in its units and its weight.
pub(crate) type Weighted = (String, [f32; 2], f32);

/// One skin as the project file writes it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SkinSpec {
    pub(crate) name: String,
    /// The picture.
    pub(crate) image: String,
    /// Each point: its place on the picture, in pixels, and the bones that move it, each
    /// with the point's place in its units and its weight.
    pub(crate) points: Vec<([f32; 2], Vec<Weighted>)>,
    /// Three points a triangle, by their place among the points.
    pub(crate) triangles: Vec<[u32; 3]>,
}

impl Reader<'_> {
    pub(super) fn skins(&self, item: Item<'_, '_>) -> Result<Vec<SkinSpec>, ProjectError> {
        let mut skins = Vec::new();
        for (name, item) in self.table("skins", item)? {
            let path = format!("skins.{}", name.get_ref());
            let skin = self.table(&path, item)?;
            self.only(skin, &format!("{path}."), &super::keys::names(super::keys::SKIN))?;
            let bad = |key: String, problem: &str, item: Item<'_, '_>| ProjectError::BadValue {
                path: key,
                problem: problem.to_owned(),
                line: self.line(item.span().start),
            };
            let [Some(image), Some(points), Some(triangles)] =
                ["image", "points", "triangles"].map(|key| find(skin, key))
            else {
                return Err(bad(path, "needs its `image`, its `points` and its `triangles`: `{ image = \"art/arm.png\", points = [{ at = [0, 0], bones = [{ bone = \"arm\", x = 0, y = 4 }] }, ...], triangles = [0, 1, 2] }`.", item));
            };
            let pair = |key: &str, item: Item<'_, '_>| -> Result<[f32; 2], ProjectError> {
                let sides = item.get_ref().as_array().filter(|sides| sides.len() == 2);
                let sides = sides.ok_or_else(|| self.wrong(key, "a list of two numbers", item))?;
                Ok([
                    self.number(&format!("{key}[0]"), &sides[0])?,
                    self.number(&format!("{key}[1]"), &sides[1])?,
                ])
            };
            let key = format!("{path}.points");
            let list =
                points.get_ref().as_array().ok_or_else(|| self.wrong(&key, "a list of tables", points))?;
            let mut read = Vec::new();
            for (at, item) in list.iter().enumerate() {
                let key = format!("{key}[{at}]");
                let point = self.table(&key, item)?;
                self.only(point, &format!("{key}."), &super::keys::names(super::keys::SKIN_POINT))?;
                let (Some(place), Some(bones)) = (find(point, "at"), find(point, "bones")) else {
                    return Err(bad(key, "needs its place on the picture `at`, in pixels, and the `bones` that move it: `{ at = [0, 0], bones = [{ bone = \"arm\", x = 0, y = 4 }] }`.", item));
                };
                let place = pair(&format!("{key}.at"), place)?;
                let bones_key = format!("{key}.bones");
                let bones = bones
                    .get_ref()
                    .as_array()
                    .ok_or_else(|| self.wrong(&bones_key, "a list of tables", bones))?;
                let mut by = Vec::new();
                for (at, item) in bones.iter().enumerate() {
                    let key = format!("{bones_key}[{at}]");
                    let bone = self.table(&key, item)?;
                    self.only(bone, &format!("{key}."), &super::keys::names(super::keys::SKIN_BONE))?;
                    let Some(named) = find(bone, "bone") else {
                        return Err(bad(key, "needs the `bone` that moves the point, and the point's place in its units, `x` and `y`.", item));
                    };
                    let number = |name: &str, default: f32| match find(bone, name) {
                        Some(item) => self.number(&format!("{key}.{name}"), item),
                        None => Ok(default),
                    };
                    let weight = number("weight", 1.0)?;
                    by.push((
                        self.string(&format!("{key}.bone"), named)?,
                        [number("x", 0.0)?, number("y", 0.0)?],
                        weight,
                    ));
                }
                let sum: f32 = by.iter().map(|(_, _, weight)| weight).sum();
                if by.is_empty() || (sum - 1.0).abs() > 0.001 {
                    return Err(bad(bones_key, "are the bones that move the point, one or more, their `weight`s adding up to 1 (one bone alone: 1, left out).", item));
                }
                read.push((place, by));
            }
            let key = format!("{path}.triangles");
            let list = triangles
                .get_ref()
                .as_array()
                .ok_or_else(|| self.wrong(&key, "a list of whole numbers", triangles))?;
            if list.is_empty() || list.len() % 3 != 0 || read.is_empty() {
                return Err(bad(key, "are its triangles, three of its points each, by their place among the `points` counted from 0: `[0, 1, 2, 1, 3, 2]`.", triangles));
            }
            let most = read.len() as u64 - 1;
            let corners = list
                .iter()
                .enumerate()
                .map(|(at, item)| {
                    Ok(self.whole(&format!("{key}[{at}]"), item, 0, most, "a point of this skin")? as u32)
                })
                .collect::<Result<Vec<u32>, ProjectError>>()?;
            skins.push(SkinSpec {
                name: name.get_ref().to_string(),
                image: self.string(&format!("{path}.image"), image)?,
                points: read,
                triangles: corners.chunks(3).map(|three| [three[0], three[1], three[2]]).collect(),
            });
        }
        Ok(skins)
    }
}

#[cfg(test)]
mod tests {
    use crate::project::parse;

    #[test]
    fn a_skin_s_points_name_their_bones_and_its_triangles_its_points() {
        let with = |skin: &str| format!("scene = \"a\"\n[skins.arm]\nimage = \"arm.png\"\n{skin}\n");
        let two = "points = [{ at = [0, 0], bones = [{ bone = \"upper\", y = 2 }] }, { at = [8, 4], bones = [{ bone = \"upper\", x = 4, weight = 0.25 }, { bone = \"lower\", weight = 0.75 }] }, { at = [0, 4], bones = [{ bone = \"lower\" }] }]";
        let project = parse(&with(&format!("{two}\ntriangles = [0, 1, 2]"))).unwrap().unwrap();
        let skin = &project.skins[0];
        assert_eq!(
            (skin.name.as_str(), skin.image.as_str(), &skin.triangles[..]),
            ("arm", "arm.png", &[[0, 1, 2]][..])
        );
        assert_eq!(skin.points[0], ([0.0, 0.0], vec![("upper".to_owned(), [0.0, 2.0], 1.0)]));
        assert_eq!(skin.points[1].1[1], ("lower".to_owned(), [0.0, 0.0], 0.75));
        assert!(project.images.contains(&"arm.png".to_owned()), "its picture is loaded with the game");
        let refused = |skin: &str| parse(&with(skin)).unwrap_err().to_string();
        let past = refused(&format!("{two}\ntriangles = [0, 1, 3]"));
        assert!(past.contains("skins.arm.triangles[2]") && past.contains("from 0 to 2"), "{past}");
        let shy = refused(&format!("{two}\ntriangles = [0, 1]"));
        assert!(shy.contains("three of its points each"), "{shy}");
        let heavy = refused(
            "points = [{ at = [0, 0], bones = [{ bone = \"a\", weight = 0.5 }] }]\ntriangles = [0, 0, 0]",
        );
        assert!(heavy.contains("skins.arm.points[0].bones") && heavy.contains("adding up to 1"), "{heavy}");
    }
}
