//! The shelves on a `wgpu` device (`shelf.rs` says what a shelf is), the pictures on them,
//! and a picture's plain copy for a mesh to bind.
//!
//! A mesh's paint, a material's pictures and a light's cookie read a 2D texture, and
//! WebGL2 has no 2D view of one layer of an array (wgpu-hal's GLES backend makes a texture
//! of one layer a `TEXTURE_2D` and one of more a `TEXTURE_2D_ARRAY`, and binds a view as its
//! texture is), so such a picture is copied out of its layer on the device the first time a
//! mesh asks for it ([`Image::plain`]), on every backend alike, in a program with 3D. WebGL2
//! copies on the device only what it can draw into, which a picture in blocks is not: there
//! such a picture is put on a texture of its own too, from its bytes, as it goes on its
//! shelf. A picture put on the device
//! for meshes alone ([`crate::Gfx::texture`]) is plain from the start and on no shelf; a
//! quad given it is drawn as a flat colour.

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::sync::OnceLock;

use super::held::{texture_bytes, Held};
use super::{picture_format, Texels};
use crate::shelf::{capacity, Class, Layers, Pixels, SLOTS};
use crate::{Filter, GfxError};

/// A picture on the graphics device, for quads to be filled with and meshes to be
/// painted with. It belongs to the [`crate::Gfx`] that made it, and its memory on the
/// device is freed when it is dropped.
#[derive(Debug)]
pub struct Image {
    /// Its shelf and its layer on it, which its quads carry; none for a mesh's alone.
    placed: Option<(Rc<Shelf>, u32)>,
    /// The picture as a texture of its own, for a mesh.
    plain: OnceLock<Plain>,
    width: u32,
    height: u32,
}

/// A picture as a 2D texture of its own: its view, and it bound with a sampler that
/// clamps and one that repeats.
#[derive(Debug)]
pub(crate) struct Plain {
    pub(crate) view: wgpu::TextureView,
    pub(crate) bindings: [wgpu::BindGroup; 2],
}

impl Drop for Plain {
    fn drop(&mut self) {
        Held::Texture.take(texture_bytes(self.view.texture()));
    }
}

/// One shelf: its class and number, its texture, its layers as an array and them bound for
/// the quads (clamping, and repeating), and which of them are taken.
#[derive(Debug)]
pub(crate) struct Shelf {
    id: u32,
    class: Class,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    groups: [wgpu::BindGroup; 2],
    layers: RefCell<Layers>,
}

impl Drop for Shelf {
    fn drop(&mut self) {
        Held::Texture.take(texture_bytes(&self.texture));
    }
}

/// What a device keeps of its shelves: each by a weak hold (a shelf goes when its last
/// picture does), the quads' layouts of a shelf and of a set of shelves (group 2: the twin's
/// alone, since each entry a bind names costs the processor) and of a glass box's backdrop
/// (group 1, where every other quad finds the white pixel), the four samplers a shelf is
/// read by, the sets bound so far, and the device's most layers.
#[derive(Debug)]
pub(crate) struct Shelves {
    kept: Vec<Weak<Shelf>>,
    made: u32,
    /// Group 2 of the twin that mixes shelves (`shelf::MIXED`): [`SLOTS`] shelves.
    pub(crate) mixing: wgpu::BindGroupLayout,
    /// Nearest and linear, each clamping and repeating: what each picture's own sampler
    /// was, with nothing else set.
    samplers: [wgpu::Sampler; 4],
    /// Each set bound, by its shelves' numbers (0: none) and whether it repeats.
    sets: Vec<(([u32; SLOTS], bool), wgpu::BindGroup)>,
    pub(crate) layout: wgpu::BindGroupLayout,
    pub(crate) backdrops: wgpu::BindGroupLayout,
    /// The white pixel bound as the backdrop.
    pub(crate) white: Option<wgpu::BindGroup>,
    /// The fewest and the most layers of a shelf: 2 on WebGL2 (`shelf::capacity`).
    layers: (u32, u32),
    /// On WebGL2, which copies on the device only what it can draw into, what a picture in
    /// blocks is bound through as a mesh's: such a picture is put on its own texture too
    /// as it is put on its shelf, from the same bytes ([`Image::plain`] cannot copy it).
    #[cfg(feature = "3d")]
    gl: Option<wgpu::BindGroupLayout>,
}

impl Image {
    /// Width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Its layer, its shelf's number (0: on none) and whether the shelf has levels.
    pub(crate) fn placed(&self) -> (u32, u32, bool) {
        self.placed
            .as_ref()
            .map_or((0, 0, false), |(shelf, layer)| (*layer, shelf.id, shelf.class.levels > 1))
    }

    /// Its shelf; none for a mesh's alone.
    pub(crate) fn shelf(&self) -> Option<&Rc<Shelf>> {
        self.placed.as_ref().map(|(shelf, _)| shelf)
    }

    /// Its shelf as the quads bind it, clamping or `repeating`; none for a mesh's alone.
    pub(crate) fn bound(&self, repeating: bool) -> Option<&wgpu::BindGroup> {
        self.placed.as_ref().map(|(shelf, _)| &shelf.groups[usize::from(repeating)])
    }

    /// The picture as a 2D texture of its own, copied out of its layer the first time it is
    /// asked for: by meshes, and by a material's own pictures (`sprite.wgsl` too).
    pub(crate) fn plain(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
    ) -> &Plain {
        self.plain.get_or_init(|| {
            let (shelf, layer) =
                self.placed.as_ref().expect("a picture with no copy of its own is on a shelf");
            let class = shelf.class;
            let texture =
                new_texture(device, (self.width, self.height, 1), &class, wgpu::TextureUsages::COPY_DST);
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            for level in 0..class.levels {
                let size = level_size(&class, (self.width, self.height), level);
                let from = wgpu::Origin3d { x: 0, y: 0, z: *layer };
                encoder.copy_texture_to_texture(
                    wgpu::TexelCopyTextureInfo {
                        mip_level: level,
                        origin: from,
                        ..shelf.texture.as_image_copy()
                    },
                    wgpu::TexelCopyTextureInfo { mip_level: level, ..texture.as_image_copy() },
                    size,
                );
            }
            queue.submit([encoder.finish()]);
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let bindings = groups(device, layout, &view, class.filter);
            Plain { view, bindings }
        })
    }

    /// A picture for meshes alone, plain from the start.
    pub(crate) fn plain_only(width: u32, height: u32, plain: Plain) -> Self {
        Self { placed: None, plain: OnceLock::from(plain), width, height }
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        if let Some((shelf, layer)) = &self.placed {
            shelf.layers.borrow_mut().give(*layer);
        }
    }
}

/// What a mesh binds of `picture`: its plain copy's view, or `none`'s.
pub(crate) fn view_of<'a>(
    picture: Option<&'a Image>,
    none: &'a wgpu::TextureView,
    (device, queue, layout): (&wgpu::Device, &wgpu::Queue, &wgpu::BindGroupLayout),
) -> &'a wgpu::TextureView {
    picture.map_or(none, |image| &image.plain(device, queue, layout).view)
}

/// The size of `level` of a picture `own` pixels on a shelf of `class`, as a copy names it:
/// whole blocks.
fn level_size(class: &Class, (width, height): (u32, u32), level: u32) -> wgpu::Extent3d {
    let (_, [width, height]) = class.texels.written((width >> level).max(1), (height >> level).max(1));
    wgpu::Extent3d { width, height, depth_or_array_layers: 1 }
}

/// A texture of `class` `width` by `height` with `layers`, to be read and written by `usage`.
fn new_texture(
    device: &wgpu::Device,
    (width, height, layers): (u32, u32, u32),
    class: &Class,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("frost image"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: layers },
        mip_level_count: class.levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: picture_format(class.texels),
        usage: wgpu::TextureUsages::TEXTURE_BINDING | usage,
        view_formats: &[],
    });
    Held::Texture.add(texture_bytes(&texture));
    texture
}

/// `view` bound through `layout` with a sampler that clamps and one that repeats.
fn groups(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    view: &wgpu::TextureView,
    filter: Filter,
) -> [wgpu::BindGroup; 2] {
    // Clamped at its edges, as every picture is drawn; and repeating, for a quad that wraps.
    [false, true].map(|repeating| {
        let sampler = sampler(device, filter, repeating);
        let entries = [
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
        ];
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frost image"),
            layout,
            entries: &entries,
        })
    })
}

/// A picture's sampler: by `filter` near and far and between levels, clamped at its edges or
/// `repeating`, nothing else set.
fn sampler(device: &wgpu::Device, filter: Filter, repeating: bool) -> wgpu::Sampler {
    let (filter, between) = match filter {
        Filter::Nearest => (wgpu::FilterMode::Nearest, wgpu::MipmapFilterMode::Nearest),
        Filter::Linear => (wgpu::FilterMode::Linear, wgpu::MipmapFilterMode::Linear),
    };
    let address = if repeating { wgpu::AddressMode::Repeat } else { wgpu::AddressMode::ClampToEdge };
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("frost image"),
        address_mode_u: address,
        address_mode_v: address,
        mag_filter: filter,
        min_filter: filter,
        mipmap_filter: between,
        ..wgpu::SamplerDescriptor::default()
    })
}

/// A plain picture: a texture of its own with every level, bound through `layout`.
pub(crate) fn plain(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    (width, height): (u32, u32),
    (levels, texels): (&[&[u8]], Texels),
    filter: Filter,
) -> Plain {
    let (texture, class) = empty(device, (width, height), (levels.len() as u32, texels), filter);
    write(queue, &texture, 0, &class, levels);
    bound(device, layout, &texture, filter)
}

/// A plain picture's texture with nothing written yet, and its class: what a picture
/// poured in over several frames (`pour.rs`) is written into before anything binds it.
pub(crate) fn empty(
    device: &wgpu::Device,
    (width, height): (u32, u32),
    (levels, texels): (u32, Texels),
    filter: Filter,
) -> (wgpu::Texture, Class) {
    let class = Class {
        width,
        height,
        texels,
        levels,
        filter,
        #[cfg(feature = "normals2d")]
        paired: false,
    };
    (new_texture(device, (width, height, 1), &class, wgpu::TextureUsages::COPY_DST), class)
}

/// A plain picture's `texture`, every level written, bound through `layout`.
pub(crate) fn bound(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    texture: &wgpu::Texture,
    filter: Filter,
) -> Plain {
    seen(device, layout, texture, 0, filter)
}

/// A plain picture's `texture` from its level `level` down (its last, for one it has not),
/// bound through `layout`.
pub(crate) fn seen(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    texture: &wgpu::Texture,
    level: u32,
    filter: Filter,
) -> Plain {
    let base_mip_level = level.min(texture.mip_level_count() - 1);
    let view = texture.create_view(&wgpu::TextureViewDescriptor { base_mip_level, ..Default::default() });
    let bindings = groups(device, layout, &view, filter);
    Plain { view, bindings }
}

/// Writes `levels` into `layer` of `texture`, a shelf of `class` (or a plain texture).
fn write(queue: &wgpu::Queue, texture: &wgpu::Texture, layer: u32, class: &Class, levels: &[&[u8]]) {
    for (at, pixels) in levels.iter().enumerate() {
        let (row, [w, h]) = class.texels.written((class.width >> at).max(1), (class.height >> at).max(1));
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                mip_level: at as u32,
                origin: wgpu::Origin3d { x: 0, y: 0, z: layer },
                ..texture.as_image_copy()
            },
            pixels,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }
}

impl Shelves {
    pub(crate) fn new(
        device: &wgpu::Device,
        white: &wgpu::TextureView,
        (gl, meshes): (bool, &wgpu::BindGroupLayout),
    ) -> Self {
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let texture = |view_dimension| wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: fragment,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension,
                multisampled: false,
            },
            count: None,
        };
        // A shelf's layers and its sampler; the twin's, each slot's (`quad.wgsl`).
        let slots = |count: u32, label| {
            let entries: Vec<_> = (0..2 * count)
                .map(|binding| wgpu::BindGroupLayoutEntry {
                    binding,
                    ty: match binding % 2 {
                        0 => texture(wgpu::TextureViewDimension::D2Array).ty,
                        _ => wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    },
                    ..texture(wgpu::TextureViewDimension::D2Array)
                })
                .collect();
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &entries,
            })
        };
        let (layout, mixing) = (slots(1, "frost shelf"), slots(SLOTS as u32, "frost shelves"));
        let backdrops = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frost backdrop"),
            entries: &[texture(wgpu::TextureViewDimension::D2)],
        });
        let most = device.limits().max_texture_array_layers.min(4096);
        let mut made = Self {
            kept: Vec::new(),
            made: 0,
            mixing,
            samplers: [Filter::Nearest, Filter::Linear]
                .map(|filter| [false, true].map(|repeating| sampler(device, filter, repeating)))
                .concat()
                .try_into()
                .expect("four"),
            sets: Vec::new(),
            layout,
            white: None,
            backdrops,
            layers: (if gl { 2 } else { 1 }, most),
            #[cfg(feature = "3d")]
            gl: gl.then(|| meshes.clone()),
        };
        let _ = meshes;
        made.white = Some(made.backdrop(device, white));
        made
    }

    /// A glass box's backdrop bound as the quads' group 1 (`Device::picture`).
    pub(crate) fn backdrop(&self, device: &wgpu::Device, backdrop: &wgpu::TextureView) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frost backdrop"),
            layout: &self.backdrops,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(backdrop),
            }],
        })
    }

    /// The twin's group 2 for a set of shelves (`shelf::Seen`), clamping or `repeating`:
    /// each slot its shelf's layers and the sampler of its filter (the same state each
    /// picture's own sampler had), a slot with no shelf `filler`'s (the white pixel's). Made
    /// the first time a set is bound and kept; those of shelves gone are let go when another
    /// is made.
    pub(crate) fn bound(
        &mut self,
        device: &wgpu::Device,
        slots: [Option<&Rc<Shelf>>; SLOTS],
        repeating: bool,
        filler: &Image,
    ) -> wgpu::BindGroup {
        let key = (slots.map(|shelf| shelf.map_or(0, |shelf| shelf.id)), repeating);
        if let Some((_, group)) = self.sets.iter().find(|(made, _)| *made == key) {
            return group.clone();
        }
        // A set made new: those whose shelves have gone go, and their textures with them.
        let alive: Vec<u32> = self.kept.iter().filter_map(Weak::upgrade).map(|shelf| shelf.id).collect();
        self.sets.retain(|((ids, _), _)| ids.iter().all(|id| *id == 0 || alive.contains(id)));
        let filler = filler.shelf().expect("the white pixel is on a shelf");
        let shelves = slots.map(|shelf| shelf.unwrap_or(filler));
        let entries: Vec<_> = (0..2 * SLOTS as u32)
            .map(|binding| {
                let shelf = shelves[binding as usize / 2];
                let sampler = &self.samplers
                    [usize::from(shelf.class.filter == Filter::Linear) * 2 + usize::from(repeating)];
                wgpu::BindGroupEntry {
                    binding,
                    resource: match binding % 2 {
                        0 => wgpu::BindingResource::TextureView(&shelf.view),
                        _ => wgpu::BindingResource::Sampler(sampler),
                    },
                }
            })
            .collect();
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frost shelves"),
            layout: &self.mixing,
            entries: &entries,
        });
        self.sets.push((key, group.clone()));
        group
    }

    /// Puts `pictures` on shelves, each on a free layer of a shelf of its class or on a new
    /// one with room for those of its class still to come.
    pub(crate) fn put(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pictures: &[Pixels<'_>],
    ) -> Result<Vec<Image>, GfxError> {
        let max = device.limits().max_texture_dimension_2d;
        let mut out = Vec::with_capacity(pictures.len());
        self.kept.retain(|shelf| shelf.strong_count() > 0);
        for (at, pixels) in pictures.iter().enumerate() {
            let (width, height) = (pixels.width, pixels.height);
            if width == 0 || height == 0 || width > max || height > max {
                return Err(GfxError::BadSize { width, height, max });
            }
            crate::texels::levels_fit(width, height, pixels.levels, pixels.texels)?;
            let class = Class::of(pixels);
            // A class whose shelves are full gets another, with room for those of it still
            // to come or more (`shelf::capacity`): nothing is copied.
            let (shelf, layer) = match self.room(&class) {
                (Some(found), _) => found,
                (None, had) => {
                    let coming =
                        pictures[at..].iter().filter(|other| Class::of(other) == class).count() as u32;
                    let layers = capacity(&class, coming, had, self.layers);
                    self.shelf(device, &class, layers)
                }
            };
            write(queue, &shelf.texture, layer, &class, pixels.levels);
            let plain = OnceLock::new();
            #[cfg(feature = "3d")]
            if let Some(meshes) = self.gl.as_ref().filter(|_| class.texels != Texels::Rgba8) {
                let _ = plain.set(self::plain(
                    device,
                    queue,
                    meshes,
                    (width, height),
                    (pixels.levels, class.texels),
                    class.filter,
                ));
            }
            out.push(Image { placed: Some((shelf, layer)), plain, width, height });
        }
        Ok(out)
    }

    /// Puts `pairs` on shelves of pairs (2D normal maps, `lit2d::normals`): each picture on an
    /// even layer of a shelf of its class's pairs and its normal map, of its very class, on
    /// the next. Their images, the picture's first.
    #[cfg(feature = "normals2d")]
    pub(crate) fn put_pairs(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pairs: &[[Pixels<'_>; 2]],
    ) -> Result<Vec<[Image; 2]>, GfxError> {
        let max = device.limits().max_texture_dimension_2d;
        let mut out = Vec::with_capacity(pairs.len());
        self.kept.retain(|shelf| shelf.strong_count() > 0);
        let class_of = |[colour, _]: &[Pixels<'_>; 2]| Class { paired: true, ..Class::of(colour) };
        for (at, pair @ [colour, normal]) in pairs.iter().enumerate() {
            let (width, height) = (colour.width, colour.height);
            if width == 0 || height == 0 || width > max || height > max {
                return Err(GfxError::BadSize { width, height, max });
            }
            crate::texels::levels_fit(width, height, colour.levels, colour.texels)?;
            let class = class_of(pair);
            if class_of(&[*normal, *normal]) != class {
                return Err(GfxError::Unsupported {
                    what: "a normal map of another size or kind than its picture",
                });
            }
            let found = self.kept.iter().filter_map(Weak::upgrade).find_map(|shelf| {
                let taken = (shelf.class == class).then(|| shelf.layers.borrow_mut().take_pair()).flatten();
                taken.map(|layer| (shelf, layer))
            });
            let (shelf, layer) = match found {
                Some(found) => found,
                None => {
                    let had = self.most(&class);
                    let coming = pairs[at..].iter().filter(|other| class_of(other) == class).count() as u32;
                    let (least, most) = self.layers;
                    let layers = capacity(&class, 2 * coming, had, (least.max(2), most & !1)) & !1;
                    let (shelf, first) = self.shelf(device, &class, layers.max(2));
                    shelf.layers.borrow_mut().take().expect("a new shelf of pairs has room for one");
                    (shelf, first)
                }
            };
            write(queue, &shelf.texture, layer, &class, colour.levels);
            write(queue, &shelf.texture, layer + 1, &class, normal.levels);
            let image =
                |layer| Image { placed: Some((shelf.clone(), layer)), plain: OnceLock::new(), width, height };
            out.push([image(layer), image(layer + 1)]);
        }
        Ok(out)
    }

    /// The most layers a shelf of `class` has.
    #[cfg(feature = "normals2d")]
    fn most(&self, class: &Class) -> u32 {
        let shelves = self.kept.iter().filter_map(Weak::upgrade).filter(|shelf| shelf.class == *class);
        shelves.map(|shelf| shelf.layers.borrow().capacity).max().unwrap_or(0)
    }

    /// A free layer on a shelf of `class`, or none; and the most layers a shelf of it has.
    fn room(&self, class: &Class) -> (Option<(Rc<Shelf>, u32)>, u32) {
        let mut most = 0;
        for shelf in self.kept.iter().filter_map(Weak::upgrade).filter(|shelf| shelf.class == *class) {
            let taken = shelf.layers.borrow_mut().take();
            most = most.max(shelf.layers.borrow().capacity);
            if let Some(layer) = taken {
                return (Some((shelf, layer)), most);
            }
        }
        (None, most)
    }

    /// A new shelf of `class` with room for `layers`, and its first layer.
    fn shelf(&mut self, device: &wgpu::Device, class: &Class, layers: u32) -> (Rc<Shelf>, u32) {
        let usage = wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC;
        let texture = new_texture(device, (class.width, class.height, layers), class, usage);
        let view = texture.create_view(&array_view());
        let mut layers = Layers::new(layers);
        let first = layers.take().expect("a new shelf has room");
        self.made += 1;
        let layers = RefCell::new(layers);
        let groups = [false, true].map(|repeating| {
            let sampler =
                &self.samplers[usize::from(class.filter == Filter::Linear) * 2 + usize::from(repeating)];
            let entries = [
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
            ];
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("frost shelf"),
                layout: &self.layout,
                entries: &entries,
            })
        });
        let shelf = Rc::new(Shelf { id: self.made, class: *class, texture, view, groups, layers });
        self.kept.push(Rc::downgrade(&shelf));
        (shelf, first)
    }
}

/// A view of every layer as an array, whatever their number.
fn array_view() -> wgpu::TextureViewDescriptor<'static> {
    wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() }
}
