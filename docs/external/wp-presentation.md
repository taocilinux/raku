# External spec: `wp_presentation` (glaze-compositor)

Source: `docs/design.md` §6.7, §7.3; GM1. **External — protocol change in
`glaze-compositor`.** Smithay 0.7 `PresentationState`. Currently "to add".

## Requirement

Serve `wp_presentation` global; send `wp_presentation_feedback` for every
committed surface buffer, ordered with commits; **one Wayland connection
ordered with commits** for `glaze_shell_v1` interplay (§7.3).

- **`presented`**: `tv_sec_hi/tv_sec_lo/tv_nsec`, `refresh` (ns, 0 if
  unknown), `seq_hi/seq_lo`, `flags`. Send feedback from **DRM vblank**
  (`on_vblank` in `backend/udev.rs`), not render completion. `sync_output`
  = the output whose vblank presented; `discarded` when the buffer is
  replaced before display / output removed / surface unmapped. `idle`
  semantics per protocol. Hidden/occluded clients still get `discarded`.
- **Clock**: `wp_presentation` `clock_id` = `CLOCK_MONOTONIC`. Same clock
  as `wl_pointer`/`wl_touch` timestamps and `frames.jsonl`
  `target_vblank_ns`/`render_start_ns`/`presented_ns`
  (`raku-core::bench::FrameRecord`, `docs/external/bench.md`).
  `wl_surface.frame` callbacks still served.
- **Numeric mapping into bench** (`docs/design.md` §6.10 exact schema):
  - `target_vblank_ns` = scheduled presentation time of this frame
    (`docs/external/frame-sched.md`), not render start;
  - `render_start_ns` = start of rendering;
  - `presented_ns` = `wp_presentation` `presented` timestamp (vblank);
  - `cpu_ms` = CPU time rendering; `gpu_ms` = GPU time
    (`GL_EXT_disjoint_timer_query` where exposed — freedreno/panfrost/v3d
    (verify) — else CPU fence-wait time); 0 if not measurable;
  - `missed` = deadline missed (`docs/external/frame-sched.md`); late
    buffer counted once.
- Refresh rate reported correctly incl. VRR range; `refresh=0` unknown;
  90/120 Hz, PSR (GM9) must not break ordering (`wp_linux_drm_syncobj_v1`
  explicit sync — GM9; `docs/external/frame-sched.md`).
- **Idle**: when nothing changes, nothing is rendered → **no
  `wp_presentation` feedback at all**; `idle-60s` renders 0 frames after
  first 1 s (± minute tick) (`docs/external/frame-sched.md`;
  `raku-core::bench::Scenario::Idle60s`; `docs/external/bench.md`).
- Screen off: no frame callbacks to any client; no presentation feedback.

## Acceptance (external)

- `wp_presentation` global advertised; a Wayland test client receives
  `presented` with vblank timestamps on CLOCK_MONOTONIC; ordering vs
  `wl_callback` correct; `discarded` paths exercised; `refresh` correct;
  idle produces no feedback; bench `presented_ns` == vblank (same clock
  as `target_vblank_ns`).
- GM1: `idle-60s` renders 0 frames (uses this + `docs/external/frame-sched.md`).

**Not verifiable in this repository** (no Wayland compositor here).
