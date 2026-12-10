# The installer, installed

What `installer/` makes and how each disk is checked in an emulator. The project is described by [INS-1 to INS-3](decisions.md); this page is the evidence and the commands. The disks are built with `installer/tools/build-disks.sh` and checked with `installer/tools/verify-disks.sh`, which ends with the size gate (`installer/tools/size-gate.py`): each file's packed size, the program bytes and the free bytes of each disk against the budgets in `installer/budgets.toml` (INS-22: `QUILLDOS.EXE`, `QUILL32.EXE` with W9X-138, every staged `.DMD` by its bare name and every staged `.DLL` by `<target>/NAME`, INS-28; a module with no row fails the gate, and a disk's program bytes include the modules on it), written after the raw listing in `installer/out/SIZES.txt` and, in CI, into the job summary; the tests below install from those images.

The DOS disk carries `QUILL.FNT` (built by `quill-fntgen --set desk`, 786,341 bytes, packed to about 364 KB, budget `[font."QUILL.FNT"]`) and installs it beside `QUILLDOS.EXE`, so `QUILLDOS /G` run from the install folder draws graphics (INS-33). Because the font fills most of the floppy, the DOS disk holds the Canadian dictionary only; the Windows disks keep all three (INS-34). Every disk's root and every install folder holds `NOTICES.TXT`, which `stage.sh` assembles from `installer/NOTICES.TXT` (CWSDPMI), `dict/scowl/COPYRIGHT` (SCOWL) and `assets/fonts/desk/OFL.txt` (the Desk fonts) and `verify-disks.sh` checks. The disk assembly is reproducible: `build-disks.sh --twice` builds twice from the same staged files and fails if a sum differs, and clean rebuilds of the DOS and Windows 3.x programs give byte-equal images; `QUILL32.EXE` differs in 8 bytes of its debug GUID between clean builds, so the Windows 95 image is not yet byte-reproducible from source (INS-35).

The optional RTF and TXT components start unticked (INS-2, INS-38). Screenshots made before the pin moved to 083b99a show them ticked.

## DOS

`installer/tools/e2e-dos.sh` copies the floppy's files to a folder DOSBox Staging mounts as `C:`, runs `SETUP.EXE` with keys typed through the emulated keyboard, checks every installed file against `installer/dist/`, runs Quill on a sample, runs `QUILLDOS /G` from the install folder and again from another folder (the font is looked for beside the program first, DOS-148) to prove the installed font is found, then removes it with `SETUP /U`. The text of each screen the installer drew is also read back (`LI_DUMP`).

The screenshots come from `SHOTS=docs/media installer/tools/e2e-dos.sh`. The script starts its own virtual X server and DOSBox is a window on it, so it never reads or types into the desktop. It saves every distinct frame of a run and picks the pages by their order, which the keys fix.

| | |
|---|---|
| ![Welcome](media/install-dos-welcome.png) | ![Licence](media/install-dos-licence.png) |
| ![Licence accepted](media/install-dos-licence-accepted.png) | ![Folder](media/install-dos-folder.png) |
| ![Components](media/install-dos-components.png) | ![Ready](media/install-dos-ready.png) |
| ![Copying](media/install-dos-copying.png) | ![Done](media/install-dos-done.png) |
| ![Quill running](media/install-dos-quill.png) | ![Quill's File menu](media/install-dos-quill-menu.png) |
| ![Uninstall: confirm](media/install-dos-uninstall-confirm.png) | ![Uninstall: done](media/install-dos-uninstall-done.png) |

The uninstall's last page is the install's "done" page with its wording, because the retro runtimes share one done layout. The copy itself takes under a second and is not on a frame.

To run it again:

```sh
bash dos/tools/fetch-tools.sh        # once
bash installer/tools/stage.sh --build && bash installer/tools/build-disks.sh
SHOTS=docs/media bash installer/tools/e2e-dos.sh    # leave SHOTS out to run without screenshots
```

## Windows 3.x

`installer/tools/e2e-w31.sh` installs from `QUILL-W31.IMG` onto Windows for Workgroups 3.11 in DOSBox-X, starts Quill from Program Manager and removes it again. It needs the owner's Windows 3.11 tree (never committed): `W31_TREE`, by default the play harness's `~/.cache/quill16-play/w31-base`, which is only read, because the script copies it first. DOSBox-X runs in a container of its own on a private virtual X server, so the desktop is never read or typed into. The disk's files are on `D:`, and two Windows sessions run over the same `C:`:

1. `SETUP.EXE /PLAY ... /PAUSE=2500` steps through the wizard (each page is held for 2.5 s and the script takes its picture then), then Program Manager is brought up from its icon with Ctrl+Esc and Return, with the new group open. Return on the group's "Quill" item starts Quill.
2. `SETUP.EXE /U C:\QUILL` steps through the uninstall, and Program Manager is shown again.

The host checks every installed file against `installer/dist/` and the receipt, `QUILL.GRP` and `PROGMAN.INI`, the `qld=C:\QUILL\QUILL.EXE ^.qld` line in WIN.INI's `[Extensions]`, and after the uninstall that the files, the group, `QUILL.GRP` and the `qld=` association are gone and every other `[Extensions]` line is as it was.

| | |
|---|---|
| ![Welcome](media/install-w31-wizard-welcome.png) | ![Licence](media/install-w31-wizard-licence.png) |
| ![Folder](media/install-w31-wizard-folder.png) | ![Components](media/install-w31-wizard-components.png) |
| ![Ready](media/install-w31-wizard-ready.png) | ![Done](media/install-w31-wizard-done.png) |
| ![The Quill group in Program Manager](media/install-w31-group.png) | ![Quill selected in the group](media/install-w31-group-quill-selected.png) |
| ![Quill started from the group](media/install-w31-quill-running.png) | ![Uninstall: confirm](media/install-w31-uninstall-confirm.png) |
| ![Uninstall: done](media/install-w31-uninstall-done.png) | ![Program Manager after the uninstall](media/install-w31-removed.png) |

What the run showed, beyond passing:

- The group holds three items: Quill, Quill Help and Uninstall Quill (the install keeps `UNINST.EXE`).
- The optional components (`.RTF` and `.TXT` files with Quill) start unticked, so WIN.INI's `[Extensions]` names Quill for `qld=` only and the script fails if it names anything else. Ticked, the uninstall gives `txt=notepad.exe ^.txt` back (INS-38). Before the pin moved, they started ticked and unticking them changed nothing.
- The uninstall leaves empty `qld=` and `rtf=` lines in `[Extensions]` for the types that had no owner. Windows reads an empty value as no association, so the check accepts them and the script says so. Removing the key is the installer's to fix.
- `C:\QUILL` is not removed when Quill has run from it: this Win16 build writes `QUILL.INI`, `STACK.LOG` and `PICS.LOG` beside the program (the stack log and settings are written when Quill ends), and the uninstall removes only what the receipt lists (INS-2). The script allows exactly those names and says so.
- Quill's window, started from the Program Manager group, is still up 5 s after it opens: the script looks at the screen every second for those 5 s and fails if the window has gone, then closes it with Alt+F4 and fails if it is still there. It once read as closing after about a second; that was the script, not the program (ImageMagick prints a large pixel count as a fraction, which the shell test could not read, so a window that was up counted as no window). It no longer reads `STACK.LOG`. Five runs of the script in a row passed.
- The uninstall's last page repeats the install's wording ("Setup has finished installing Quill"), because the Windows 3.x runtime shares one done layout.

To run it again:

```sh
bash installer/tools/stage.sh --build && bash installer/tools/build-disks.sh
SHOTS=docs/media bash installer/tools/e2e-w31.sh    # leave SHOTS out to run without screenshots
```

## Windows 95

The wizard's left panel is Quill's own picture (INS-39): `installer/themes/quill-classic/theme.toml` names `[win32] side_image = "side.bmp"`, and `side.bmp` is rendered from the master `assets/installer/quill-setup-side.svg` by `installer/tools/render-side-art.sh` (164 by 328, uncompressed, bottom-up, 8 bits on a 64-colour palette). The picture sets the window's size, 500 by 380 on every page. The foot stays dark and empty because Setup draws `Step N of M` over it in white. To change the art, edit the SVG, run the script and commit both. The DOS and Windows 3.x themes take no bitmap and are unchanged.

`installer/tools/e2e-w95.sh` installs from `QUILL-W95.IMG` onto Windows 95 OSR2.5 in DOSBox-X, using Liminal Installer's Windows 95 test bed scripts (`scripts/win95/lib.sh` and `mouse.sh`, from the checkout `installer/liminst.rev` pins, or `LIMINAL_INSTALLER`). The base image comes from the owner's CD, is only read (it is linked from `W95_BASE_DIR`, default `/mnt/games/media/win95-testbed`), and each run boots a sparse copy. The test bed folder (`~/.cache/quill16-w95`), the Xvfb display and the container (`quill16-install-w95`) are the script's own, so the play harness is never touched. `W95_BASE_KIND=ie4` boots the Internet Explorer 4 base instead (not run here).

It is one boot. WIN.INI's `run=` line starts `D:\SETUP.EXE`; Return is Next on every page, and one mouse click accepts the licence, because the wizard's radio buttons take no keys. The same boot then copies the install to `D:` and checks it against `installer/dist/`, opens Start > Programs > Quill and Add/Remove Programs (`control appwiz.cpl`), writes the registry keys out with `regedit /e` and reads them back, starts Quill from the Start menu, and runs `UNINST.EXE /U` as Add/Remove Programs would. After that the keys, the Start menu folder and the files are checked again, and `.txt` and `.rtf` must be as they were before the install.

| | |
|---|---|
| ![Welcome](media/install-w95-wizard-welcome.png) | ![Licence](media/install-w95-wizard-licence.png) |
| ![Licence accepted](media/install-w95-wizard-licence-accepted.png) | ![Folder](media/install-w95-wizard-folder.png) |
| ![Components](media/install-w95-wizard-components.png) | ![Ready](media/install-w95-wizard-ready.png) |
| ![Copying](media/install-w95-wizard-copying.png) | ![Done](media/install-w95-wizard-done.png) |
| ![Start, Programs, Quill](media/install-w95-start-programs-quill.png) | ![Add/Remove Programs with Quill](media/install-w95-add-remove-programs.png) |
| ![Quill started from the Start menu](media/install-w95-quill-running.png) | ![Quill closed](media/install-w95-quill-closed.png) |
| ![Uninstall](media/install-w95-uninstall-confirm.png) | ![Uninstall: done](media/install-w95-uninstall-done.png) |
| ![Start menu without Quill](media/install-w95-start-programs-after.png) | ![Add/Remove Programs without Quill](media/install-w95-add-remove-after.png) |

What the registry holds after the install (read back from `regedit /e`): `HKCR\.qld` is `hq.liminal.quill.qld`, whose value is "Quill document", with `DefaultIcon` `C:\Program Files\Quill\QUILL32.EXE,0` and `shell\open\command` `"C:\Program Files\Quill\QUILL32.EXE" "%1"`; `HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\hq.liminal.quill` has `DisplayName`, `DisplayVersion`, `Publisher`, `InstallLocation` and `UninstallString`.

What the run showed, beyond passing:

- The optional components start unticked, so `.txt` and `.rtf` keep their owners and the script fails if either changes (INS-38). `e2e-wine-assoc.sh` covers the ticked case under Wine: `.txt` and `.rtf` become `hq.liminal.quill.txt` and `.rtf`, and the uninstall gives `txtfile` and `rtffile` back.
- The uninstall leaves the empty folder `C:\Program Files\Quill`. The script says so and does not fail on it.
- The welcome page draws only its heading: its body text is missing in the Windows 95 wizard (the Windows 3.x one shows it). The done page of the uninstall shows the install's wording and "Launch Quill".
- The Start menu has "Quill" and "Quill Help" only; the Read Me item the plan listed is not made.
- The mouse is the unreliable part (the guest lags the host's clicks on a busy machine), so the script waits for the pointer, checks that Next became enabled and tries three times. Without that, one run in three stayed on the licence page.

To run it again:

```sh
bash installer/tools/stage.sh --build && bash installer/tools/build-disks.sh
SHOTS=docs/media bash installer/tools/e2e-w95.sh    # leave SHOTS out to run without screenshots
```

## Printed media

Labels for the three disks, the all-in-one disk and a documents disk, the CD face and jewel case inserts, stickers, a manual booklet and a shortcut card are drawn by `assets/media/gen_media.py` and laid out on Letter and A4 by `assets/media/render.py`, in two directions (INS-23 to INS-25). The sizes, the standards they follow and how to change the version on them are in [assets/media/README.md](../assets/media/README.md).
