//! Bundled port instructions and companion files, shared by every client.
use std::collections::BTreeMap;

/// The port skills' sources, one copy each; `port_files` puts the shared ones in every skill.
const PORT_COMMON: [(&str, &str); 6] = [
    ("loop.md", include_str!("../../../frost_cli/port/common/loop.md")),
    ("coldwave_scene.py", include_str!("../../../frost_cli/port/common/coldwave_scene.py")),
    ("port_status.py", include_str!("../../../frost_cli/port/common/port_status.py")),
    ("port_expect.py", include_str!("../../../frost_cli/port/common/port_expect.py")),
    ("models.py", include_str!("../../../frost_cli/port/common/models.py")),
    ("gltf_scene.py", include_str!("../../../frost_cli/port/common/gltf_scene.py")),
];
const PORT_OWN: [(&str, &str, &str); 12] = [
    ("unity", "SKILL.md", include_str!("../../../frost_cli/port/unity/SKILL.md")),
    ("unity", "unity-api.md", include_str!("../../../frost_cli/port/unity/unity-api.md")),
    ("unity", "unity_scene.py", include_str!("../../../frost_cli/port/unity/unity_scene.py")),
    ("unity", "unity_yaml.py", include_str!("../../../frost_cli/port/common/unity_yaml.py")),
    ("godot", "SKILL.md", include_str!("../../../frost_cli/port/godot/SKILL.md")),
    ("godot", "godot-api.md", include_str!("../../../frost_cli/port/godot/godot-api.md")),
    ("godot", "godot_scene.py", include_str!("../../../frost_cli/port/godot/godot_scene.py")),
    ("defold", "SKILL.md", include_str!("../../../frost_cli/port/defold/SKILL.md")),
    ("defold", "defold-api.md", include_str!("../../../frost_cli/port/defold/defold-api.md")),
    ("defold", "defold_scene.py", include_str!("../../../frost_cli/port/defold/defold_scene.py")),
    ("unreal", "SKILL.md", include_str!("../../../frost_cli/port/unreal/SKILL.md")),
    ("unreal", "unreal-api.md", include_str!("../../../frost_cli/port/unreal/unreal-api.md")),
];
const PORT_UNREAL_INPUT: &str = include_str!("../../../frost_cli/port/unreal/unreal_input.py");
/// The four port skills, each a folder with everything it runs: `port-from-ENGINE/...`.
pub(super) fn port_files() -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    for engine in ["unity", "godot", "defold", "unreal"] {
        for (name, text) in PORT_COMMON {
            files.insert(format!("port-from-{engine}/{name}"), text.into());
        }
    }
    for (engine, name, text) in PORT_OWN {
        files.insert(format!("port-from-{engine}/{name}"), text.into());
    }
    files.insert("port-from-unreal/unreal_input.py".into(), PORT_UNREAL_INPUT.into());
    files
}
