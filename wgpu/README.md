# turbodot-wgpu

turbodot-wgpu is [wgpu](https://github.com/gfx-rs/wgpu) 31.0.1 with
changes to its GL backend, measured and seen on Android phones. It is not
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
  byte after every text a GL debug call gets.

Vulkan, Metal, Direct3D 12 and WebGPU are wgpu's, unchanged. Each change,
what it assumes and how to check it: `wgpu-hal/TURBODOT-WGPU-CHANGES.md`
in the repository.

## Using it

```toml
[dependencies]
turbodot-wgpu = "31.0.1"
```

The library keeps wgpu's name, so code writes `use wgpu::..` as with wgpu.
A program has one wgpu: a crate that names crates.io's `wgpu` builds its
own copy, and its types are not turbodot-wgpu's.

## Versions

turbodot-wgpu 31.0.1 is built on wgpu 31.0.1, and turbodot-wgpu 30.0.1
on wgpu 30.0.1. A later change on the same wgpu release raises the last
number, a fix taken from wgpu's trunk included.

## License

As wgpu: MIT or Apache 2.0, at your option (`LICENSE.MIT`,
`LICENSE.APACHE`).
