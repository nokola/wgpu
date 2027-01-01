# turbodot-wgpu

turbodot-wgpu is [wgpu](https://github.com/gfx-rs/wgpu) 31.0.1 with
changes to its GL backend, measured and seen on Android phones, and two
to its Direct3D 12 backend. It is not
an official wgpu release: it is built from a fork of wgpu,
[nokola/wgpu](https://github.com/nokola/wgpu), for the TurboDot engine,
and any program can use it. The changes:

- fewer GPU jobs a frame: framebuffers kept per render target,
  framebuffer 0 bound only at a submit's start, `glDrawBuffers` only when
  it changes, and a thread may hold the GL context through a frame
  (`hold_current`);
- one vertex attribute always enabled, so an older Adreno driver does not
  log every draw;
- two crashes fixed: the context let go after a failed swap, and a zero
  byte after every text a GL debug call gets;
- a map of a part of a buffer made for reading gets that part's bytes and
  copies no more than that part (from 31.0.2);
- on Direct3D 12 a window's last frame is not stretched while the window
  is resized: it keeps its size, and the app may set the color of what it
  does not cover (from 31.0.3);
- on Direct3D 12 a window's pictures keep their pixels between frames, and
  `Queue::present_with_damage` tells Windows which parts changed: an app can
  repaint only those (from 31.0.4);
- nine fixes from wgpu's trunk that no wgpu release has yet, three of them
  for Vulkan (from 31.0.4);
- `SurfaceTexture::age` says how many presents ago a window's picture was
  shown, on Direct3D 12, Vulkan, OpenGL and Metal, and `LoadOp::Load` keeps its
  pixels: an app can repaint only what changed since (from 31.0.5).

WebGPU is wgpu's, unchanged. Each change,
what it assumes and how to check it: `wgpu-hal/TURBODOT-WGPU-CHANGES.md`
in the repository.

## Using it

```toml
[dependencies]
turbodot-wgpu = "31.0.5"
```

The library keeps wgpu's name, so code writes `use wgpu::..` as with wgpu.
A program has one wgpu: a crate that names crates.io's `wgpu` builds its
own copy, and its types are not turbodot-wgpu's.

## Versions

turbodot-wgpu 31.0.1 to 31.0.5 are built on wgpu 31.0.1, and
turbodot-wgpu 30.0.1 on wgpu 30.0.1. 31.0.2 adds one change: a map of a
buffer made for reading copies only the range asked for. 31.0.3 adds one:
a window's own Direct3D 12 swapchain is not scaled. 31.0.4 adds one, a
Direct3D 12 window's pictures keep their pixels, and nine fixes from wgpu's
trunk. 31.0.5 adds one: a window's picture says how old it is. A later change on the
same wgpu release raises the last
number, a fix taken from wgpu's trunk included.

## License

As wgpu: MIT or Apache 2.0, at your option (`LICENSE.MIT`,
`LICENSE.APACHE`).
