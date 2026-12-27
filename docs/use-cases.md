# Use Cases

Actors:

- **Broadcaster** — a user sharing their screen.
- **Viewer** — a user watching another peer's screen.
- **Discovery Service** — the mDNS-based mechanism peers use to find each other on the LAN (not a separate server; it runs as part of every peer).
- **Update Service** — GitHub Releases, where signed new versions of the app are published. The app only reads from it.

Any peer can act as a Broadcaster, a Viewer, or both at the same time.

## Overview

```mermaid
flowchart LR
    Broadcaster(["Broadcaster"])
    Viewer(["Viewer"])

    UC1["UC-01<br/>Discover Broadcasters"]
    UC2["UC-02<br/>Start Broadcasting"]
    UC3["UC-03<br/>View Broadcaster Stream"]
    UC4["UC-04<br/>Switch Viewed Broadcaster"]
    UC5["UC-05<br/>Stop Broadcasting"]
    UC6["UC-06<br/>Handle Broadcaster Disconnection"]
    UC7["UC-07<br/>Broadcast With or Without Audio"]
    UC8["UC-08<br/>Adjust Stream Volume"]
    UC9["UC-09<br/>Update on Start"]
    UC10["UC-10<br/>Watch in Fullscreen"]
    UC11["UC-11<br/>Watch in the Mini Player"]
    UC12["UC-12<br/>Keep Peeroxide in the Tray"]
    UC13["UC-13<br/>Listen in the Background"]
    UC14["UC-14<br/>See What Changed"]
    UC15["UC-15<br/>Update Without Reopening"]
    UC16["UC-16<br/>Boost a Quiet Stream"]
    User(["Any user"])

    Broadcaster --> UC2
    Broadcaster --> UC5
    Broadcaster --> UC7
    Viewer --> UC1
    Viewer --> UC3
    Viewer --> UC4
    Viewer --> UC6
    Viewer --> UC8
    Viewer --> UC10
    Viewer --> UC11
    User --> UC9
    User --> UC12
    User --> UC14
    User --> UC15
    Viewer --> UC13
    Viewer --> UC16

    UC3 -.includes.-> UC1
    UC4 -.includes.-> UC3
    UC6 -.extends.-> UC3
    UC7 -.extends.-> UC2
    UC8 -.extends.-> UC3
    UC10 -.extends.-> UC3
    UC11 -.extends.-> UC3
    UC13 -.extends.-> UC3
    UC16 -.extends.-> UC8
    UC13 -.extends.-> UC12
```

## UC-01 — Discover Broadcasters

- **Actor:** Viewer
- **Preconditions:** The viewer's app is running and connected to the LAN.
- **Main flow:**
  1. The viewer's app listens for mDNS announcements from other peers.
  2. Each active broadcaster on the network periodically announces its presence (name, address, port).
  3. The viewer's app maintains and displays a live list of currently active broadcasters.
- **Postconditions:** The viewer sees an up-to-date list of broadcasters available to watch.
- **Exceptions:** If no broadcasters are active, the list is empty and the UI communicates this clearly.

## UC-02 — Start Broadcasting

- **Actor:** Broadcaster
- **Preconditions:** The user has granted the OS-level screen-recording permission if required by the platform.
- **Main flow:**
  1. The user selects a capture source (full desktop or a specific window).
  2. The user chooses a quality preset (FR-19): 720p or 1080p at 30 or 60 fps, or Internet / VPN (720p at 24 fps).
  3. The user chooses whether to share audio (UC-07); audio is off unless they turn it on.
  4. The user starts the broadcast.
  5. The app begins capturing, encoding (H.265 on the graphics card, or H.264 on the CPU when there is no hardware H.265 encoder), and announcing itself via mDNS.
  6. The app starts accepting incoming viewer connections.
- **Postconditions:** The peer is listed as an active broadcaster and can serve viewers.
- **Exceptions:**
  - If screen-recording permission is denied, the app shows an error and does not start broadcasting.
  - If the graphics card's H.265 encoder fails during the broadcast, the app switches to H.264 for the rest of it; viewers follow on their own.

## UC-03 — View Broadcaster Stream

- **Actor:** Viewer
- **Preconditions:** UC-01 has produced at least one available broadcaster; the viewer has no other active viewing session.
- **Main flow:**
  1. The viewer selects a broadcaster from the list.
  2. The app opens a direct P2P connection to that broadcaster.
  3. The broadcaster tells the viewer whether this broadcast includes audio, then starts streaming encoded video (and audio, if shared) to this viewer.
  4. The viewer's app decodes and renders frames as they arrive (each frame says whether it is H.265 or H.264), and plays the audio in sync with the video at the viewer's chosen volume (UC-08).
  5. The UI shows a "Streaming" status, and whether the broadcaster is sharing audio.
- **Postconditions:** The viewer is watching (and, if shared, hearing) exactly one broadcaster's screen.
- **Exceptions:**
  - If the connection cannot be established (timeout, broadcaster gone), the UI shows an error and returns to the broadcaster list.
  - If the viewer has no usable audio output device, or the audio can't be decoded, the video keeps playing and the UI says audio is unavailable.

```mermaid
sequenceDiagram
    actor V as Viewer
    participant D as Discovery (mDNS)
    participant B as Broadcaster

    B->>D: Announce presence
    V->>D: Query active broadcasters
    D-->>V: List [Broadcaster B, ...]
    V->>B: Connect (select B)
    B-->>V: Accept connection (audio shared: yes/no)
    par Video stream
        loop While streaming
            B->>V: Encoded video frame
            V->>V: Decode + render frame
        end
    and Audio stream (only if shared)
        loop While streaming
            B->>V: Encoded audio packet
            V->>V: Decode + play in sync with video, at the viewer's volume
        end
    end
```

## UC-04 — Switch Viewed Broadcaster

- **Actor:** Viewer
- **Preconditions:** The viewer currently has an active viewing session (UC-03) with Broadcaster A.
- **Main flow:**
  1. The viewer selects a different broadcaster, B, from the list.
  2. The app closes the connection to Broadcaster A.
  3. The app opens a new connection to Broadcaster B (UC-03 main flow, steps 2-5), at the volume the viewer last used for B (UC-08).
- **Postconditions:** The viewer now watches Broadcaster B exclusively; Broadcaster A no longer sends frames to this viewer.
- **Business rule:** A viewer never holds more than one active viewing connection (enforces FR-06).

```mermaid
sequenceDiagram
    actor V as Viewer
    participant A as Broadcaster A
    participant B as Broadcaster B

    Note over V,A: Viewer is currently streaming from A
    V->>A: Disconnect
    A-->>V: Connection closed (ack)
    V->>B: Connect
    B-->>V: Accept connection
    loop While streaming
        B->>V: Encoded video frame
    end
```

## UC-05 — Stop Broadcasting

- **Actor:** Broadcaster
- **Preconditions:** The broadcaster has an active broadcast (UC-02).
- **Main flow:**
  1. The user stops the broadcast, in the window or from the tray menu (UC-12).
  2. The app stops capture/encoding and withdraws its mDNS announcement.
  3. The app closes all active viewer connections, sending a termination notice to each.
- **Postconditions:** The peer no longer appears in any viewer's broadcaster list; all its former viewers are notified (triggers UC-06 for each viewer).

## UC-06 — Handle Broadcaster Disconnection

- **Actor:** Viewer (system-triggered)
- **Preconditions:** The viewer has an active viewing session with a broadcaster that stops or becomes unreachable (UC-05, crash, or network loss).
- **Main flow:**
  1. The viewer's app detects the disconnection (explicit termination notice, or a stream/heartbeat timeout).
  2. The app tears down the local decode/render pipeline.
  3. The UI shows a "Disconnected" status and returns the viewer to the broadcaster list (UC-01).
- **Alternate flow — in the tray:** if the window is closed (UC-12, UC-13), a Windows notification says that the stream ended and why.
- **Postconditions:** The viewer is not left in a stuck or ambiguous state after losing a stream.

### Viewer connection state (applies to UC-03, UC-04, UC-06)

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Connecting: select broadcaster (UC-03/UC-04)
    Connecting --> Streaming: connection accepted
    Connecting --> Idle: timeout / error
    Streaming --> Idle: user switches broadcaster (UC-04)
    Streaming --> Disconnected: broadcaster stops / unreachable (UC-06)
    Disconnected --> Idle: acknowledge, return to list
```

## UC-07 — Broadcast With or Without Audio

- **Actor:** Broadcaster
- **Preconditions:** The broadcaster is about to start a broadcast (UC-02) and has selected a capture source.
- **Main flow:**
  1. The broadcaster turns "Share audio" on. It is off by default; the choice is remembered for the next broadcast.
  2. The app states exactly what will be captured for the selected source:
     - a **window**: only the sound of that window's application (and its child processes);
     - a **full desktop**: all sound playing on the computer, except Peeroxide's own playback and the applications the broadcaster mutes;
     - the microphone is **never** captured.
  3. For a full desktop, the app lists the applications playing sound. The broadcaster ticks the ones viewers shouldn't hear (FR-20); voice and video chat applications start ticked, and the choices are remembered per application.
  4. The broadcaster starts the broadcast (UC-02).
  5. When the first viewer connects, the app starts capturing and encoding audio alongside the video. Like video, audio capture pauses whenever nobody is watching.
- **Alternate flow — change what's muted while live:** during a full-desktop broadcast with audio, the broadcaster ticks or unticks an application. Within about a second, viewers stop or start hearing it; nothing else about the broadcast changes.
- **Alternate flow — broadcast without audio:** The broadcaster leaves "Share audio" off. Only video is sent, and viewers are told the broadcaster isn't sharing audio.
- **Postconditions:** Every viewer of this broadcast receives the audio of the selected source, or none if audio is off.
- **Exceptions:** If audio capture is unavailable (unsupported OS version, no audio service), the broadcast starts video-only and the app tells the broadcaster why. An audio failure during the broadcast never stops the video.
- **Business rules:**
  - Turning audio on or off is fixed for the whole broadcast. To change it, the broadcaster stops (UC-05) and starts again. Which applications are muted can change at any time.
  - While any application is muted, the operating system's own notification sounds aren't shared.

```mermaid
flowchart TD
    S["Select capture source"] --> Q{"Share audio?"}
    Q -- "Off (default)" --> VO["Broadcast video only<br/>viewers see 'no audio'"]
    Q -- On --> K{"Source kind"}
    K -- Window --> W["Capture only that app's sound"]
    K -- "Full desktop" --> D["Capture all sound<br/>except Peeroxide<br/>and muted apps"]
    W --> C{"Audio capture<br/>available?"}
    D --> C
    C -- Yes --> AV["Broadcast video + audio"]
    C -- No --> VO2["Broadcast video only<br/>and tell the broadcaster why"]
```

## UC-08 — Adjust Stream Volume

- **Actor:** Viewer
- **Preconditions:** The viewer is watching a broadcaster (UC-03).
- **Main flow:**
  1. The viewer moves the volume slider (0–100%, or more with UC-16) or toggles mute.
  2. The change applies immediately to what this viewer hears.
  3. The volume is remembered for this broadcaster, by ID. Mute is remembered for all of them.
- **Alternate flow — from the tray (UC-12):** the viewer picks a level (100, 75, 50, 25 or 10%, and some above 100% with UC-16) or Mute in the tray menu's Volume entry. It is the same setting.
- **Alternate flow — someone new:** a broadcaster watched for the first time starts at the last volume used, but never above 100%.
- **Postconditions:** The stream plays at the chosen volume. Nothing changes for the broadcaster or for other viewers.
- **Exceptions:**
  - If the broadcaster isn't sharing audio (UC-07 alternate flow), the volume controls are replaced by a "The broadcaster isn't sharing audio" note.
  - If the viewer has no audio output device, the UI says so; the video keeps playing.

## UC-09 — Update on Start

- **Actor:** Any user (system-triggered every time the app opens), with the Update Service.
- **Preconditions:** The app was started from a writable folder. Updates are enabled: this is a release build, not started with `--no-update`, and not the first start right after an update.
- **Main flow:**
  1. Before anything else (no discovery, broadcast or viewing yet), the app shows "Checking for updates…" and asks the Update Service for its releases.
  2. The newest release that is strictly newer than the running version and has a signed package for this platform is chosen.
  3. The app downloads the package and its signature, showing progress.
  4. It verifies the signature with the release public key built into the app. The signature must also name exactly this package, so an older signed package can't be passed off as the new one.
  5. It replaces its own executable, in the same folder, with the new version.
  6. It restarts itself with the same options, and the new version shows "Updated to X".
- **Alternate flow — up to date:** No newer release exists; the app opens normally.
- **Alternate flow — skip:** The user clicks **Skip** while checking or downloading; the app opens on the current version and tries again next time.
- **Postconditions:** The user runs the newest verified version, or the same version as before. Never anything else.
- **Exceptions (the app always opens on the current version):**
  - offline, GitHub unreachable or rate-limited: startup continues after at most about 5 seconds;
  - the signature is missing or invalid, or the package is malformed: nothing is installed, the failure is logged, and a note says the update failed;
  - the folder isn't writable (e.g. Program Files): a note says a new version is available, with a link to download it;
  - another instance is already updating: this one opens without updating.
- **Business rule:** Updates are never downgrades and never unverified. The first version that contains the updater has to be installed by hand once.

```mermaid
stateDiagram-v2
    [*] --> Checking: app starts
    Checking --> Open: up to date / offline / error / Skip
    Checking --> Downloading: newer signed release found
    Downloading --> Open: Skip / download failed
    Downloading --> Verifying: done
    Verifying --> Open: bad signature (note)
    Verifying --> Installing: signature valid
    Installing --> Open: folder not writable (note + link)
    Installing --> Restarting: executable replaced
    Restarting --> [*]: new version starts ("Updated to X")
    Open --> [*]
```

## UC-10 — Watch in Fullscreen

- **Actor:** Viewer
- **Preconditions:** The viewer is watching a broadcaster (UC-03).
- **Main flow:**
  1. The viewer presses F11, double-clicks the video, or clicks "Fullscreen".
  2. The stream fills the screen on its own: no side panel, no statistics.
  3. When the viewer moves the mouse, a bar shows the broadcaster's name, the volume controls (UC-08) and an exit button. After about 2 seconds without movement it hides again, with the cursor. It also shows for the first 3 seconds, so a viewer who pressed F11 sees how to leave.
  4. The viewer presses Esc or F11, double-clicks the video, or clicks the exit button, and the normal window returns.
- **Postconditions:** The stream plays throughout. Entering or leaving fullscreen changes nothing for the broadcaster or for the session.
- **Exceptions:**
  - If the stream ends while in fullscreen (UC-06), the app leaves fullscreen by itself, so the viewer sees why.
  - A viewer who is also broadcasting keeps broadcasting; the broadcast controls are just out of sight until they leave fullscreen.

## UC-11 — Watch in the Mini Player

- **Actor:** Viewer
- **Preconditions:** The viewer is watching a broadcaster (UC-03).
- **Main flow:**
  1. The viewer minimizes Peeroxide, or clicks "Mini player".
  2. The stream keeps playing in a small window that stays on top of the others: in the bottom-right corner the first time, and where the viewer left it afterwards. Sound keeps playing as before.
  3. The viewer may drag it elsewhere or resize it. Moving the mouse over it shows the broadcaster's name, mute (UC-08), "back to Peeroxide" and "stop watching".
  4. The viewer double-clicks the video, clicks "back to Peeroxide", or restores Peeroxide from the taskbar. The mini player closes and the main window shows the stream again.
- **Alternate flow — close to the tray:** the viewer closes Peeroxide's taskbar button instead of restoring it. The mini player closes and only the sound goes on (UC-13).
- **Alternate flow — stop from the mini player:** the viewer clicks "stop watching" (or closes the mini player with Alt+F4). The session ends (like "Stop watching" in UC-03) and Peeroxide stays minimized.
- **Postconditions:** The stream plays throughout; nothing changes for the broadcaster. The mini player's position and size are remembered.
- **Exceptions:**
  - If the stream ends while the mini player is up (UC-06), it closes and Peeroxide flashes in the taskbar, so the viewer can see why.
  - Where the system doesn't report minimized windows (Linux with Wayland), the mini player doesn't appear.

```mermaid
flowchart TD
    W["Watching (UC-03)"] -- "Minimize or 'Mini player'" --> M["Mini player on top<br/>(corner, or where it was left)"]
    M -- "Double-click or 'back to Peeroxide'<br/>or restore from the taskbar" --> W
    M -- "'Stop watching' or Alt+F4" --> I["Not watching<br/>(Peeroxide stays minimized)"]
    M -- "Stream ends (UC-06)" --> E["Mini player closes<br/>Peeroxide flashes in the taskbar"]
```

## UC-12 — Keep Peeroxide in the Tray

- **Actor:** Any user (Windows).
- **Preconditions:** The main window is open and the tray is on (Settings → "Keep running in the tray when closed", on by default).
- **Main flow:**
  1. The user closes the main window (✕ or Alt+F4).
  2. The window and its taskbar button disappear. Peeroxide keeps running, with its icon in the notification area; a broadcast or a watched stream goes on.
  3. If the user is broadcasting, a Windows notification says that the screen is still being shared, and the icon carries a red dot (AC-15).
  4. The user clicks the icon, picks "Open Peeroxide" in its menu, or starts Peeroxide again (FR-24). The same window returns.
- **Alternate flow — tray menu:** the user right-clicks the icon. Besides "Open Peeroxide" and "Quit Peeroxide", the menu shows only what applies:
  - while broadcasting: what is shared and the number of viewers, the "Mute apps" checklist (when a monitor's audio is shared, UC-07), and "Stop broadcasting" (UC-05);
  - while watching: who, the volume (when they share audio, UC-08), and "Stop watching".
- **Alternate flow — quit:** the user picks "Quit Peeroxide". Broadcasts and sessions end as in UC-05, and the application exits.
- **Alternate flow — tray off:** closing the window ends the application, and there is no icon.
- **Postconditions:** Whatever was running still is, unless the user stopped it or quit.
- **Exceptions:**
  - If the tray icon doesn't exist (Windows refused it), closing ends the application, so it is never left running out of reach (NFR-17).
  - If Windows' taskbar restarts, the icon returns by itself.
  - If the broadcast ends by itself while the window is closed (the shared window was closed, capture failed), a notification says why.
- **Business rule:** Minimizing is not closing: the application stays in the taskbar, with the mini player while watching (UC-11).

```mermaid
stateDiagram-v2
    [*] --> Open: app starts
    Open --> Minimized: minimize
    Minimized --> Open: restore
    Open --> Tray: close (tray on)
    Minimized --> Tray: close from the taskbar (tray on)
    Tray --> Open: icon, "Open Peeroxide", or starting it again
    Open --> [*]: close (tray off, or no icon)
    Tray --> [*]: "Quit Peeroxide"
    Open --> [*]: "Quit Peeroxide"
```

## UC-13 — Listen in the Background

- **Actor:** Viewer (Windows).
- **Preconditions:** The viewer is watching a broadcaster (UC-03) and the tray is on (UC-12).
- **Main flow:**
  1. The viewer closes the main window.
  2. The sound keeps playing. No mini player appears, and the video isn't decoded any more (NFR-16).
  3. From the tray menu, the viewer changes the volume, mutes, or stops watching.
  4. The viewer opens Peeroxide again, and the current picture appears within a moment.
- **Postconditions:** The session never stopped; the broadcaster still counts this viewer.
- **Exceptions:**
  - If the broadcaster isn't sharing audio, the session goes on in silence, and the menu has no volume entry.
  - If the stream ends, a notification says so (UC-06), and the reason is still in the window when it is opened.

## UC-14 — See What Changed

- **Actor:** Any user.
- **Preconditions:** None.
- **Main flow:**
  1. Peeroxide opens in a version newer than the one used before, usually right after updating itself (UC-09).
  2. A window over the main one lists what changed since that version, including versions that were skipped.
  3. The user closes it. It doesn't open by itself again for this version.
- **Alternate flow — look it up later:** the user clicks "What's new", next to the version number at the bottom of the left column. Every version is listed, newest first.
- **Alternate flow — first install:** nothing opens by itself: nothing is new to someone who just arrived.
- **Postconditions:** The version is remembered as seen.
- **Exceptions:**
  - Updating from 0.6.4 or older, which didn't remember it: only the current version's changes are shown.
  - An older version put back by hand shows nothing.
- **Business rule:** It never stops or delays a broadcast or a stream, and needs no network.

## UC-15 — Update Without Reopening

- **Actor:** Any user, with the Update Service.
- **Preconditions:** Peeroxide is running, and updates are enabled (as in UC-09).
- **Main flow:**
  1. Every 12 hours, Peeroxide asks the Update Service for its releases. Nothing shows while there is no newer version.
  2. A newer version exists: an "Update to X" button appears in the left column, and in the tray menu.
  3. The user clicks it. The package is downloaded, verified and installed as in UC-09, with the progress on the button. A broadcast or a stream goes on meanwhile.
  4. Nothing is running: Peeroxide restarts in the new version.
- **Alternate flow — busy:** the user is broadcasting or watching when the update is ready. The button says "Restart to update", and Peeroxide only restarts when it is clicked, even if the session ends before.
- **Alternate flow — not now:** the user ignores the button. The version is installed at the next start (UC-09).
- **Postconditions:** One copy runs, in the new version and with the same options. A broadcast or stream asked for on the command line isn't started again.
- **Exceptions:**
  - The check fails: nothing shows, and it is repeated an hour later.
  - The check at start was skipped or failed: it is repeated a minute later.
  - The download, verification or installation fails: a note says so, the button comes back, and the current version goes on working.
  - The folder isn't writable: the note links to the download page.
- **Business rule:** Never downloads without a click, and never restarts by itself in the middle of a session.

```mermaid
stateDiagram-v2
    [*] --> Nothing: app running
    Nothing --> Available: check finds a newer version
    Available --> Working: click
    Working --> Available: failed (note)
    Working --> Restarting: installed, nothing running
    Working --> Ready: installed, broadcasting or watching
    Ready --> Restarting: click
    Restarting --> [*]: new version opens
```

## UC-16 — Boost a Quiet Stream

- **Actor:** Viewer
- **Preconditions:** The viewer is watching a broadcaster who shares audio (UC-03), and the boost is on (Settings → "Allow volume above 100%", on by default).
- **Main flow:**
  1. The broadcaster is too quiet at 100%. The viewer moves the slider further, up to their limit (150% unless changed), or types a number.
  2. The stream gets louder at once. Its loudest moments are turned down instead of distorting (NFR-18).
  3. The volume is remembered for this broadcaster only.
- **Alternate flow — from the tray (UC-12):** the Volume entry also lists levels above 100%, up to the limit.
- **Alternate flow — another limit:** in Settings, or with `max_volume` in `settings.toml`, the viewer sets any limit from 100% up. A volume above a lowered limit is held at the limit right away.
- **Alternate flow — turn it off:** the viewer unticks the setting (`volume_boost = false`). Everything plays at 100% at most. The saved volumes stay, and count again if the boost is turned back on.
- **Postconditions:** Nothing changes for the broadcaster, who isn't told, or for other viewers.
- **Exceptions:**
  - The volume is very high: everything plays near full scale, and background noise becomes audible.
  - A volume or limit in the files is damaged: it is ignored, and the default is used.
- **Business rule:** Only the viewer raises the volume, and only for the person they raised it for (AC-18).
