# turbodot-wgpu's changes to wgpu-hal 31.0.1

turbodot-wgpu is the wgpu `v31.0.1` release plus the changes below,
published as `turbodot-wgpu`, `turbodot-wgpu-core`, `turbodot-wgpu-hal` and
the `turbodot-wgpu-core-deps-*` helpers (the crates that name wgpu-hal).
Changes 1 to 9 are in the GL backend (`wgpu-hal/src/gles/`), changes 10 and
11 in the Direct3D 12 backend (`wgpu-hal/src/dx12/`), change 12 in every
backend that draws into windows, in wgpu-core and in wgpu. The rest is wgpu's,
with fixes from its trunk ("Taken from wgpu's trunk" below). Every change is marked `turbodot-wgpu change` in the code. The GL changes were measured and seen on phones: most on the
OnePlus A0001 (Adreno 330, GLES 3.0), the crashes on the phones each change
names. Changes 10 and 11 were seen on a Windows 11 PC, change 12 on that PC
(Direct3D 12, Vulkan, OpenGL) and on the OnePlus; on Metal it was only built.

To see the changes: `git diff v31.0.1 -- wgpu-hal` on the branch
`turbodot-wgpu-31.0.1` of `nokola/wgpu`, a fork of wgpu. Each change was
made as one commit on wgpu 30.0.1 (`git log v30.0.1..turbodot-wgpu-30.0.1`);
wgpu 31.0.1 was merged in after, and what a change needed to fit 31 is in
that merge commit. wgpu's trunk was merged in after that (`a57e00514`),
which changed only `CHANGELOG.md`. Once a trunk merge changes `wgpu-hal`,
the diff against the tag shows wgpu's own later changes too: diff against
the trunk commit merged in instead (`git diff a57e00514^2 -- wgpu-hal`).

Taking wgpu's changes, from a release tag or from trunk, is decided case by
case: first read what would come in (`git log HEAD..<tag or trunk>`,
`git diff --stat HEAD...<tag or trunk>`), then take it when it is safe for
the changes below, or fit the changes to it. A new release goes on a new
branch `turbodot-wgpu-<version>` from the last one, its tag merged in
(`git merge v<version>`); trunk merges into the branch it comes after.
Every change is kept through the conflicts (drop any wgpu has taken), the
"Re-check on a wgpu upgrade" items below and the checks at the end run
before a publish, and the result is tagged and published. Never force-push
over a tagged commit: an app pinned to it must still build.

To send a change to wgpu: a pull request takes the change's own commit onto
wgpu's trunk, with what the merge commits changed in it, without its
`turbodot-wgpu change` marker. The commits that only publish turbodot-wgpu
(the crates' names, this file, the README) stay here.

## The changes

1. **Kept framebuffers** (`mod.rs` `FramebufferCache`, `command.rs`
   `cached_framebuffer_key`, `queue.rs` `C::BindCachedFramebuffer`,
   `device.rs` `destroy_texture`). A render pass with plain colour targets
   binds a framebuffer kept for exactly those targets instead of
   re-attaching them to one shared framebuffer.
   - Assumes: GL reuses a texture name only after `glDeleteTextures`, and
     `destroy_texture` runs before that (it forgets every framebuffer that
     names the texture). A texture wgpu does not own (`drop_guard`) must not
     be deleted by its owner before wgpu destroys its wrapper.
   - Assumes: one GL context per adapter. Framebuffers are not shared
     between contexts; a second context would need its own cache.
   - Breaks if: code outside wgpu-hal deletes textures or framebuffers
     through raw GL.
   - Cap: 256 framebuffers, least recently used goes. A frame drawing to
     more targets than that would create and delete one per pass.

2. **Framebuffer 0 only at a submit's start** (`queue.rs` `reset_state`).
   wgpu-core records every render pass as two command buffers, and binding
   framebuffer 0 before each cost a GPU job on the Adreno 330. wgpu 31
   skips the state reset of a command buffer with no commands, so the bind
   goes with the submit's first reset, before any command runs.
   - Assumes: no command reads or draws through a framebuffer it did not
     bind itself. True in 31.0.1: a pass binds its own; texture copies,
     texture-to-buffer reads and resolves bind `copy_fbo` / `draw_fbo`.
   - Re-check on a wgpu upgrade: every `READ_FRAMEBUFFER` /
     `DRAW_FRAMEBUFFER` user in `queue.rs` binds explicitly.

3. **`glDrawBuffers` only when changed** (`mod.rs`
   `FramebufferCache::draw_buffers_already_set`, `queue.rs`
   `C::SetDrawColorBuffers`). Draw buffers are framebuffer state in GLES 3,
   recorded per kept framebuffer.
   - Assumes: every `glDrawBuffers` on a kept framebuffer outside
     `SetDrawColorBuffers` clears the record (the one other caller, the
     Mesa shader-clear workaround, does; present's `glDrawBuffers(BACK)`,
     new in wgpu 31, is on framebuffer 0, never a kept one), and every bind
     of a draw framebuffer that is not a kept one clears `bound_entry`
     (`reset_state`, `ResetFramebuffer`, `ResolveAttachment`).
   - Re-check on a wgpu upgrade: `grep -n "draw_buffers(\|bind_framebuffer("`
     in `src/gles/` — each site must be one of the above.

4. **Holding the context through a frame** (`egl.rs`
   `AdapterContext::hold_current` / `release_current`; `wgl.rs` has no-op
   twins). The holding thread's calls skip EGL make-current and release;
   any other thread waits for the hold to end.
   - Assumes: the holder never waits for another thread that uses wgpu
     while it holds. A thread that waits logs a warning after 250 ms and
     panics after 6 s with a message naming `hold_current`. Hold only from
     a frame's acquire to its present, and not while a thread that builds
     pipelines runs.
   - Assumes: `Instance::create_surface` and adapter enumeration (they make
     the context current on their own) do not run on another thread while
     a hold is on: run them on the holding thread, outside frames.
   - Self-heals: a `lock` on the holding thread that finds the context no
     longer current (a failed present, a new surface) makes it current
     again.
   - Threads are told apart by a thread-local token, so a GL object dropped
     from a thread-local's destructor counts as "another thread" and waits.
   - Multithreaded rendering: recording command encoders on any thread
     needs no context. A render thread that owns all GL work can hold
     instead of the main thread; with the hold on the render thread, every
     main-thread wgpu call that needs GL (buffer and texture writes,
     creating and dropping resources, submits) waits until the hold ends.

5. **One always-enabled vertex attribute** (`adapter.rs` `open`, `queue.rs`
   `enable_spare_vertex_attribute`, `C::UnsetVertexAttribute`, `mod.rs`
   `Queue::drop`). The last attribute location reads the zero buffer, so
   no draw is attribute-less (the Adreno 330 logs every such draw).
   - A pipeline may use that location: wgpu points it at the pipeline's
     buffer for the pass, and `UnsetVertexAttribute` puts the spare array
     back instead of disabling it. Pinned by the GPU fixture's
     `last_vertex_attribute` stage.
   - Assumes: nothing writes into the zero buffer (wgpu only copies out of
     it), and it is deleted only after the array is disabled (`Queue::drop`).
   - Assumes: one vertex array object for the device's life (true in
     31.0.1: `open` creates and binds the only one).

6. **A replay counter** (`mod.rs` `COMMAND_BUFFERS_REPLAYED`): command
   buffers `Queue::submit` replayed, for a bench that counts the GPU jobs
   each call costs.

7. **Present lets go of the context after a failed swap** (`egl.rs`
   `Surface::present`). Upstream returned on a `swap_buffers` error with
   the context still current on the presenting thread (its own `TODO`), so
   the next thread to lock the context panicked on eglMakeCurrent's
   `BadAccess`. Seen on the Redmi Note 13 (Adreno 610) and repeated on the
   OnePlus A0001: leave the app during a cold start and come back while it
   still boots; the first frames go to the destroyed window.
   - Now the context is released (or, when held, returned to its own
     surface) whether the swap worked or not, for a plain swap and for a
     swap with damage regions (new in wgpu 31), and the swap's error is
     returned after.
   - Re-check on a wgpu upgrade: every `?` / `return Err` in `present`
     after its `make_current(surface)` goes through the same release.

8. **A zero byte after every text a GL debug call gets** (`mod.rs`
   `zero_terminated` / `without_zero`, `command.rs` `add_marker` and
   `begin_encoding`, `queue.rs` `to_debug_str` and the command buffer's
   group in `submit`, `device.rs` `object_label`). `glPushDebugGroup`,
   `glDebugMessageInsert` and `glObjectLabel` get the text's length, as GL
   asks, but the Adreno 630 driver on a Samsung Galaxy S9 (Android 10)
   copies it with `strlcpy`, which reads on to a zero byte whatever the
   length. Rust text has none after it, so the copy ran past the label and
   the app crashed in `strlcpy` under `libGLESv2_adreno.so` when it reached
   unmapped memory (an app's crash report on Play, from `Queue::submit`). The
   length passed is still the text's own; the zero byte only stops the
   overread.
   - Also: the shader label (`compile_shader`) now asks `DEBUG_FNS` like
     every other label; upstream asked only `supports_debug`, so
     `GlDebugFns::Disabled` still labelled shaders.
   - Pinned by `command.rs` tests `marker_is_followed_by_a_zero_byte` and
     `label_round_trips_with_a_zero_byte` (`cargo test -p turbodot-wgpu-hal
     --features gles --lib gles::`).
   - Re-check on a wgpu upgrade: `grep -n "object_label\|push_debug_group\|debug_message_insert"`
     in `src/gles/` — every call goes through `object_label` /
     `add_marker` / `zero_terminated`.
   - An app's release builds can also turn the debug calls off altogether
     (`GlDebugFns::Disabled`); this change covers the builds that keep the
     names for GPU captures.

9. **A map of a buffer made for reading copies only the range asked
   for** (`device.rs` `map_buffer`). On a driver without
   `GL_EXT_buffer_storage` (the Adreno 330's GLES 3.0) wgpu keeps a copy
   in main memory of every buffer made for reading, and a map fills that
   copy from the GL buffer. Upstream filled the whole copy from byte 0 at
   every map and handed back the copy's first byte, whatever range was
   asked for: a map of `8192..16384` read the bytes at `0..8192`, and a
   small read of a big buffer kept across reads paid for the whole
   buffer (about 6 ms a megabyte on the OnePlus A0001).
   - Now the range's bytes are copied into the range's own place in the
     copy, and the pointer handed back is the range's first byte, as
     wgpu-core takes it (`map_buffer` in `wgpu-core/src/device/mod.rs`
     reads `size` bytes from the pointer).
   - Does not change: a texture read INTO a buffer at an offset other
     than 0 still comes back wrong on the Adreno 330 with the whole
     buffer mapped (the app's GPU fixture, `buffer_reads`): that is
     `glReadPixels` into a pixel pack buffer at an offset, below this
     code.
   - Assumes: wgpu-core never reads a mapped buffer outside the range it
     mapped (it hands out slices of that range only).
   - Seen on the OnePlus A0001 with an app's GPU fixture: one texture
     read into a buffer at offset 0, then a map of the read's second half
     alone, came back wrong on 31.0.1 and right with this change.
   - Published in turbodot-wgpu 31.0.2; changes 1 to 8 are in 31.0.1
     too.
   - Re-check on a wgpu upgrade: `map_buffer`'s branch for
     `map_state.data` still slices by `range`.

10. **A window's own Direct3D 12 swapchain is not scaled**
    (`dx12/mod.rs`, where `CreateSwapChainForHwnd` is called:
    `DXGI_SCALING_NONE`). Upstream makes every swapchain with
    `DXGI_SCALING_STRETCH`: while a window is already another size than
    the last frame presented, Windows stretches that frame over the
    window. In a fast resize by the mouse a frame is one resize step
    behind for a few milliseconds at a time, and everything in the window
    showed a few pixels wider or narrower for that time (a 260 px side
    bar jumped by about 5 px).
    - Now that frame stays at its own size from the window's top left
      corner; what does not fit is cut off, and what it does not cover
      shows the swapchain's background color until the next frame.
    - The background color is black unless the app sets it: get the
      swapchain from the surface (`Surface::as_hal`, then
      `dx12::Surface::swap_chain`) and call
      `IDXGISwapChain1::SetBackgroundColor`. It takes effect with the
      next present.
    - Does not change: swapchains made for a DirectComposition visual, a
      surface handle or a `SwapChainPanel` keep the stretch (DXGI allows
      no other scaling there), and so does the Vulkan backend's DXGI
      swapchain (`vulkan/swapchain/dxgi.rs`).
    - Seen on a Windows 11 PC (RTX 4070) in a TurboDot program, by eye:
      with the stretch the side bar jumped in a fast resize by the right
      edge; with this change it holds still and only the strip the window
      grows by shows the background color for a frame. Tried and dropped:
      a DirectComposition visual, whose swapchain is empty from its resize
      to its next frame (the whole window flashed).
    - Published in turbodot-wgpu 31.0.3.
    - Re-check on a wgpu upgrade: the `SurfaceTarget::WndHandle` arm
      still overrides `Scaling` after `swap_chain_descriptor` built the
      description.

11. **A Direct3D 12 window's pictures keep their pixels, and Windows is
    told which parts changed** (`dx12/mod.rs`, where the swapchain is made:
    `DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL`; and `present`: `Present1` with
    dirty rectangles). Upstream makes the swapchain with `FLIP_DISCARD`,
    which leaves a picture undefined once it was shown, and ignores the
    rectangles of `Queue::present_with_damage` on this backend.
    - An app that repaints only what changed needs both: it is told which
      frame the picture it was handed shows (change 12), paints the parts that
      differ, and Windows composes only the parts that changed on the screen. A ring
      that turns in a 3840x2088 window: 0.05 ms of the GPU a frame, not
      2.0 (RTX 4070 at rest clocks).
    - The rectangles are left out where the present waits for no screen
      refresh (`Immediate`, `Mailbox`): a frame may be skipped there.
    - An app that paints every pixel of every frame sees no difference.
    - Does not change: the Vulkan backend's DXGI swapchain
      (`vulkan/swapchain/dxgi.rs`).
    - Published in turbodot-wgpu 31.0.4.
    - Re-check on a wgpu upgrade: `SwapEffect` is still overridden after
      `swap_chain_descriptor`, and no `D3D12_RESOURCE_BARRIER` with a
      discard flag reaches a surface's texture.
12. **A window's picture says how old it is** (`SurfaceTexture::age`;
   `wgpu-hal/src/picture_ages.rs`, `acquire_texture` and `present` of each
   backend, `wgpu-core/src/present.rs`). 1 is the picture presented last, 2 the
   one before; 0 when nobody knows what it shows. Upstream says nothing, and
   clears a window's picture that a pass begins with `LoadOp::Load`.
    - An app that repaints only what changed compares its frame with the one
      of that age, begins the pass with `LoadOp::Load`, and paints the parts
      that differ. With an age of 0, `Load` clears as upstream.
    - Direct3D 12 and Vulkan count by the picture's index. Vulkan's swapchain is
      made with `clipped(false)`, or the driver may drop what another window
      covers.
    - GL draws each frame into one renderbuffer and copies it to the window at
      the present: the age is 1 after the first frame. On the web it is 0.
    - Metal counts by the texture a layer hands out. Apple does not promise in
      writing that it keeps its pixels between two frames; Flutter repaints its
      changed parts on the same assumption.
    - A present that fails makes every age 0, and so does `configure`.
    - wgpu-core takes a picture with an age as written, and in the state
      `PRESENT`: out of `UNINITIALIZED` Vulkan may throw its pixels away.
    - Vulkan's DXGI swapchain (`vulkan/swapchain/dxgi.rs`) says 0.
    - Published in turbodot-wgpu 31.0.5.
    - Re-check on a wgpu upgrade: a new backend or swapchain says an age or 0;
      every early return of a `present` leaves the ages unknown. TurboDot's three
      tests `.._window_painted_by_its_changed_parts_shows_each_frame` fail when a
      picture is cleared, or a wrong age said.
13. **GL over EGL copies only the part of a window that changed**
   (`gles/window_damage.rs`; `part_to_write` and `present` in `gles/egl.rs`;
   `is_partial_update_faulty` in `gles/adapter.rs`). Upstream draws a frame
   into a renderbuffer and copies all of it to the window at each present.
    - Needs `EGL_KHR_partial_update`, and an app that names what changed
      (`Queue::present_with_damage`). EGL says how many presents ago the
      window's back buffer was shown; the surface keeps where the last three
      frames changed, names one rectangle around all since then
      (`eglSetDamageRegionKHR`) and copies that.
    - All of it is copied as upstream: in the first frame after `configure`,
      when a frame since then named nothing, when the age is unknown or over 4,
      and from half of the window on.
    - Off on two GPU families, Adreno 3xx and Mali-T: their drivers list the
      extension, and in Firefox and Flutter the window flashed (Firefox bugs
      1695771, 1680087, 1707815; flutter/flutter 105093 and 123353, where
      Flutter gave it up for GL).
    - OnePlus A0001 (Adreno 330, 330 MHz), with the list left out: a page on
      which one number changes takes 3.4 ms of the GPU a frame, not 6.9, and a
      frame with nothing new 0.2, not 4.2. No wrong pixel at 8 stops of random
      changes, nor in 24 pictures taken while the page moved.
    - Galaxy S24 (Adreno 750, 231 MHz, 122 frames a second), made to draw with
      OpenGL: about 90 thousand GPU clocks a frame for that number, not 160, and
      40 for nothing new, not 90. No wrong pixel in the same two checks.
    - WGL, the web and Metal are as upstream.
    - Published in turbodot-wgpu 31.0.5.
    - Re-check on a wgpu upgrade: nothing draws to the window between the swap
      and `part_to_write`, and the one copy writes every pixel of the part.

## Taken from wgpu's trunk

Fixes that no release has yet, each its own commit with the one it was
picked from (`git log --grep "cherry picked"`), in turbodot-wgpu 31.0.4. The
next merge of a release or of trunk brings them again: take wgpu's side.
Trunk as a whole needs a `naga` and a `wgpu-types` that are not published.

- Vulkan: a swapchain is made again when NVIDIA answers
  `VK_SUBOPTIMAL_KHR` (#11338); the device is not lost when making a
  swapchain answers that (#11337); a wait for the next picture that takes
  too long is a timeout, not a lost device (#11000).
- GL: immediates are set again after a pipeline switch (#11567); depth
  textures are made with `NEAREST` filtering (#11231); a resolve takes the
  whole picture whatever the scissor (#11205); a window's format with 8 bits
  a channel comes first (#10981).
- Direct3D 12: messages of the debug layer are no longer dropped (#11225).
- All: locks in `Queue::write_staging_buffer` are let go in order (#11500).

## Checking after any change here or a wgpu upgrade

Run in an app that draws with turbodot-wgpu, on the new commit:

- Windows PC, Direct3D 12 (change 10): resize the app's window fast by
  its right edge; nothing in it changes width, and the strip the window
  grows by shows the background color the app set.
- Windows PC (changes 11 and 12): in the Storvald repository,
  `cargo test -p turbodot --lib -- --include-ignored painted_by_its_changed`,
  with this wgpu patched in: Direct3D 12, Vulkan and OpenGL.
- `cargo test -p turbodot-wgpu-hal --features gles --lib picture_ages`.
- A phone that is not on the list of change 13: pictures of an app that
  repaints only what changed, at rest and while it moves, each against the same
  page painted whole.

- PC: the app's GPU tests, and again with `WGPU_BACKEND=gl` (the GL
  backend through WGL; `hold_current` is a no-op there).
- `cargo test -p turbodot-wgpu-hal --features gles --lib gles::`.
- OnePlus A0001 (Adreno 330): a GPU fixture that draws every stage the app
  uses and reads each back; a bench of the GPU jobs each call costs, from a
  kernel trace, against the numbers before the change; a paint stroke
  traced.
- The driver's log line: during a stroke, `adb logcat | grep -c
  validate_vertex_attrib_state` stays 0.
