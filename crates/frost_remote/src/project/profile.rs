//! `profile`: the defaults a game starts from, by where it is played. A profile fills in
//! only what the project file leaves out; anything written wins.
//!
//! | Profile | `[window] fit` | `orientation` | touch controls |
//! | --- | --- | --- | --- |
//! | `desktop` (left out) | letterbox | the frame's shape | made from the actions, drawn once a finger touches |
//! | `phone` | fill | the frame's shape | made from the actions, drawn from the start on a phone |
//! | `web` | fill | the frame's shape | as desktop; and the game is meant for a browser, as with `[web]` |
//! | `handheld` | fill | landscape | as desktop |
//!
//! The touch controls are `touch.rs`'s, and every profile has them: on a phone a game is
//! played by touch whatever it was made for. A project that writes `[input] fingers` has
//! its own and no others; `fingers = []` has none.

use super::touch::Layout;
use super::{find, Item, Project, ProjectError, Reader};

/// Where a game is played, which decides the defaults of what its project leaves out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Profile {
    /// A window on a computer: the defaults every project had before there were profiles.
    #[default]
    Desktop,
    /// A phone: the frame fills the screen, the controls are there.
    Phone,
    /// A browser, on a computer or a phone.
    Web,
    /// A handheld computer held on its side, with a pad and a touch screen.
    Handheld,
}

impl Profile {
    /// Every profile, in the order the reference lists them.
    pub const ALL: [Profile; 4] = [Profile::Desktop, Profile::Phone, Profile::Web, Profile::Handheld];

    /// The profile a project file names, or none.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|profile| profile.name() == name)
    }

    /// What a project file writes for it.
    pub fn name(self) -> &'static str {
        match self {
            Profile::Desktop => "desktop",
            Profile::Phone => "phone",
            Profile::Web => "web",
            Profile::Handheld => "handheld",
        }
    }

    /// Whether a game that writes no `[window] fit` fills the screen.
    fn fills(self) -> bool {
        self != Profile::Desktop
    }
}

impl Reader<'_> {
    /// The top-level `profile`.
    pub(super) fn profile(&self, item: Item<'_, '_>) -> Result<Profile, ProjectError> {
        let name = self.string("profile", item)?;
        Profile::named(&name).ok_or_else(|| ProjectError::BadValue {
            path: "profile".to_owned(),
            problem: format!(
                "is \"{name}\", but must be \"desktop\" (the same as leaving it out), \"phone\", \"web\" or \"handheld\": where the game is played, which decides the defaults of what the file leaves out."
            ),
            line: self.line(item.span().start),
        })
    }
}

/// Fills in what `project` leaves out from its profile, and makes its touch controls when
/// it writes no `fingers`. Called once the whole file is read.
pub(super) fn apply(project: &mut Project, root: super::Table<'_, '_>) {
    let profile = project.profile;
    let window = find(root, "window").and_then(|window| window.get_ref().as_table());
    let written = |key: &str| window.is_some_and(|window| find(window, key).is_some());
    if !written("fit") {
        project.fill = profile.fills();
    }
    if profile == Profile::Handheld && project.landscape.is_none() {
        project.landscape = Some(true);
    }
    if profile == Profile::Web {
        project.for_web = true;
    }
    project.named_keys = super::input::named_keys(project);
    if !project.fingers_written {
        project.fingers = Layout::of(project).slots;
    }
}

/// The line `frost check` prints of what the profile supplied (none for a project that
/// names no profile and has no touch controls: nothing to say), and the touch controls
/// as `frost check --explain-touch` prints them: `fingers` as a project file would write
/// them. `None` for a text that is not a project file or does not read.
pub fn profile_report(text: &str) -> Option<(Option<String>, String)> {
    let project = super::parse(text).ok()??;
    let profile = project.profile;
    let mut said = Vec::new();
    let named = match project.profile_written {
        true => format!("{} profile", profile.name()),
        false => "desktop profile (the default)".to_owned(),
    };
    let root = toml::de::DeTable::parse(text).ok()?;
    let window = find(root.get_ref(), "window").and_then(|window| window.get_ref().as_table());
    let written = |key: &str| window.is_some_and(|window| find(window, key).is_some());
    if !written("fit") {
        said.push(if project.fill { "fill" } else { "letterbox" }.to_owned());
    }
    if !written("orientation") && profile != Profile::Desktop {
        let (width, height) = project.size;
        let way = if project.landscape.unwrap_or(width >= height) { "landscape" } else { "portrait" };
        said.push(way.to_owned());
    }
    if profile == Profile::Web && find(root.get_ref(), "web").is_none() {
        said.push("a browser's page".to_owned());
    }
    let layout = Layout::of(&project);
    let quiet = project.named_keys.is_empty()
        && !project.profile_written
        && !project.fingers_written
        && layout.slots.is_empty();
    let touch = match project.fingers_written {
        true if project.fingers.is_empty() => "no touch controls (`fingers = []`)".to_owned(),
        true => format!("your {} finger slot{}", project.fingers.len(), plural(project.fingers.len())),
        false if layout.slots.is_empty() => "no touch controls: no action has a key".to_owned(),
        false => {
            let when = match profile {
                Profile::Phone => "",
                _ => ", drawn once a finger touches",
            };
            format!("{} from your actions{when}", layout.counted())
        }
    };
    said.push(touch);
    let (back, by_name): (Vec<&String>, Vec<&String>) =
        project.named_keys.iter().partition(|given| given.starts_with("Back to "));
    if !by_name.is_empty() {
        let by_name: Vec<&str> = by_name.iter().map(|given| given.as_str()).collect();
        said.push(format!("keys by name for {}", by_name.join(", ")));
    }
    // Android's Back added to the game's own keys; one given by name is said above.
    if let Some(back) =
        back.first().filter(|_| !project.named_keys.iter().any(|given| given == "pause" || given == "menu"))
    {
        said.push(format!("{back} (added to your keys)"));
    }
    let line = format!("{named}: {}", said.join(", "));
    let explain = match project.fingers_written {
        true => "# The project writes its own `fingers`: those are its touch controls.\n".to_owned(),
        false => layout.explained(),
    };
    Some(((!quiet).then_some(line), explain))
}

/// "s" for any number but 1.
pub(super) fn plural(count: usize) -> &'static str {
    if count == 1 {
        ""
    } else {
        "s"
    }
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::*;

    fn read(text: &str) -> Project {
        parse(&format!("scene = \"a.toml\"\n{text}")).unwrap().unwrap()
    }

    #[test]
    fn a_profile_fills_in_only_what_the_file_leaves_out() {
        assert!(!read("").fill, "no profile: letterbox, as before");
        assert!(read("profile = \"phone\"\n").fill);
        assert!(!read("profile = \"phone\"\n[window]\nfit = \"letterbox\"\n").fill, "written wins");
        assert!(read("profile = \"web\"\n").for_web);
        assert_eq!(read("profile = \"handheld\"\n").landscape, Some(true));
        assert_eq!(
            read("profile = \"handheld\"\n[window]\norientation = \"portrait\"\n").landscape,
            Some(false)
        );
        assert_eq!(read("profile = \"phone\"\n").landscape, None, "from the frame's shape");
        let wrong = parse("scene = \"a.toml\"\nprofile = \"tablet\"\n").unwrap_err();
        assert_eq!(wrong.line(), Some(2));
        assert!(wrong.to_string().contains("\"phone\""), "{wrong}");
    }

    #[test]
    fn check_says_what_the_profile_gave_in_one_line() {
        let game = "scene = \"a.toml\"\nprofile = \"phone\"\n[input]\nactions = [\"move_x\", \"move_y\", \"jump\", \"fire\", \"pause\"]\n[input.keys]\nmove_x = { negative = \"A\", positive = \"D\" }\nmove_y = { negative = \"S\", positive = \"W\" }\njump = \"Space\"\nfire = \"J\"\npause = \"Escape\"\n";
        let (line, explain) = profile_report(game).unwrap();
        assert_eq!(
            line.unwrap(),
            "phone profile: fill, landscape, 1 stick + 2 buttons + 1 corner button from your actions, Back to pause (added to your keys)"
        );
        assert!(explain.contains("fingers = ["), "{explain}");
        assert_eq!(profile_report("scene = \"a.toml\"\n").unwrap().0, None, "nothing to say");
        let bare = profile_report("scene = \"a.toml\"\nprofile = \"desktop\"\n").unwrap().0;
        assert_eq!(bare.unwrap(), "desktop profile: letterbox, no touch controls: no action has a key");
        let own = "scene = \"a.toml\"\n[input]\nactions = [\"go\"]\nfingers = [{ region = { x = -1, y = -1, w = 2, h = 2 }, press = \"go\" }]\n";
        assert_eq!(
            profile_report(own).unwrap().0.unwrap(),
            "desktop profile (the default): letterbox, your 1 finger slot"
        );
        assert!(profile_report("not a project").is_none());
        // Actions alone: their names give them keys, and the keys give them controls.
        let bare = "scene = \"a.toml\"\nprofile = \"phone\"\n[input]\nactions = [\"move_x\", \"move_y\", \"jump\", \"pause\", \"glide\"]\n";
        assert_eq!(
            profile_report(bare).unwrap().0.unwrap(),
            "phone profile: fill, landscape, 1 stick + 1 button + 1 corner button from your actions, keys by name for move_x, move_y, jump, pause"
        );
        let written = read("[input]\nactions = [\"jump\"]\n[input.keys]\njump = \"K\"\n");
        assert_eq!(written.keys.len(), 1, "a key written is the only key");
    }

    /// The actions Android's Back reaches, as the project's keys say once it is read.
    fn backs(text: &str) -> Vec<String> {
        let project = read(text);
        project
            .keys
            .iter()
            .filter(|bound| bound.positive == "Back")
            .map(|bound| bound.action.clone())
            .collect()
    }

    #[test]
    fn a_pause_with_keys_of_its_own_gets_back_unless_back_is_bound_elsewhere() {
        // A 2D port's way: its own pause keys, no Back. Back is added to them.
        let own = "[input]\nactions = [\"fire\", \"pause\"]\n[input.keys]\nfire = \"J\"\npause = [\"Escape\", \"P\", \"PadStart\"]\n";
        assert_eq!(backs(own), ["pause"]);
        let (line, _) = profile_report(&format!("scene = \"a.toml\"\nprofile = \"phone\"\n{own}")).unwrap();
        assert!(line.unwrap().ends_with(", Back to pause (added to your keys)"));
        // A pause with no keys gets Back by its name, once.
        assert_eq!(backs("[input]\nactions = [\"pause\"]\n"), ["pause"]);
        // Back bound to anything is the game's own choice, left as it is.
        let elsewhere =
            "[input]\nactions = [\"pause\", \"map\"]\n[input.keys]\npause = \"Escape\"\nmap = \"Back\"\n";
        assert_eq!(backs(elsewhere), ["map"]);
        // No pause or menu: the interface's back, else an action named back or cancel.
        let ui = "[input]\nactions = [\"go\", \"leave\"]\n[input.keys]\ngo = \"Enter\"\nleave = \"Q\"\n[ui]\naccept = \"go\"\nback = \"leave\"\n";
        assert_eq!(backs(ui), ["leave"]);
        assert_eq!(backs("[input]\nactions = [\"cancel\"]\n[input.keys]\ncancel = \"X\"\n"), ["cancel"]);
        // Nothing that pauses or goes back: Back stays the system's.
        assert!(backs("[input]\nactions = [\"jump\"]\n[input.keys]\njump = \"K\"\n").is_empty());
    }
}
