# Persistent instances and visibility (stage 2)

`frost_render` hands the graphics seam a stable (entity slot, part) identity alongside
its ordered `MeshDraw`s. Geometry and material are not addresses. `slots.rs` keeps a
free list, returns holes on despawn, and compares the packed payload bit for bit before
uploading. Slot reuse, snapshot restore and buffer growth never reuse stale bytes.
A changed LOD mesh with unchanged instance inputs uploads no instance payload.
Screen-door shares, tint and skin offsets are inputs and still need their own updates.

World-space bounds are cached in separate x/y/z/radius columns. Each camera, sun,
spot and atlas face extracts six planes once. Mirroring and shear use a conservative
matrix-norm scale bound. GPU-skinned parts are retained: a multiple of the rest box is not a proven animated bound. Missing bounds,
ground tiles and custom vertex materials are retained (their existing tile visibility
still applies). The fitted viewport, including safe-area offsets, supplies the camera
planes. This branch has a single sun map, not cascades; each future cascade needs its
own mask, just as each current atlas face does.

The CPU compacts visible slot indices in draw order. wgpu devices with compute gather
those indices into a vertex buffer in one dispatch (`gpu instance.compact`), copying
all 128 bytes without float conversion. The indices use disjoint upload ranges for all
passes in a frame; queue writes cannot overwrite another view's list before execution.
The GLES and browser C seams use coalesced GPU buffer copies. The atlas now records
one render pass per face, clearing only its first face, so each gather/copy precedes
its own draw. No camera cull removes an off-screen shadow caster.

wgpu devices with indirect execution use indexed indirect draws. First-instance is
zero, with the instance slice providing its base, so INDIRECT_FIRST_INSTANCE is not
required. The browser WebGPU C backend uses the same indirect argument layout; WebGL2 retains direct draws.
Compute-capable native and browser WebGPU devices test the frustum and compact runs
on the GPU with stable prefix sums. WebGL2 and devices beyond the compute binding
limits use CPU selection, and so does every device for a frame of 4,096 draws or fewer
(`FEW` in `instances.rs`): the device's culling still issues every run, empty or not, where
the CPU's leaves a run out of view unasked. Bistro's interior (71 draws in each of 12
point-light faces and the camera) went from 991 draws a frame to 645 and its submission
from 5.8 to 3.0 ms. Both paths preserve the same order and fail open on unknown bounds.

Opaque meshes retain their material/mesh/slot order. Changing opaque run order can
change the first writer on equal depth even when runs have different nearest instances.
All blending, including addition, retains far-to-near order: addition rounds after
each fragment. A cached index permutation is rebuilt with stable byte radix passes
when its packed keys change; full mesh records are never comparison-sorted. Mirrored
runs keep their winding pipeline and alpha-over keeps each thing's far/near sequencing.
The camera order is also the source order for the sun, spot and atlas selections.


On wgpu, a depth prepass is available for at least 4,096 eligible instances and 50,000
triangles. Only plain opaque, unmasked, unfaded, non-ground draws enter it. Its pipeline
uses exactly the lit vertex stage, with depth biased 64 units away. The lit pass keeps
strict Greater and its original order: Equal would change coplanar first-writer wins.
The pipeline is warmed with each material variant, not compiled in a dense frame.
`gpu depth.prepass`, `depth_prepass_draws` and `triangles.prepass` expose the added work. Measured on
an Apple GPU: it halves Night City's colour pass (115,000 instances) and gains nothing in
`fixtures/crowd/held` (1,100); where between them it starts to pay is not known. Browser WebGPU uses the same prepass command filter; WebGL2 has no prepass.

Counters: `mesh_instance_bytes` is CPU payload uploaded, `mesh_visible_index_bytes`
the compute path's index upload, `mesh_instance_copy_bytes` the GPU gather/copy volume,
`mesh_indirect_bytes` the indirect argument upload, and `mesh_visible`/`mesh_culled`
the camera's bounded instances. The wgpu storage/argument arenas count in
`gpu.buffer_bytes`, and the compute pipeline in `pipelines_built`. These buffers add memory; measuring the
wall clock and memory on the real device is required before claiming a speed-up.

CPU preparation now has `render.parents`, `render.geometry`, `render.lighting`,
`render.lods`, `render.order`, `render.bounds`, `render.slots`, `render.instances` and
`render.culling` spans. `render.frame` encloses `render.prepare`, `render.solid` and
`render.finish`; `gpu.submit` is inside finish. These are inclusive: subtract children
when reporting a parent's own time, and never add a parent to its children. The real
GPU run must check at least 95% of draw is covered by these enclosing stages. Bench excludes warm-up; pose work and device readiness have their own spans.
No speed-up is asserted here.

LOD caches are dense by entity slot and generation, reset on world replacement or
model/rule edits. They retain projected choices and expanded records across static
frames, using the original continuous screen-door arithmetic within transition and
far-fade bands. A camera change recomputes projection for models that need it; unchanged
choices reuse their expansion. Parent links resolve on Parent writes and renames;
snapshot bytes reconstruct them without putting cache data in the checksum.
Lighting-only queries (including still-sky settling and pose selection) no longer
expand LODs, build bounds or order geometry.
