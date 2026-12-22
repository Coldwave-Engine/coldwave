//! Assets: where the game's files came from, as their source notes say.

use super::*;

pub(super) const ASSETS_FROM: Command = Command {
    name: "assets.from",
    summary: "Use to inspect an asset's origin, licence note and whether its bytes changed since import.",
    about: "Says where one file of the game came from: its source note (the `.from.toml` file beside it, which the editor writes when a person keeps a service's result or says where a brought file came from), the file's hash now, and whether it changed since the note recorded it as it came. A file with no note was made by hand. A note that does not parse is a problem here, never a reason the game does not load. The engine never writes a note and never calls a service.",
    trust: Trust::Read,
    read_only: true,
    params: &[field("path", Kind::Text, "The file's path from the project file's folder, as the game names it: art/slime.png.")],
    result: &[
        field("path", Kind::Text, "The file asked about."),
        field("note", Kind::Record, "The note's fields as written (service, through, model, asked, like, try, seed, made, kept, terms, licence, cost, from, came, changed, by, and any other), a date and time as its text. null when the file has no note or it does not parse."),
        field("note_file", Kind::Text, "The note's path, the file's whole name and .from.toml: art/slime.png.from.toml. null when there is none."),
        field("hash", Kind::Text, "The file as it is now: sha256: and 64 hexadecimal digits."),
        field("came", Kind::Text, "The hash the note recorded of the file as it arrived, or null."),
        field("changed", Kind::Scalar, "true when the note recorded a hash and the file no longer has it."),
        field("by", Kind::Text, "How it was made: \"service\", \"brought\" or \"hand\": the note's own by, else service when it names one, brought when it says where from, hand with no note."),
        field("problem", Kind::Text, "Why the note could not be read, as FILE:LINE: what; null when it was, or there is none."),
    ],
    run: run::assets_from,
};

pub(super) const ASSETS_SOURCES: Command = Command {
    name: "assets.sources",
    summary: "Use to review all loaded assets and missing licence notes before export or credits review.",
    about: "Lists every file the game loads, in the order an export copies them, with how it was made and its licence as its note says, and the files a service made or a person brought with neither a licence in the note nor the service's terms saved beside it (warning W1410, which frost check and frost export give too; saved terms are enough, since the engine cannot judge them). For the editor's Sources and the export's credits.txt.",
    trust: Trust::Read,
    read_only: true,
    params: &[],
    result: &[
        field("files", Kind::Records, "{path, by, service, model, licence, terms, noted, changed, problem}: by as assets.from gives it; service, model and licence as the note says, empty when it says none; terms the path of the terms file saved beside it (art/slime.png.terms.txt, or the one the note names), empty when none is there; noted whether a note was read; changed and problem as assets.from gives them."),
        field("unlicensed", Kind::Texts, "The paths of the files a service made or a person brought with neither a licence named nor terms saved."),
    ],
    run: run::assets_sources,
};

pub(super) const ASSETS_COOKED: Command = Command {
    name: "assets.cooked",
    summary: "Use to inspect a cooked asset's dimensions, atlas frames or mesh parts and diagnose cook errors. Cooks the file if needed.",
    about: "Says what the cook makes of one file of the game, as the game loads it: for a picture its size, for an atlas (a .atlas.toml file) its pages and every frame on them, for a model each part with its vertices, triangles and the triangles the cook left out. Cooked through the program's cache when it keeps one, so a second ask finds it there; a changed key says the file was cooked again. A file not cooked yet is cooked by the ask itself: no answer means \"not cooked yet\". Every field is in every answer, null where it does not apply. A file the cook refuses is still an answer, a success, with `problem`: never a failed command. A path the game does not load is refused (BadParams), naming the files assets.sources lists.",
    trust: Trust::Read,
    read_only: true,
    params: &[field("path", Kind::Text, "The file's path from the project file's folder, with `/`, as assets.sources gives it: art/hero.atlas.toml.")],
    result: &[
        field("path", Kind::Text, "The file asked about."),
        field("importer", Kind::Text, "The importer that cooks it: \"image\", \"model\", \"shape\" (a model written as text) or \"atlas\"; null for a file the game reads as written (a script, a scene, a sound)."),
        field("key", Kind::Text, "The cache key it is kept under, 64 hexadecimal digits: another key means it was cooked again. null when the program keeps no cache or the cook refused it."),
        field("picture", Kind::Record, "{width, height, levels, srgb}: a picture's size in pixels and how many levels it has; for an atlas, its first page (all of them are in `pages`). srgb is whether it is sampled as a colour (true) or as data, a normal map's numbers (false); a 2D picture and an atlas's page are one level, a colour. null for a model."),
        field("frames", Kind::Records, "An atlas's frames, {name, x, y, w, h, page, rotated, trim, pivot}: x, y, w, h in pixels on its page as it lies there, x from the page's left and y from its top, downward; page its page, counted from 0; rotated whether it lies a quarter turn clockwise (w and h then the kept part's height and width); trim {x, y, w, h}, where the kept part sat in its first picture and that picture's size ({0, 0, w, h} for a frame not trimmed), which is the size a sprite draws it at; pivot {x, y}, the point of the first picture that stands on Transform in pixels from its top left, or null for its middle. In the atlas's order (by name, for patterns). A sprite names one by its name in Sprite.frame. null for what is not an atlas."),
        field("pages", Kind::Records, "An atlas's pages, each {width, height, levels, srgb} as `picture` says one: more than one when its frames do not fit its largest page. null for what is not an atlas."),
        field("parts", Kind::Records, "A model's parts, {mesh, part, vertices, triangles, left_out, material}: each mesh's parts counted from 0; triangles at the whole level; left_out the file's triangles with a vertex twice once welded, which the cook does not keep, 0 when none; material its name, or null; paint what that material is, or null: {base_color, base_color_texture, metallic, roughness, metallic_roughness_texture, normal_texture, normal_scale, occlusion_texture, occlusion_strength, emissive_texture, emissive, alpha_mode, alpha_cutoff, double_sided, uv}, the factors as the model gives them (base_color with alpha and emissive times its strength, in linear light; normal_scale and occlusion_strength 1 where the model says none), alpha_mode \"opaque\", \"mask\" or \"blend\", uv the base colour picture's texture transform {offset, rotation, scale} that every picture of it is read through, each picture by its path in the game when it is beside the model or #N for the model's Nth picture inside it, null for none. A model's whole count left out is the sum over its parts. null for what is not a model."),
        field("clips", Kind::Records, "A model's clips, {name, seconds, loops}, from the rig the cook keeps in it (its glTF animations): what a Pose plays, by name; seconds the last key of any channel, loops whether it ends where it began. [] for a model with none; null for what is not a model."),
        field("bones", Kind::Records, "A model's bones, {name, parent}: the joints of its skins in the order they name them, parent the joint each is under (null for a root). [] for a model with no skin; null for what is not a model."),
        field("problem", Kind::Text, "Why the cook refuses the file, as one sentence with its code first (E0526: ..., E0527 a part left with no triangle, E0530 a frame larger than the atlas's largest page, E0532 an atlas's pattern that matches nothing, E0534 a JPEG picture that cannot be read, E0537 a model's packed buffer view that does not unpack, E0538 a KTX2 picture that cannot be read); null when it cooks."),
    ],
    run: crate::cooked::assets_cooked,
};

#[cfg(feature = "render")]
pub(super) const ASSETS_PICTURES: Command = Command {
    name: "assets.pictures",
    summary: "Use when a game takes too much graphics memory: lists every picture it loads with the bytes a device holds of it, which are in blocks (KTX2), and what the rest would save.",
    about: "Says what the game's pictures (its sprites', its atlases' pages and the ones its models are painted with) take of a graphics device's memory, worked out from each picture's size and levels as its file says them, with nothing estimated and no device needed. A KTX2 picture a model is painted with is held in the device's own blocks (ASTC, BC7 or ETC2: 16 bytes for 4 by 4 pixels, a quarter of RGBA); so is a sprite's or an atlas's page the game asks for in blocks (`[pictures] sprites`), of any size; another sprite's is read as RGBA, and so is a model's whose sides are not whole blocks. The game's `[pictures]` table says which is used where a model's texture names both a KTX2 picture and a plain one. `frost export` and `frost check --costs` print `line`; the reference's optimize page (Graphics memory) says how a model is packed.",
    trust: Trust::Read,
    read_only: true,
    params: &[],
    result: &[
        field("use", Kind::Text, "The project's `[pictures] use`: \"ktx2\" (a KTX2 picture that is there is used; what leaving it out means) or \"plain\"."),
        field("count", Kind::Integer, "How many pictures the game loaded."),
        field("in_blocks", Kind::Integer, "How many of them a device holds in blocks."),
        field("could_be_in_blocks", Kind::Integer, "How many are not in blocks and would be as KTX2: a model's plain pictures whose sides are whole blocks."),
        field("gpu_bytes", Kind::Integer, "The bytes of graphics memory the pictures take on a device with blocks, every level counted."),
        field("gpu_bytes_plain", Kind::Integer, "The same with every picture as RGBA: what the game takes with `use = \"plain\"`, or on a device with no blocks."),
        field("gpu_bytes_blocks", Kind::Integer, "The same with every picture that can be in blocks in them: what packing the models' pictures as KTX2 comes to."),
        field("line", Kind::Text, "The one line `frost export` prints of this."),
        field("hint", Kind::Text, "What KTX2 would save, as one sentence, when no picture is in blocks and the saving is 16 MB or more; else null."),
        field("pictures", Kind::Records, "{name, of, form, width_px, height_px, levels, in_blocks, gpu_bytes, gpu_bytes_plain, gpu_bytes_blocks}, in the order they were read: name a sprite's picture or one beside a model by its path, one inside a model as MODEL#PLACE; of \"model\" or \"sprite\"; form \"ktx2\" or \"plain\"; gpu_bytes_blocks null for one that is never in blocks."),
    ],
    run: crate::pictured::assets_pictures,
};

pub(super) const ASSETS_PICTURE: Command = Command {
    name: "assets.picture",
    summary: "Use to preview a model, shape file, image or atlas apart from the running game, from one angle or from named views side by side, optionally at an animation pose. Needs a graphics adapter.",
    about: "Draws one model file of the game alone, off-screen, for an asset viewer: apart from the served game, in a world and on a graphics device of its own, so the game's world, step, checksum, device and what render.passes last counted are untouched, whether the game is stopped or playing. The model is framed to its box at rest unless a distance is asked, seen from yaw and pitch round the box's middle, lit by a fixed plain light (a light that is everywhere at 0.35 and a white sun from the eye's upper left, 40 degrees above and 30 to the side, whichever way the eye looks) in front of a dark grey (1d2027), at a moment of one of its clips when asked (a glTF animation of its nodes: a mesh its node moves is moved, a skinned mesh is bent by its joints), with its skeleton over it when asked. A model is kept while its file and buffers are the same, so a second ask draws and reads back only. A picture (.png) or an atlas (.atlas.toml) is answered as itself (an atlas's page), shrunk to fit inside width and height and never made larger, with view and bounds null. A shape file (.shape.toml) is a model: asked for, it is cooked as it stands (a shape the cook refuses is refused here with the cook's code, line and fix), so one call after a change to its text answers what it became. With views in place of yaw and pitch, the model is drawn once from each named side, the pictures side by side in one PNG. A file that is not one of those is refused in words, as is a clip the model has not.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        field("path", Kind::Text, "The file's path from the project file's folder, with `/`: art/hero.glb. Any file of the game's folder, loaded by the game or not."),
        field("width", Kind::Integer, "The picture's width in pixels, 1 to 4096, exactly (a picture or an atlas: the most)."),
        field("height", Kind::Integer, "The picture's height in pixels, 1 to 4096."),
        optional("yaw", Kind::Number, "Degrees the eye goes round the box's middle about +y: 0 looks at the model's front (from +z, along -z), 90 from +x. With pitch, unless views is given."),
        optional("pitch", Kind::Number, "Degrees the eye is above the box's middle, looking down at it: -89 to 89."),
        optional("views", Kind::Texts, "In place of yaw and pitch: one to five of \"front\" (yaw 0, pitch 0), \"side\" (90, 0), \"top\" (0, 89), \"three-quarter\" (35, 25) and \"back\" (180, 0), each a picture of width by height, left to right in one PNG."),
        optional("distance", Kind::Number, "How far the eye is from the box's middle, in the model's units. Left out: far enough that the ball round the box fits the picture both ways, with a twentieth to spare."),
        optional("clip", Kind::Text, "One of the model's clips by name, as the answer's clips give them. Left out: the model at rest, as a game draws it."),
        optional("time", Kind::Number, "Seconds into the clip, 0 or more: a time past its end shows its end. Only with clip. Left out: 0."),
        optional("skeleton", Kind::Scalar, "true: the model's bones drawn over it, a white line one pixel wide from each joint to the joint it is under and a yellow (ffec27) square of 5 pixels on each, as bones answers them; where the model is between the eye and the bone, a third as strong over it, so a skeleton inside a body reads as inside. Left out: false."),
    ],
    result: &[
        field("png", Kind::Png, "The picture as a PNG file, in base64, as frame.capture gives one."),
        field("width", Kind::Integer, "The picture's width in pixels: with views, the width asked times how many."),
        field("height", Kind::Integer, "The picture's height in pixels."),
        field("views", Kind::Records, "With views: {name, yaw, pitch, x, view, bones} for each, left to right, x where its picture begins in the PNG, view and bones as below. null otherwise."),
        field("triangles", Kind::Integer, "The model's triangles at its whole level, all its parts together. null for a picture or an atlas."),
        field("view", Kind::Record, "{at, turn, fov, near, distance, view_projection}: where the eye was ([x, y, z] in the model's units) and how it was turned (a quaternion, x y z w), as frame.capture's eye takes them; fov 40 degrees from bottom to top; the near plane; its distance from the box's middle; and the 16 numbers of the matrix from the model to clip space, as frame.capture's view_projection. null for a picture or an atlas, and with views (each has its own)."),
        field("bounds", Kind::Record, "{min, max}: the box round the model at rest, [x, y, z] each, which it is framed to (the same at every moment of a clip, so a clip played does not move the eye). null for a picture or an atlas."),
        field("clips", Kind::Records, "The model's clips, {name, seconds, loops}, in the file's order: seconds the last key of any of its channels, loops whether it ends where it began (each channel's last key is its first). Empty for a model with none, a picture and an atlas."),
        field("bones", Kind::Records, "The joints of the model's skins, {name, parent, at, pixel}, in the order the skins name them: parent the joint it is under (null for a root), at where it is at the moment drawn, [x, y, z] in the model's units, and pixel where that is in the PNG, [x, y] from its top left (null behind the eye). Empty for a model with no skin. null with views (each has its own)."),
    ],
    run: crate::studio::assets_picture,
};
