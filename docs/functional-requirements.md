# Functional Requirements

This document lists the functional requirements (FR) for Peeroxide: a cross-platform (Windows/macOS/Linux) Rust application that lets multiple peers on the same local network broadcast their screen simultaneously, while each viewer watches only one broadcaster's stream at a time. No central server is involved; peers discover and connect to each other directly.

Audio is optional: a broadcaster may share the audio of the captured source alongside the video (FR-14 to FR-16).

## System Context

```mermaid
flowchart TB
    subgraph LAN["Local Network"]
        D["Discovery Service (mDNS)"]
        B1["Broadcaster A"]
        B2["Broadcaster B"]
        B3["Broadcaster N"]
        V1["Viewer 1"]
        V2["Viewer 2"]
    end

    B1 -- announces --> D
    B2 -- announces --> D
    B3 -- announces --> D

    V1 -- queries --> D
    V2 -- queries --> D

    V1 == "views (only 1 at a time)" ==> B2
    V2 == "views (only 1 at a time)" ==> B2

    style V1 stroke-dasharray: 3 3
    style V2 stroke-dasharray: 3 3
```

Each broadcaster streams independently to whichever viewers are currently connected to it. A viewer holds at most one active viewing connection at any given time.

## Requirements

| ID | Requirement | Description | Priority |
|----|-------------|-------------|----------|
| FR-01 | Peer Discovery | The application shall automatically discover other instances of the application running on the same LAN segment, and on networks that don't carry multicast where it knows where to ask (saved contacts, the devices of a Tailscale or Headscale tailnet), without requiring the user to manually enter an IP address. | High |
| FR-02 | Start Broadcast | A user shall be able to start broadcasting their screen to the network. | High |
| FR-03 | Capture Source Selection | A broadcaster shall be able to choose whether to share the full desktop or a single application window as the video source. | Medium |
| FR-04 | Stop Broadcast | A broadcaster shall be able to stop broadcasting at any time, immediately terminating all active viewer sessions for that stream. | High |
| FR-05 | Broadcaster Listing | A viewer shall see an up-to-date list of all broadcasters currently active on the LAN. | High |
| FR-06 | Single-Stream Viewing | A viewer shall be able to view the video of only one broadcaster at a time. | High |
| FR-07 | Switch Broadcaster | A viewer shall be able to switch from the currently viewed broadcaster to a different one; switching closes the previous stream connection before opening the new one. | High |
| FR-08 | Concurrent Broadcasters | The network shall support multiple broadcasters transmitting independently and simultaneously, with no central coordinator. | High |
| FR-09 | Concurrent Viewers per Broadcaster | A single broadcaster shall be able to serve multiple viewers concurrently. | Medium |
| FR-10 | Stream Rendering | The viewer application shall decode and render the received video stream in the GUI in near real time. | High |
| FR-11 | Connection Status Feedback | The application shall display the current connection state for each stream (e.g., Connecting, Streaming, Disconnected, Error). | Medium |
| FR-12 | Broadcaster Disconnect Handling | If a broadcaster stops sharing or becomes unreachable, all of its viewers shall be notified and returned to the broadcaster list. | High |
| FR-13 | Cross-Platform Interoperability | A broadcaster running on one supported OS shall be viewable by a viewer running on any other supported OS (Windows, macOS, Linux). | High |
| FR-14 | Audio Sharing | A broadcaster shall be able to share the audio of the captured source alongside the video: only the shared application's sound for a window, or the computer's sound output (excluding Peeroxide's own playback) for a full desktop. The microphone is never captured. Viewers hear the audio in sync with the video. | Medium |
| FR-15 | Broadcast Without Audio | Sharing audio shall be optional and off by default. The broadcaster chooses before starting a broadcast, the choice is remembered, and viewers are told when a broadcast has no audio. | Medium |
| FR-16 | Viewer Volume Control | A viewer shall be able to change the playback volume of the stream (0–100%, or more with FR-27) and mute it. The setting only affects that viewer. The volume is remembered for each broadcaster, and mute for all of them. | Medium |
| FR-17 | Automatic Updates | Every time it starts, the application shall check for a newer released version and, if one exists, download, verify, install it and restart, with visible progress and an option to skip. Without a newer version, or on any failure, it opens normally on the current version. | High |
| FR-18 | Fullscreen Viewing | A viewer shall be able to show the watched stream alone, filling the screen, and leave that view at any time with the keyboard or the mouse. The volume controls stay reachable in fullscreen, and fullscreen ends when the stream ends. | Medium |
| FR-19 | Quality Presets | Before starting a broadcast, a broadcaster shall be able to choose its quality: 720p or 1080p, each at 30 or 60 frames per second, or a low-bandwidth preset for internet links (720p at 24 frames per second). The choice is remembered. | Medium |
| FR-20 | Mute Apps in Shared Audio | When sharing a full desktop's audio, a broadcaster shall be able to pick, from the applications playing sound, which ones viewers don't hear, without muting them for the broadcaster. Voice and video chat applications start muted. The choice can be changed during the broadcast and is remembered per application. | Medium |
| FR-21 | Mini Player | While watching, minimizing the application shall keep the stream playing in a small window that stays on top of other windows, can be moved and resized, and reopens where it was left. From it, the viewer can mute, return to the application, or stop watching. It closes when the stream ends or the application is restored. | Medium |
| FR-22 | System Tray | On Windows, closing the main window shall keep the application running in the notification area ("tray") instead of ending it. The tray icon opens the application, and its menu offers what applies at that moment: while broadcasting, the number of viewers, muting applications in the shared audio, and stopping the broadcast; while watching, the stream's volume and stopping it; and always, opening and quitting. The user can turn this off, and then closing the window ends the application. | Medium |
| FR-23 | Background Listening | Closing the main window while watching shall keep the stream's audio playing, without a mini player. Opening the application again shows the stream again. | Medium |
| FR-24 | Single Running Copy | Starting the application while it is already running with the same profile shall bring the running copy to the front instead of starting another one. | Medium |
| FR-25 | What's New | The first time a new version is opened, the application shall show what changed since the version used before. The changes in every version shall be available at any time from the main window. | Low |
| FR-26 | Update While Running | While running, the application shall check for a newer released version every 12 hours and, only if one exists, offer it with a button in the main window (and in the tray menu). Nothing is downloaded until the user asks for it. | Medium |
| FR-27 | Volume Boost | A viewer shall be able to raise the playback volume above 100%, up to a limit they choose. It is on by default with a limit of 150%; the limit can be changed, or the boost turned off, in Settings and in the settings file. | Medium |

## Traceability Notes

- FR-06 and FR-07 are the core simplification constraint of this app: the UI and network layer never need to composite or decode more than one incoming stream at a time on the viewer side.
- FR-08 and FR-09 mean the architecture must treat "broadcaster" and "viewer" as roles a peer can hold independently and simultaneously (a peer could, in principle, broadcast and view at the same time).
- FR-14 to FR-16: audio is an optional companion to the video, never a dependency. A broadcast or a viewing session must keep working video-only when audio is off, unsupported, or failing (see NFR-05).
- FR-17 matters because every release so far is incompatible with the previous one (FR-13 only holds between peers on the same version): automatic updates keep a group of peers on the same version. See UC-09, NFR-14, NFR-15 and AC-12.
- FR-13 holds across codecs: H.265 is only encoded where there is a hardware encoder (Windows, for now), but it is decoded on every platform, and a broadcaster without such an encoder sends H.264, which every platform decodes too.
- FR-19: 60 fps relies on the graphics card's H.265 encoder (NFR-02, NFR-03). Without one, a 60 fps preset uses H.264 on the CPU and may not reach 60 fps at 1080p; the UI says so.
- FR-20 answers the most common audio leak (AC-11): friends in a voice call with the broadcaster would otherwise hear themselves through the stream. It is Windows-only like FR-14's capture; while any application is muted, the operating system's own notification sounds aren't shared.
- FR-21 complements FR-18: fullscreen gives the stream the whole screen, the mini player keeps it in a corner while the viewer does something else. It relies on the operating system reporting a minimized window, which Wayland doesn't.
- FR-22 to FR-24 go together. Minimizing still leaves the application in the taskbar (with the mini player while watching); only closing sends it to the tray. Once closing no longer ends the application, people start it again to get it back, which is why FR-24 exists. A start that asks for something specific (`--broadcast`, `--watch`, `--connect`) still opens its own copy. All three are Windows-only for now; elsewhere, closing the window ends the application.
- FR-22 and AC-15: closing the window no longer stops a broadcast, so the application has to make it obvious that it is still sharing.
- FR-25 complements FR-17: updates install themselves, so without it people never learn what changed. The text ships inside the application (`CHANGELOG.md`), so it is signed with it (AC-12), works offline, and adds no network access (AC-13).
- FR-26 completes FR-17: with the tray (FR-22), Peeroxide can run for weeks without starting, so the check at start alone would leave people on old versions. It never interrupts: the restart waits for the user while they broadcast or watch. See UC-15.
- FR-27 extends FR-16 for broadcasters who are too quiet even at 100%. The limit is the viewer's own choice, with no upper bound; what keeps it safe is NFR-18 and the rules in AC-18, not a small number.
- Current status of FR-14: audio capture exists for Windows (10 2004+ and 11) only. macOS and Linux broadcasters can't share audio yet (planned for 0.8, see the roadmap), but viewers on any platform can play audio from a Windows broadcaster, which keeps FR-13 intact.
