//! The words of a joint's name, as models are named by people and by exporters.

/// A name in pieces: lower case, cut where a letter meets a digit, a capital follows a
/// small letter, or anything else stands between.
pub(super) fn pieces(name: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut last: Option<char> = None;
    for c in name.chars() {
        let cut = match last {
            None => true,
            Some(before) => {
                !c.is_ascii_alphanumeric()
                    || !before.is_ascii_alphanumeric()
                    || (c.is_ascii_digit() != before.is_ascii_digit())
                    || (c.is_ascii_uppercase() && before.is_ascii_lowercase())
            }
        };
        if c.is_ascii_alphanumeric() {
            match (cut, out.last_mut()) {
                (false, Some(piece)) => piece.push(c.to_ascii_lowercase()),
                _ => out.push(c.to_ascii_lowercase().to_string()),
            }
        }
        last = Some(c);
    }
    out
}

/// What a name has after its word: a side, or that it is a joint. A number is none either.
const AFTER: [&str; 9] = ["l", "r", "left", "right", "joint", "jnt", "bone", "bn", "jt"];

/// Whether a joint of this name is an eye that turns: its last word is (`Eye_L`, `mixamorig:LeftEye`,
/// `DEF-eye.L.001`, `eyeball_r`), which a brow's, a lid's, an eyepatch's or a pair of glasses' is not.
pub fn is_eye(name: &str) -> bool {
    // Few names have the letters at all, and a pose asks this of every joint.
    if !name.as_bytes().windows(3).any(|part| part.eq_ignore_ascii_case(b"eye")) {
        return false;
    }
    let words = pieces(name);
    let word = |word: &&String| !AFTER.contains(&word.as_str()) && !word.as_bytes()[0].is_ascii_digit();
    let last = words.iter().rev().find(word);
    last.is_some_and(|word| ["eye", "eyes", "eyeball", "eyeballs"].iter().any(|eye| word.ends_with(eye)))
}

#[cfg(test)]
mod tests {
    use super::is_eye;

    #[test]
    fn an_eye_is_a_joint_whose_last_word_is_eye() {
        for name in [
            "Eye_L",
            "eye.R",
            "EYE_l",
            "mixamorig:LeftEye",
            "DEF-eye.L.001",
            "J_Adj_R_FaceEye",
            "CC_Base_L_Eye",
            "eyeball_r",
            "leye",
            "Eyes",
            "eye_joint_02",
        ] {
            assert!(is_eye(name), "{name}");
        }
        for name in [
            "eyepatch",
            "eyeglasses_L",
            "eyebrow_L",
            "Eyelid_R",
            "Eye_Lid_L",
            "eye_target_l",
            "eyelash",
            "Head",
        ] {
            assert!(!is_eye(name), "{name}");
        }
    }
}
