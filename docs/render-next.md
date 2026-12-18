# Rendering: what comes next

Follow-ups the renderer is known to need, each small enough to be one piece of work. A
larger one has a page of its own (`reflection-design.md`).

## A sharp pictured sky needs an 8-bit picture of its own

What is seen of `Sky.picture` is kept in a square of the sky's float atlas, 512 texels a
side by default (`[render.sky] size`, up to 1024). That is eight times finer each way than
the 64 it was, and still drawn larger than its texels in a frame 1080 high: a view 60
degrees wide puts about 32 pixels to a degree, the square has about 3 texels to a degree
at the horizon, and each texel costs 16 bytes on the graphics device and 32 more in memory
(1024 a side is 19.9 MB and 39.8 MB). The atlas is the wrong home for it. The picture is 8
bits a channel to begin with, so the sky pass should read it from a texture of its own in
the picture's own shape (equirectangular, sRGB, 4 bytes a texel, with mip levels and the
device's own filtering): 4096 by 2048 is 32 MB (a third more with its mip levels) with nothing kept beside it in memory, and
is within three times of a pixel at that view. It needs one more texture and sampler in
the view's bind group on both backends (the native one and the browser's), a CPU twin of
the lookup for `frame.at`, and the seam at the picture's edge handled in the shader (the
filter must not mix across it). The sky's light stays as it is, worked out from 64 a side.
`[render.sky] size` would then cap that texture's width, and the square in the atlas goes.

## Four samples a pixel the same in WebGL2 as natively, so Embers has msaa again

Embers, the 3D template, is drawn with `[render] msaa = 4` taken out, for now. With it, its
recorded game's last picture in WebGL2 is past the lit bound the web test holds it to
(`crates/frost_cli/tests/web/space.rs`, `tests/web/bound.rs`): a few pixels by up to 16
levels, some of them where the native picture with one sample is the same as with four, so
not even counted as an edge. The cause is the resolve. Natively and with WebGPU the
device averages a pixel's four samples; in WebGL2 `blitFramebuffer` does, and it rounds its
own way (`bound.rs` measured one level on an edge). Embers then blooms: the `bright` pass
takes what is above the threshold and the blur spreads it, so a resolve that is a level
off on a bright edge (a lamp, an ember, a warden's eye) is several levels off around it.
Without msaa the two pictures are 13 pixels apart by one level, in both browsers.

The fix is for both backends to average the samples the same way, in the engine's own code:

- WebGL2 (GLSL ES 3.00) cannot read a multisampled texture in a shader, so the resolve
  cannot simply move into a shader there. What it can do is draw the frame twice as large
  each way into an ordinary target and average each 2 by 2 block in a shader of ours
  (supersampling: four times the shading, which a 960 by 540 template can afford), and do
  the same natively when the game asks for it, so the two average one set of numbers in one
  order. Or keep msaa on WebGPU and natively and give WebGL2 that supersampled path.
- Either way the resolve then happens before `bright`, in floating point where the graph
  is `rgba16f`, and is rounded once.
- Then turn `msaa = 4` back on in `fixtures/embers/game.toml`, `phone.toml` and
  `fixtures/csharp/embers/game.toml`, write their shots again, and hold the web test to
  the bound as it is.
