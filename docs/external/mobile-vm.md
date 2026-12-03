# External spec: mobile VM rig (aarch64 QEMU)

Source: convergence D9/D10 §7/§8; `docs/design.md` §6.10 VM gate, §0
"VM"; GM1. **External — `vm/` + `scripts/vm/` in `glaze`, `$HOME/fedeos/vm`
in Taoci; nothing to implement in this repository.**

## Two VM shapes (don't conflate)

1. **P0 convergence dual-head VM** (`docs/external/convergence-p0-p3.md`):
   two connectors `Virtual-1/2`, 800x1280-class, hotplug. 
2. **GM1 mobile bench VM**: **one head 828x1792 @ scale 2 (414x896 pt)**
   (`raku-core::bench::VM_HEAD_*`; `docs/external/bench.md`), T0,
   llvmpipe; second head optional (off for bench).

## Platform (Taoci VM, convergence)

- aarch64 QEMU + HVF (x86 hosts use the existing x86 pipeline; convergence
  "VM" = Taoci aarch64 QEMU, HVF, virtio-gpu without virgl, llvmpipe;
  `docs/design.md` §0 "VM"); `debian-13-genericcloud-arm64.qcow2`.
- `virtio-gpu-pci,max_outputs=2`, `virtio-multitouch-pci`
  (fallback `virtio-tablet-pci` + JSON `touch`/`swipe`, convergence §7);
  `virtio-kbd`; USB dock inputs for hotplug.
- `virtio-multitouch-pci` availability depends on QEMU build; check
  `qemu-system-aarch64 -device help | grep multitouch` in P0; record
  fallback in convergence.md.
- mobile head **828x1792@2** = physical px 828x1792, `wp_fractional_scale`
  / output transform scale 2, portrait; Handheld rotation.
- restrictive QMP; screenshots `QMP screendump ... head`;
  `scripts/vm/shot.sh NAME mobile`; evidence under `docs/screens/mobile/`.
- **M4 rig**: `scripts/bench/run-vm.sh` syncs + runs on tty2 + fetches log
  (`docs/external/bench.md`); `$HOME/fedeos/vm` is the only VM-state dir.

## Hotplug (P0/P4; `docs/external/convergence-p0-p3.md`)

- QMP `device_add`/`device_del` `usb-kbd`/`usb-mouse`.
- sysfs `/sys/class/drm/card0-Virtual-2/status` `echo off`/`on`.
- `udevadm monitor -k` `drm` change; `modetest -c`.
- P4 docked switch debounce 750/1500 ms (`glaze-dock`, P4, not GM1).

## Bench on VM (`docs/external/bench.md`)

`glaze-compositor --bench SCENARIO --bench-out frames.jsonl`; `scripts/
bench/ci-gate.sh`; baseline `bench/baselines/vm-llvmpipe.json`; T0;
3 runs median; noisy-host load avg > 2 abort.

**Not runnable in this repository.**
