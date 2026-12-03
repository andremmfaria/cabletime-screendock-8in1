# Windows vendor driver disable and restore runbook

This runbook is written from existing research notes before any Windows host is available. It is verified against a real Windows host only by the live Windows check. Every step below is marked known or unverified; treat the whole procedure as unverified until the live Windows check runs and corrects it.

## Purpose

The CABLETIME ScreenDock (VID_1DE1&PID_F201) exposes its built-in panel over two vendor-defined HID interfaces, not a standard video class. On Windows, the vendor's own software opens those HID paths and will hold them open or race the hub for them. Before `screendock-hub` can open the device's HID interface itself, the vendor software needs to be stopped, and kept from restarting on its own, without uninstalling the device or disturbing the rest of the dock's function (storage, audio, Ethernet, card readers, which are unrelated USB interfaces on the same composite device).

## What runs on the Windows host, and what it touches

| Name | Role | HID path it opens | Source |
|---|---|---|---|
| `USBDisplayService.exe` | Background service process; writes a JSON-RPC heartbeat and listens for responses | `VID_1DE1&PID_F201&MI_00&COL01` (HID Comm, Report ID 1) | R-015 |
| `USB Display.exe` | GUI/tray application; runs the H.264 encoder and sends video | `VID_1DE1&PID_F201&MI_01&COL01` (HID Display, Report ID 2, high confidence, not yet live-verified) | R-015 |
| `ImgEnc.dll` | Colorspace/JPEG utility library loaded by `USB Display.exe`; not a standalone process and does not itself touch HID | n/a | R-015 |

Both binaries were recovered from a real installed copy of the vendor software (not just the installer wrapper) and decompiled enough to identify their one `hid_write` call site each. `USBDisplayService.exe` never writes video; its only job is the MI_00 heartbeat. `USB Display.exe` is the only process observed opening MI_01, feeding it H.264 SPS/PPS and per-frame data through `EZDisplayTransmitter::SendHID` (R-015).

There is no separate vendor kernel-mode driver to find in Device Manager's driver store. The dock's two HID collections are plain vendor-opaque USB HID (Usage Page 0xFFFF), the class Windows binds its own generic HID driver to automatically; the vendor supplies only the two user-mode programs above plus the colorspace DLL they load (docs/project/reference/device/security-assessment.md, "HID devices get a generic driver for free"). So "disable the driver" in practice means stopping and disabling these two programs, not removing a `.sys` driver.

The installer that ships `USBDisplayService.exe` and `USB Display.exe` is a Ghost Installer Studio package (`USBDisplay.exe`, signed by Actions Microelectronics Co., Ltd.) that extracts bundled files and writes a `Run`/`RunOnce` autostart registry entry for the resulting tray app (R-010). Neither the exact autostart registry key path nor the exact Windows service name registered for `USBDisplayService.exe` in the Service Control Manager was recovered by any research pass; both are inferred from the executable file names alone and must be confirmed on the live host (see Unknowns).

The real Windows driver application itself (as opposed to the installer wrapper) was captured and analyzed only once, during a live install on a research host (R-015); no second independent capture exists to cross-check service naming or install paths (R-014).

## Disable procedure

Run every command from an elevated (Administrator) PowerShell prompt. Each step's command names are only as good as the open items below; confirm the exact service name and process name against the live host's own `Get-Service`/`Get-Process` output before running the stop and disable commands for real, per the live Windows check.

1. Confirm the dock is enumerated and identify the live service and process names.

```powershell
Get-PnpDevice | Where-Object { $_.InstanceId -like "*VID_1DE1&PID_F201*" }
Get-Service | Where-Object { $_.DisplayName -like "*USB Display*" -or $_.Name -like "*USBDisplay*" }
Get-Process | Where-Object { $_.Path -like "*USB Display*" -or $_.ProcessName -like "*USBDisplay*" }
```

This step is standard Windows administration, not vendor-specific, and is not itself sourced from research; it exists to resolve the exact names the later steps need. (unverified until run on the live host)

2. Stop the heartbeat/control service.

```powershell
Stop-Service -Name "<service name from step 1>" -Force
```

The target is the service hosting `USBDisplayService.exe`, which owns MI_00 (R-015). (unverified: exact `-Name` value, inferred from the exe file name only)

3. Stop the GUI/video process.

```powershell
Stop-Process -Name "USB Display" -Force
```

The target is `USB Display.exe`, which owns MI_01 and runs the H.264 encoder (R-015). (unverified: exact process display name as Windows reports it)

4. Disable the service's start type so it does not come back on reboot or on device replug.

```powershell
Set-Service -Name "<service name from step 1>" -StartupType Disabled
```

(unverified: same name dependency as step 2)

5. Prevent the GUI app from relaunching itself at logon.

Locate and remove or disable the autostart entry the installer created for `USB Display.exe` (R-010 confirms a `Run`/`RunOnce` registry key is written by the Ghost Installer action engine for the tray app, but no research pass recovered the exact key name, value name, or hive path). Check both of the standard locations and record what is actually found, since neither is confirmed yet:

```powershell
Get-ItemProperty "HKLM:\Software\Microsoft\Windows\CurrentVersion\Run"
Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
```

(unverified: this step only names the two generic locations such an entry would conventionally live in; it is not sourced from a specific research finding of the actual key)

6. Leave the rest of the composite device alone. The mass storage (virtual CD), audio, and the other HID collection are separate functions of the same VID_1DE1&PID_F201 device and are not part of this procedure; nothing above should be applied at the device level (do not disable the whole PnP device in Device Manager), only at the process/service level, so the storage and audio interfaces keep working if the host still needs them (docs/project/reference/device/security-assessment.md, Finding 1).

## Verifying each step

- After step 1: the service and process both show in their respective `Get-Service`/`Get-Process` output before any stop command runs; if neither resolves, the names in steps 2 to 4 are wrong and must be re-derived from the live host, not assumed from the exe file names in R-015.
- After steps 2 and 3: `Get-Service -Name "<name>"` reports `Stopped`, and `Get-Process -Name "USB Display"` returns no result (`ErrorAction SilentlyContinue` recommended to avoid a terminating error on the expected miss).
- After step 4: `Get-Service -Name "<name>"` reports `StartType: Disabled`. Replug the dock (or reboot) and confirm the service stays `Stopped`.
- After step 5: reboot or log off and back on, confirm `Get-Process -Name "USB Display"` still returns nothing.
- Final check, the actual goal of this whole procedure: with the vendor service and process stopped and disabled, confirm `screendock-hub` (the Windows port of the hub) can open both HID paths itself, specifically `VID_1DE1&PID_F201&MI_00&COL01` and `VID_1DE1&PID_F201&MI_01&COL01`, without a sharing violation. This final check is itself unverified offline; it is the actual content of the live Windows probe and its verification, not something this runbook can confirm on its own.

## Restore procedure

Reverse order of the disable steps, run elevated.

1. Re-enable the service's start type.

```powershell
Set-Service -Name "<service name>" -StartupType Automatic
```

(matches the start type the vendor installer originally set; the original start type itself was not recorded by any research pass and should be read and noted before step 4 of the disable procedure runs for real, so this restore step sets it back exactly rather than guessing `Automatic`)

2. Start the service.

```powershell
Start-Service -Name "<service name>"
```

3. Restore the autostart entry removed or disabled in step 5 of the disable procedure, using whatever value was recorded there before removal, then log off and back on (or reboot) to confirm `USB Display.exe` relaunches on its own.

4. If any step fails or the dock stops working correctly for its normal vendor-driven use, the full restore is: re-enable the service start type, start the service, restore the autostart entry, reboot. If that does not bring the vendor software back to its original state, reinstalling `USBDisplay.exe` from CABLETIME's own distribution (not the dock's bundled autorun copy, per the autorun caveat in docs/project/reference/device/security-assessment.md) is the fallback, since this procedure only stops and disables existing installed software and does not modify or remove any files.

## Rollback

This procedure changes only service start type and process/registry state; it installs nothing and deletes no files. Rollback is the restore procedure above. If the restore procedure itself cannot bring the service or autostart entry back because the exact original names or values were never recorded on the live host, the documented fallback is reinstalling the vendor driver from CABLETIME's own download, not from the dock's own autorun CD gadget, given the supply-chain caveat already raised about that autorun path (docs/project/reference/device/security-assessment.md, Finding 2).

## Known versus unverified

Known, from decompiled code (R-015):

- `USBDisplayService.exe` is the only process observed writing to MI_00 (heartbeat/control), and never touches MI_01.
- `USB Display.exe` is the only process observed writing to MI_01 (video), via `EZDisplayTransmitter::SendHID`.
- There is no separate vendor kernel-mode driver; the HID class binding is Windows's own generic HID driver (device/security-assessment.md).
- The installer that ships both programs writes a `Run`/`RunOnce` autostart entry for the GUI app (R-010), though not which exact key.

Unverified, pending the live Windows check on the live host:

- The exact Service Control Manager name registered for `USBDisplayService.exe` (distinct from its file name).
- The exact registry path and value name of the autostart entry for `USB Display.exe`.
- The install paths of both binaries on disk.
- The service's original `StartupType` before any change, needed to restore it precisely rather than assuming `Automatic`.
- Whether stopping the service alone fully releases the MI_00 handle, and whether killing the GUI process alone fully releases the MI_01 handle, or whether Windows holds either handle open briefly after process exit.
- Whether `screendock-hub` can in fact open both HID paths once the vendor software is stopped and disabled, which is the actual pass/fail condition for this whole runbook and the specific content of the live Windows check.
