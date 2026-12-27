# Roadmap

Where Peeroxide stands after **0.6.5 (pre-alpha)**, and what comes next. The numbers moved twice: audio, first planned as 0.6, shipped in 0.4.0; then H.265, muting apps and the mini player shipped as 0.6.0, so privacy controls moved to 0.7, macOS and Linux to 0.8, and distribution to 0.9. Requirement IDs (FR-, NFR-, AC-) refer to [functional-requirements.md](functional-requirements.md), [non-functional-requirements.md](non-functional-requirements.md) and [abuse-cases.md](abuse-cases.md).

```mermaid
flowchart LR
    V04["0.4 ✓<br/>Audio"] --> V05["0.5 ✓<br/>Self-update<br/>+ fullscreen"]
    V05 --> V06["0.6 ✓<br/>H.265 + 60 fps<br/>+ mute apps + mini player"]
    V06 --> B["Known bugs<br/>+ better viewer"]
    B --> V07["0.7<br/>Privacy controls"]
    V07 --> V08["0.8<br/>macOS + Linux"]
    V08 --> V09["0.9<br/>Distribution"]
    V09 --> V10["1.0<br/>Stable"]
```

## Known bugs

Fix these first; most are small.

| ID | Bug | Cause | Proposed fix |
|----|-----|-------|--------------|
| BUG-01 | **CI fails on all three platforms** (Windows, macOS, Linux). | GitHub's runners use a newer stable Rust than the project was developed with (1.97). Its clippy flags `chunks_exact_mut` with a constant chunk size in `crates/capture`, and CI treats warnings as errors. | Fix the lint (`as_chunks_mut`), and pin the toolchain with a `rust-toolchain.toml` so local and CI builds agree. What breaks on macOS/Linux after this step is still unknown. |
| BUG-02 | **The fps counter drops (e.g. to ~15 and falling) while the stream still looks smooth.** Reported in real use. | Windows only delivers a new frame when the screen changes, so a still screen legitimately produces fewer frames. The overlay counts frames received and can't tell "nothing changed" from "frames were lost". | Tell the two apart. The broadcaster knows when it skips because nothing changed, so it could signal "idle" (or count only active periods), and the overlay would show e.g. `30 fps` / `idle (screen unchanged)` instead of a falling number. |
| BUG-03 | The source list includes invisible system windows (e.g. "Windows Input Experience"). | Window enumeration doesn't filter *cloaked* windows. | Skip windows reported as cloaked by DWM. |
| BUG-04 | After a broadcaster **crashes**, it can stay in viewers' lists; clicking it fails with "Could not reach". | A crash sends no mDNS goodbye, so the entry waits for its records to expire. | Shorter record TTLs, and mark or remove a peer after a failed connection attempt. |
| BUG-05 | Wasted CPU while broadcasting a busy monitor. | On Windows builds without the capture rate-limit API (e.g. 23H2), every frame the OS delivers is copied (82 fps measured) even though only 30 are encoded. | Skip copying frames that arrive faster than the preset frame rate. |
| BUG-06 | The "capture → decode" latency line is meaningless between two computers. | It compares two different clocks. It is labelled "same machine only", but it is still shown. | Only show it when both ends are on the same machine, or measure round-trip time instead. |
| BUG-07 | Viewers of a minimized window see a frozen picture with no explanation. | Windows stops delivering frames for minimized windows; the last frame stays on screen. | Tell viewers the shared window is minimized. |
| BUG-08 | A shared window includes its title bar and frame. | Windows Graphics Capture captures the whole window. | Offer "content only" (crop the title bar, which `windows-capture` can do). |
| BUG-09 | Upgrading from 0.2 while the old version is still open leaves the old data folder behind. | The folder can't be moved while its log file is open, so it is copied instead. | Delete the old folder on a later start once nothing holds it. |

### Built but not yet verified by hand

These pass automated tests, but nobody has clicked through them yet:
- Clicking a contact under **Saved** to reconnect.
- Switching broadcasters by clicking in the list.
- Renaming yourself with Edit and restarting.
- The station window (0.6.2), by hand: the themes and the settings window (port field, mini player reset), the picker on Windows 10 (each still may flash a yellow capture border), and on macOS and Wayland (the portal source gets no still). Checked so far: broadcasting and watching with sound between two PCs, and screenshots of every view on one PC.
- Lookups (0.6.3): two PCs on a Tailscale or Headscale tailnet finding each other with no connect string, and leaving the list within about 10 s of stopping; a release build asking Tailscale without flashing a console; the Settings toggle. Checked so far: two instances on one PC (found by lookup at the saved Tailscale address, and the tailnet read from Tailscale 1.104 with a Headscale server).
- The font fix (0.6.4) on a PC with Franklin Gothic installed: opening when up to date, when the check fails, and after Skip. Checked so far: a test of egui's font timing (both the 0.6.3 and the fixed order); the release PC has no Franklin Gothic.
- The 0.2 → 0.3 data-folder migration on a real installation.
- A long session over Radmin VPN with the **Internet / VPN** preset while scrolling or playing video.
- Self-update (built for 0.5): Skip; a read-only folder showing the download link; two profiles starting at once; and a real update through GitHub, which needs a release after the first one that contains the updater. Checked on one PC with a throwaway key and a local server: installing, restarting with "Updated to …", no update loop, a tampered package rejected, and opening quickly with no server.
- H.265 (0.6.0): between two PCs on a LAN at 1080p60; the Internet / VPN preset (24 fps) over Radmin VPN; NVIDIA and Intel graphics; and a PC without a hardware H.265 encoder falling back to H.264 by itself. Checked so far: the AMD encoder (RX 6600) with the viewer on the same PC, and the fallback forced with `--codec h264`.
- Mini player (0.6.0): the resize grip and the mute button by hand; a second monitor; display scaling other than 100%; a viewer on another PC. Checked so far with two instances on one PC and synthetic input: showing on minimize, dragging, double-click back, the remembered position, stop, and closing when the stream ends.
- The tray (0.6.5): how the notifications and the red dot look (the development PC has notifications turned off), restarting Explorer, Windows 10, and a second monitor with another scale. Checked so far with two instances on one PC and synthetic input; see the README's checklist.
- Volume above 100% (0.6.5): by ear, with a real quiet stream. Checked so far with the test tone, recorded and measured.
- The update button (0.6.5): a real update through GitHub, and on Linux. Checked so far on one PC with a throwaway key and a local server.
- Muting apps (0.6.0): Discord or TeamSpeak muted in a real call, with the friends in the call watching; the mixed sound over time (hours) and with many apps playing. Checked so far: the audio probe with two tones from two processes (each muted alone, both, and unmuted live), and the checklist in the app with a viewer on the same PC.
- Audio on Windows 10 (only tested on Windows 11). Per-app capture is expected to work from 2004 (build 19041); Microsoft only documents it from build 20348.
- Audio, item by item: the test tone matching the flashing square; volume and mute; sharing a browser window (only its sound); sharing a monitor while also watching someone (no feedback); a session over Radmin VPN. Checked so far: audio between two PCs on a LAN (by hand, before the 0.4.0 release), the whole pipeline on one machine (A/V offset about +55–64 ms, no underruns), the "not sharing audio" notice, and system loopback capture.

## 0.4 — Audio (FR-14 to FR-16) · released

Goal: hear what the broadcaster hears. Released as 0.4.0, ahead of the fixes and privacy work first planned before it. Tested between PCs on a LAN; the remaining checks are listed under "Built but not yet verified by hand".

- ✅ **Desktop audio** on Windows through process loopback, excluding Peeroxide's own playback, so a peer that broadcasts and watches at once never feeds a stream back.
- ✅ **Audio of just the shared window**: the window's process tree only (Windows 10 2004+).
- ✅ Opus via the pure-Rust `opus-rs` (no CMake, no C). Sent on its own QUIC stream ahead of video. Kept in sync by delaying audio to match the video, using the capture timestamps both streams carry.
- ✅ Viewer: volume and mute, remembered. Broadcaster: "Share audio", off by default, chosen before starting, and stating exactly what it captures.
- ✅ Protocol version 2. 0.3 peers get "incompatible version".
- Known gaps:
  - Windows Store (UWP) windows share no sound: their window belongs to `ApplicationFrameHost.exe`, not the app. Detect that and say so, or look up the app's real process.
  - No mute-everything while live. The user chose to fix the audio on/off choice for a broadcast; revisit if needed (AC-11). Muting single apps works live since the "Mute apps" checklist (see 0.6).
  - Audio plays about 60 ms after the video when the video path is very fast (test pattern). That is within NFR-13, but could shrink with 10 ms Opus frames or an adaptive jitter margin.
  - Audio packets travel on a reliable stream. Over lossy internet links, QUIC datagrams with Opus loss concealment would avoid retransmission stalls.

## 0.5 — Fixes and a better viewer · released

Goal: a solid Windows build that is pleasant to watch, and that keeps itself up to date.

**0.5.0 released** with the self-update, the Windows app details, fullscreen, and much lower CPU use when sharing a window (see Performance in the README). Everyone installs it by hand once. What isn't built yet below follows in later releases, which arrive through the updater.

- **Self-update on start (FR-17, UC-09) · built.** Like Discord or Steam: the app checks GitHub Releases, downloads a newer version with progress and Skip, verifies its minisign signature against the key built into the app (AC-12, NFR-15), replaces itself and restarts. It fails open (NFR-14). Brought forward from the distribution milestone (then 0.8, now 0.9), where it was only planned as a notification. The release key exists (ID `1FAB31191B660C70`, public key in `crates/update/release-key.pub`; see [releasing.md](releasing.md)). Everyone installs 0.5.0 by hand once; later versions arrive by themselves.
- **The exe looks like a real Windows app · built.** The Peeroxide icon (pixel-art pier) in Explorer, the taskbar and the window; version details in Properties and Task Manager ("Peeroxide", © Peeroxide contributors). Plus the "Unblock" tip for the SmartScreen warning in the quickstart, README and release notes.
- All known bugs above fixed, and CI green on Windows.
- **Fullscreen viewer · built.** F11, a double-click on the video or the Fullscreen button toggle it, and Esc leaves. A bar with the name, mute, volume and exit appears when the mouse moves and hides with the cursor. It ends by itself when the stream does (FR-18, UC-10).
- **Zoom**: fit to window (current behaviour), 100% (pixel-exact, scrollable), and fill.
- **Pop-out window**: watch the stream in its own window while the controls stay in the main one. The mini player covers the minimized case; this would be a normal, decorated window next to a visible main one.
- **Toggle the stats overlay**, off by default for normal users · built in 0.6.2 (Settings → Show debug figures).
- Show the broadcaster's name and ID on the video while watching.

## 0.6 — H.265, muting apps and the mini player · released

Goal: a sharper stream for less, sound without the echo of a voice call, and a stream that keeps playing in a corner.

**0.6.0 released** with H.265, muting apps and the mini player. It changes the protocol (version 3), so 0.5 and 0.4 peers get "incompatible version"; 0.5 installs update themselves when they start.

**0.6.1** adds the first Linux package (`linux-x64`, built in a Debian container, glibc 2.35+), signed, and turns on the self-update for it. Nothing changes on Windows. Linux still counts as untested (see 0.8): so far it has only been started on Arch (Hyprland, Wayland).

**0.6.2** (Windows only; Linux stays on 0.6.1 until its next package) redesigns the main window, contributed in #15: the name row and a settings gear open the left column and the video takes the full height; **Start broadcasting** opens a picker with a still of each source; six themes with a dark and a light side; the debug figures hidden unless turned on. No protocol change: it works with 0.6.0 and 0.6.1.

**0.6.3** (Windows only; Linux stays on 0.6.1) finds broadcasters where multicast doesn't reach, in #16: while broadcasting, a peer answers lookups on UDP 47123, and viewers ask their saved contacts and the online devices of their Tailscale tailnet (also with Headscale). No protocol change: it works with 0.6.0 to 0.6.2, which don't answer lookups but still show up through mDNS or under Saved.

**0.6.4** (Windows only; Linux stays on 0.6.1) fixes 0.6.3 closing on a normal start, contributed in #17. When the update check ended without installing anything, the main window drew with the condensed face in the same frame that loaded it, before egui had bound it. On PCs with Franklin Gothic (it comes with Microsoft Office) that panicked right after "Checking for updates…". The fonts are now installed before the first frame. No protocol change.

**0.6.5** (Windows only; Linux stays on 0.6.1) keeps Peeroxide running in the tray, shows what changed after an update, looks for updates while running, and lets the volume go above 100%, in #18 to #21. No protocol change: it works with 0.6.0 to 0.6.4.

- **The tray (FR-22 to FR-24, UC-12, UC-13) · built.** On Windows, closing the window keeps Peeroxide in the tray: a broadcast goes on, and a watched stream goes on as sound only. The icon's menu stops either, shows the number of viewers, mutes apps and changes the volume. Starting Peeroxide again opens the running copy. It can be turned off in Settings.
- **What's new (FR-25, UC-14) · built.** After an update, Peeroxide shows what changed, once. Every version's changes can be read from the bottom of the left column.
- **Update button (FR-26, UC-15) · built.** Peeroxide also checks every 12 hours while it runs, and offers a new version with a button.
- **Volume above 100% (FR-27, UC-16) · built.** Quiet streams can be turned up to 150%, or any limit set in Settings, without distorting. Each person's volume is remembered.
- **H.265 on the GPU, and 60 fps · built.** Broadcasts are encoded in H.265 by the graphics card (Media Foundation: the NVIDIA, AMD and Intel encoders), with H.264 on the CPU as the automatic fallback, including mid-broadcast. Viewers decode H.265 with libde265, compiled into the exe on every platform. New presets 720p60 and 1080p60; Internet / VPN goes from 20 to 24 fps. Presets are saved by id, so renaming one keeps the user's choice. Protocol version 3 (a codec byte in every video frame): 0.5 and 0.4 peers get "incompatible version" and update themselves.
- **Mute apps in a monitor's shared sound (FR-20) · built.** A checklist of the apps playing sound; ticked ones are left out of what viewers hear, so friends in a Discord or TeamSpeak call don't hear themselves. Voice chat apps start ticked; it works live and is remembered per app. Windows allows one excluded process tree per capture, so muting switches to one capture per other app, mixed. No protocol change.
- **Mini player (FR-21, UC-11) · built.** Like Discord's picture-in-picture: minimizing Peeroxide while watching (or "🗗 Mini player") keeps the stream in a small window on top of the others. It can be dragged and resized, reopens where it was left, and has mute, back to Peeroxide and stop watching. A deferred egui viewport, pre-created hidden and revealed from `App::logic`, because eframe runs no ui pass for a minimized window.

## 0.7 — Privacy controls (AC-02)

Goal: the broadcaster decides who watches. Today anyone who can reach you on the network can watch while you broadcast.

- **See who is watching**: names and IDs of connected viewers, live, in the broadcast panel.
- **Kick** a viewer.
- **Approve / deny** new viewers with a prompt ("Bob (FD7C-A21D) wants to watch"), with "always allow" remembered per ID.
- **Optional password** for a broadcast.
- Viewers authenticate with their own identity (mutual TLS using the certificate every peer already has), so the ID the broadcaster sees can't be faked.
- Protocol change: viewers wait for approval before video starts. Bump the protocol version (to 4; audio took 2 and H.265 took 3) and keep the "incompatible version" message clear.
- The approval and access controls cover audio too: today anyone who can watch a broadcast also hears it (AC-11).

## 0.8 — macOS and Linux

Goal: the same features on all three platforms, tested on real machines. Targets: Windows 10 and 11, macOS, and Linux on both X11 and Wayland.

- CI green on macOS and Linux (after BUG-01).
- **macOS**: run the ScreenCaptureKit path; handle the Screen Recording permission flow (prompt, restart hint); package as an `.app` so the permission belongs to the app, not the terminal.
- **Linux**: run the PipeWire / xdg-desktop-portal path on Wayland (GNOME and KDE), and support X11 too (decided: both are targets). `scap` 0.0.8 only captures through the portal, so X11 needs its own capture path or a different library.
  - Known risk: the `scap` 0.0.8 Linux backend asks PipeWire for RGBA but panics if it actually receives it. Patch or replace it before calling Linux supported.
- Cross-platform interoperability (FR-13): Windows ↔ macOS ↔ Linux sessions verified.
- **H.265 encoding** on the GPU: VideoToolbox on macOS, VAAPI on Linux, behind the same `VideoEncoder` trait. Until then these platforms broadcast H.264; they already decode H.265.
- **Audio capture** (0.4 capture is Windows-only; playback and everything else already builds for all three):
  - **macOS**: ScreenCaptureKit audio through the `screencapturekit` crate `scap` already pulls in. It has `captures_audio` and `excludes_current_process_audio`, and returns PCM buffers. Needs macOS 13+; macOS 12.3–12.x keeps video only, with a note. Uses the same Screen Recording permission. To verify on a real Mac: a window share gets only that window's app's sound.
  - **Linux**: audio is the same on X11 and Wayland; it depends on the sound server. Decide between:
    - PipeWire natively: already a dependency. Per-app capture and "everything except Peeroxide" by linking app streams. Doesn't reach systems where PulseAudio plays the sound (e.g. Ubuntu 22.04 LTS).
    - PulseAudio's API: works on PulseAudio and on PipeWire (through pipewire-pulse). Needs `libpulse-dev` to build. Excluding Peeroxide's own playback is harder, so broadcasting while watching could feed a stream back.
  - **Muting apps (FR-20)**: ScreenCaptureKit can exclude several applications natively (`excludingApplications`), so macOS needs no mixing. On Linux, PipeWire links per application, so muted apps just aren't linked.
  - **Linux window shares**: on Wayland the portal doesn't say which window was picked, so the window's app can't be found. Share all sound except Peeroxide, labelled as such, or add a "which app's sound?" picker.
  - Needs real machines: none of this can be tested from the Windows development PC. CI (after BUG-01) covers compiling and unit tests only.

## 0.9 — Distribution

Goal: installing and updating is easy and trustworthy.

- **Release builds in CI**: a GitHub Actions workflow builds, zips and attaches the binaries to a GitHub release when a tag is pushed. It also enables NASM, so OpenH264 uses its optimized assembly, which local builds without NASM don't.
- **Installer** for Windows (MSI or a setup `.exe`) with Start-menu shortcut and uninstall. Packages for macOS (`.dmg`) and Linux (AppImage or Flatpak) once 0.8 lands.
- **Updates**: the Windows self-update shipped early (see 0.5). Here: update packages for macOS (`.app`) and Linux, and signing releases in CI with the key stored as a secret, if CI builds the releases.
- **Code signing** so Windows stops showing the SmartScreen warning. Until then, the "Unblock" tip and the self-update keep it to one warning per tester. Options, as of 2026-09:
  - **Azure Artifact Signing** (Microsoft, ~US$10/month): only for individuals in the US or Canada, so not available to this project as it stands.
  - **Certum Open Source Code Signing** (~US$50–70/year): open to individual open-source developers, with identity checked by documents. The key lives in their cloud (SimplySign) and signing uses `signtool`, which fits `just package`. Certificates now last at most 459 days.
  - **SignPath Foundation** (free for open source): needs releases built by CI (GitHub Actions, after BUG-01) and approved per release. The publisher shows as "SignPath Foundation", and the project must credit SignPath and publish a code-signing policy.
  - Since 2024, no certificate (OV or EV) gives instant SmartScreen trust. Signed apps still build reputation as people download and run them, so early warnings may continue for a while.
  - macOS needs Apple notarization.
- **H.264 licensing**: ship Cisco's prebuilt OpenH264 library, which the `openh264` crate can load and which is covered by Cisco's patent license, instead of compiling it from source.
- **H.265 licensing**: H.265 has several patent pools and nothing like Cisco's free license. The GPU encoders are licensed through their makers; the libde265 decoder isn't. Look into it before distributing widely; options include decoding on the GPU through the operating system (Windows' HEVC extension, VideoToolbox, VAAPI), where the platform carries the license.

## 1.0 — Stable

Goal: something you can hand to anyone.

- Everything above done and verified on Windows, macOS and Linux.
- **Security hardening (AC-09)**: fuzz the protocol parsers and the decoder input path; run video decoding in a separate, restricted process.
- A compatibility policy: from 1.0 on, newer versions still talk to older 1.x versions.
- Manual test checklist run on real machines for each release.

## Later / ideas

Not scheduled; to be picked up when they become important.

- **Hardware H.264 encoding**, for graphics cards with an H.264 encoder but no H.265 one, and **hardware decoding** (D3D11 video on Windows), so 1080p60 H.265 costs viewers less CPU (NFR-03). H.265 encoding on the GPU already shipped (see 0.6).
- IPv6 support.
- 1440p presets (realistic now that H.265 is encoded on the GPU; decoding on the viewer's CPU is the limit).
- Viewer-side recording of a stream.
- Pointer highlighting or drawing on the shared screen.
- Discovery on other networks that block multicast (e.g. ZeroTier without multicast, plain WireGuard) for people never connected to before. Since 0.6.3, saved contacts and Tailscale tailnets are found by lookups.
