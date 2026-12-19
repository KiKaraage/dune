# Flatpak Vulkan/resize fix

## Symptom

Default Flatpak (`flatpak run --user cz.viceverse.serein`) on the reported
Chromebook/crosvm Intel integrated + Virtio-GPU setup shows the UI, but
window resize lags/hangs. Logs include:

- `MESA: error: vdrm_device_connect failed`
- `radv/amdgpu: failed to initialize device.`

Rune reports the Intel Virtio GPU as the compositor's GPU. This is not a
missing DRM/sandbox permission: the sandbox has `/dev/dri`, `devices=dri`,
Wayland, and Vulkan ICDs (intel, intel_hasvk, lvp, nouveau, radeon, virtio).
The evidence points to the runtime Mesa/Vulkan loader probing/initializing
the AMD radv/radeon ICD (and a resulting fallback/stall), not simply
llvmpipe.

## Control

The tarball/native build (host Mesa, unsandboxed) has no amdgpu attempts and
resizes fine. Do not change it.

## Confirmed workaround

```sh
flatpak run --user --env=VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/intel_icd.x86_64.json cz.viceverse.serein
```

## Fix

The Flatpak manifest now sets the same default in `finish-args`:

```json
"--env=VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/intel_icd.x86_64.json"
```

in `rune-overlay/packaging/flatpak/cz.viceverse.serein.json`, with a comment
in `packaging/flatpak/build.py` and this doc. The tarball/native build is
unchanged. CI commits the applied overlay plus fonts before `build.py`, so
the env is part of the shipped app.

## Limitation and override

This default is intentionally Intel-only for the reported hardware; it does
not silently support AMD/other GPUs. Override per user:

```sh
flatpak override --user --env=VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/<your>.json cz.viceverse.serein
flatpak override --user --unset-env VK_ICD_FILENAMES cz.viceverse.serein
```

or use the tarball/native build. For AMD/other GPUs, use the matching ICD
path in that runtime (inspect the runtime ICD dir; paths can differ — in
this container the runtime ICD dir is a symlink to the host's Mesa ICDs,
while the reported sandbox uses `intel_icd.x86_64.json`). Do not assume the
Intel path exists elsewhere.

## CPU/software mode

The in-app Renderer setting (CPU/Software) maps to Rune `CpuFirst::Only` and
the CpuPainter; it does not change the Flatpak ICD list. Per the pinned Rune
docs, CPU-first/Only selects the CpuPainter without a GPU adapter; the Intel
ICD remains available for the window surface/compositor. A Vulkan software
ICD such as lvp is not required for CPU painting in the current Rune pin;
if a future build needs one, add it via the Flatpak override and keep the
hardware ICDs for Hardware mode. Verify on the target runtime.

## Verification

- Default Flatpak resizes smoothly; logs show the expected Intel path and no
  radv/amdgpu probe stall.
- Compare with the explicit workaround; both should behave the same.
- Tarball/native unchanged.
- Other hardware: override the ICD list or use the tarball; record the exact
  runtime ICD filenames for that host/runtime.