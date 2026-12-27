# Abuse Cases (STRIDE)

This document analyzes threats against Peeroxide using the **STRIDE** framework: Spoofing, Tampering, Repudiation, Information Disclosure, Denial of Service, and Elevation of Privilege. Because the application has no central server, most threats originate from other peers or devices on the same LAN.

```mermaid
flowchart LR
    S["Spoofing"] --> AC01["AC-01 Rogue Broadcaster<br/>Impersonation"]
    S --> AC02["AC-02 Viewer<br/>Impersonation"]
    S --> AC16["AC-16 Misleading Names<br/>in the Tray"]
    S --> AC17["AC-17 Local Tray<br/>Message Abuse"]

    T["Tampering"] --> AC03["AC-03 Stream<br/>Injection / Modification"]
    T --> AC12["AC-12 Malicious<br/>Update"]

    R["Repudiation"] --> AC04["AC-04 Denial of<br/>Broadcast Activity"]

    I["Information<br/>Disclosure"] --> AC05["AC-05 Passive<br/>Eavesdropping"]
    I --> AC06["AC-06 Broadcaster<br/>List Enumeration"]
    I --> AC11["AC-11 Unintended<br/>Audio Disclosure"]
    I --> AC13["AC-13 Update Check<br/>Exposure"]
    I --> AC15["AC-15 Unnoticed<br/>Broadcast"]

    D["Denial of<br/>Service"] --> AC07["AC-07 UDP Flood on<br/>Stream Port"]
    D --> AC08["AC-08 Fake mDNS<br/>Announcement Flood"]
    D --> AC14["AC-14 Lookup<br/>Reflection"]

    E["Elevation of<br/>Privilege"] --> AC09["AC-09 Malformed Stream<br/>Decoder Exploit"]
    E --> AC10["AC-10 Capture<br/>Permission Abuse"]
```

## Threat Catalog

| ID | STRIDE | Abuse Case | Description | Affected Asset / Requirement | Suggested Mitigation |
|----|--------|------------|--------------|-------------------------------|------------------------|
| AC-01 | Spoofing | Rogue Broadcaster Impersonation | An attacker on the LAN announces a fake broadcaster via mDNS using a legitimate-looking name (or the same name as a real peer), tricking viewers into connecting to it and watching attacker-controlled content instead of the intended one. | FR-05 (Broadcaster Listing), FR-06 (Single-Stream Viewing) | Show a stable per-peer identity (e.g., a fingerprint derived from a long-lived key pair) alongside the display name; warn the user when a name reappears with a different fingerprint (TOFU trust model). |
| AC-02 | Spoofing | Viewer Impersonation | An attacker impersonates an authorized viewer's network identity to receive a stream not intended for them, relevant if access control is added later (e.g., "only these peers may view"). | FR-09 (Concurrent Viewers per Broadcaster) | Per-connection authentication (signed connection request) instead of trusting source IP alone. |
| AC-03 | Tampering | Stream Injection / Modification | Video travels as UDP packets; an on-path attacker (e.g., via ARP spoofing on the LAN) can intercept and modify encoded frames in transit, causing corrupted or misleading content to be rendered on the viewer's screen. | FR-10 (Stream Rendering), NFR-10 (Transport Confidentiality) | Authenticate and integrity-protect the wire format (e.g., AEAD cipher such as ChaCha20-Poly1305) so tampered packets are detected and dropped. |
| AC-04 | Repudiation | Denial of Broadcast Activity | With no logging, a user who broadcasts inappropriate or unauthorized content on a shared network can deny having done so, and there is no way to attribute a given stream to a specific peer after the fact. | Accountability / incident response | Keep local session logs (start/stop timestamps, peer identity) on both broadcaster and viewer sides; do not require a central server for this. |
| AC-05 | Information Disclosure | Passive Eavesdropping | Any device with access to the LAN (a compromised host, a poorly isolated Wi-Fi network) can passively capture unencrypted UDP traffic and reconstruct a broadcaster's video stream, exposing on-screen content to unintended parties. | NFR-10 (Transport Confidentiality) | Encrypt the video/control channel end-to-end (e.g., a Noise protocol handshake establishing a session key, then a symmetric stream cipher for frames). |
| AC-06 | Information Disclosure | Broadcaster List Enumeration | A passive listener can enumerate all active broadcasters via mDNS traffic alone, learning who on the network is currently sharing their screen — itself a disclosure of presence/activity, even without watching any content. | FR-01 (Peer Discovery) | Allow a "discoverable" toggle so a peer can broadcast without announcing itself network-wide, accepting only connections from explicitly known peers. |
| AC-07 | Denial of Service | UDP Flood on Stream Port | An attacker floods the UDP port used for video streaming (broadcaster or viewer side) with garbage packets, exhausting bandwidth or CPU and disrupting legitimate streaming. | NFR-01 (Latency), NFR-04 (Packet Loss Tolerance) | Validate and cheaply discard malformed packets before attempting any decode; apply per-source rate limiting. For audio: check every audio packet's declared length against a small fixed limit before allocating, and cap the number of streams a peer may open on a connection. |
| AC-08 | Denial of Service | Fake mDNS Announcement Flood | An attacker floods the network with a large number of fake broadcaster announcements, overwhelming the viewer's peer list UI and potentially causing resource exhaustion if the app probes/connects to each one. Lookup answers (AC-14) are a second source of the same entries. | FR-05 (Broadcaster Listing), NFR-09 (Responsive UI) | Cap the number of tracked peers, deduplicate/validate announcements, and back off on sources that repeatedly send invalid entries. Lookup answers are validated like announcements, only accepted from an address that was asked, and capped at the same number of peers. |
| AC-09 | Elevation of Privilege | Malformed Stream Decoder Exploit | An attacker who is or has hijacked a broadcaster role sends a deliberately malformed encoded video or audio stream crafted to exploit a memory-safety bug in the decoder (e.g., a native H.264/H.265 or Opus decoding library), aiming for remote code execution on the viewer's machine. | FR-10 (Stream Rendering), FR-14 (Audio Sharing) | Prefer well-audited/memory-safe decoder bindings, isolate the decode step (separate process or sandbox), keep decoding libraries patched, and fuzz-test the decode path. Video is decoded in-process by C and C++ libraries for now (OpenH264 for H.264, libde265 for H.265), which is why sandboxing and fuzzing matter; libde265 resets after an error, and garbage input is tested. For audio, use a pure-Rust Opus decoder (no C code; its few `unsafe` blocks are bounds-check elision and SIMD) on its own thread with panics caught, so a malformed packet can at worst silence the audio, never the video. |
| AC-10 | Elevation of Privilege | Capture Permission Abuse | On platforms that require explicit screen-recording permission (notably macOS), a compromised or maliciously modified build of the app could capture more than the user selected (e.g., the whole desktop when only a window was chosen, or all system sound when only one application's window was shared) if source selection is not strictly enforced at the OS API boundary. | FR-03 (Capture Source Selection), FR-14 (Audio Sharing) | Strictly enforce the user-selected capture source through the OS capture API itself (not by post-cropping a full-desktop capture, or filtering a full system-sound capture), and clearly surface what is being captured in the UI at all times. For a shared window, capture only that application's audio through the OS per-process audio capture API; never capture the microphone. |
| AC-11 | Information Disclosure | Unintended Audio Disclosure | Sharing a full desktop's sound also sends whatever else plays on the computer: the other side of a voice or video call, notification sounds, media in another app. A broadcaster who only meant to share a game or a video can leak private conversations to every viewer on the network. | FR-14 (Audio Sharing), FR-15 (Broadcast Without Audio) | Make audio opt-in (off by default) and chosen explicitly before each broadcast; state exactly what will be captured for the selected source ("only this app" vs. "all sound except Peeroxide"); prefer sharing a single window, whose audio is limited to that application; never capture the microphone; capture nothing while no one is watching; exclude Peeroxide's own playback so a peer that is also watching never re-broadcasts another stream; let the broadcaster leave any application out of a full desktop's sound, live, with voice and video chat applications left out by default (FR-20). Viewer access controls (roadmap 0.7, AC-02) apply to audio as well. |
| AC-12 | Tampering / Elevation of Privilege | Malicious Update | The app installs new versions of itself automatically, so whoever can make it accept a fake update runs code on every tester's computer. Routes: a hijacked GitHub account or replaced release file, a man-in-the-middle on the download (e.g. a hostile Wi-Fi network, or HTTPS interception), a genuine but *older* signed package passed off as the new one (replay/downgrade), or a crafted archive that writes outside the app folder. | FR-17 (Automatic Updates), FR-26 (Update While Running), NFR-15 (Update Authenticity) | Sign every release package with a minisign (Ed25519) key that never leaves the maintainer's machine; ship the public key inside the app and refuse anything without a valid signature, so even a compromised GitHub account can't push code. Make the signed comment name the exact package file, and only accept strictly newer versions, which blocks replays and downgrades. Download over HTTPS with certificate validation; cap response and download sizes; verify before extracting anything; extract only the one expected executable, never paths outside the folder. Log every update and failed verification (AC-04). The update button (FR-26) goes through exactly the same checks, and installs nothing without a click. |
| AC-13 | Information Disclosure | Update Check Exposure | Each start, and every 12 hours while running, contacts GitHub, which learns the user's IP address, that they run Peeroxide, and its version (User-Agent). On a VPN like Radmin this is the user's real internet address, not the VPN one. | FR-17 (Automatic Updates), FR-26 (Update While Running) | Send nothing else (no identity, name, peers or settings); one request per start and one every 12 hours; allow turning both off with `--no-update`. Document the check in the README. |
| AC-14 | Denial of Service / Information Disclosure | Lookup Reflection | While broadcasting, a peer answers anyone who asks on UDP 47123 (so that viewers on a tailnet or a VPN without multicast can find it). An attacker could forge a victim's address on many questions to have broadcasters flood the victim, or ask to learn the broadcaster's name, ID and video port, like an mDNS listener (AC-06). | FR-01 (Peer Discovery) | Pad every question to 160 bytes and keep answers shorter, so there is no amplification; answer only while broadcasting; keep no state per asker. The answer holds nothing that the broadcast port and mDNS don't already reveal, and watching still verifies the ID. Viewers' questions carry nothing about them. |
| AC-15 | Information Disclosure | Unnoticed Broadcast | Closing the window used to end a broadcast. With the tray (FR-22) it goes on, so a broadcaster who closes Peeroxide believing they stopped keeps showing their screen, and possibly their sound, to everyone watching. | FR-22 (System Tray), FR-04 (Stop Broadcast) | Say so with a Windows notification every time the window is closed during a broadcast; mark the tray icon with a red dot for as long as the broadcast lasts, and name it with the number of viewers in its tooltip; keep "Stop broadcasting" one click away in the tray menu. Capture still pauses while nobody watches. Let the user turn the tray off. |
| AC-16 | Spoofing | Misleading Names in the Tray | A broadcaster picks their own name, and the tray shows it in a menu and in Windows notifications, outside Peeroxide's window. A crafted name could imitate a system message ("Windows Security: ..."), fake extra menu entries, or fill the screen. | FR-22 (System Tray) | Notifications always carry a fixed title and wording written by the application, with the name only inside a sentence. Strip control and text-direction characters, cut names to a short length, and escape what the menu would interpret (`&`). Names never become clickable entries. |
| AC-17 | Spoofing / Denial of Service | Local Tray Message Abuse | Another program running as the same user can send window messages to the tray's hidden window, or create a window that passes for a running Peeroxide so that new copies hand over to it and exit (FR-24). | FR-22 (System Tray), FR-24 (Single Running Copy) | Messages from outside can only *open* the window: menu choices are read from the menu call itself, never from a message, so no program can stop a broadcast, unmute an application or quit this way. A new copy only exits after the running one answers correctly within a short time; otherwise it opens normally. A program that already runs as the user could end Peeroxide anyway, so nothing beyond that is attempted. |

## Representative Attack Scenario (AC-01 + AC-03)

The sequence below illustrates a rogue peer that both impersonates a legitimate broadcaster and tampers with the stream — showing why spoofing and tampering mitigations are complementary.

```mermaid
sequenceDiagram
    actor V as Viewer
    participant D as Discovery (mDNS)
    participant M as Attacker (Rogue Peer)
    participant B as Real Broadcaster

    B->>D: Announce "Alice's Desktop"
    M->>D: Announce "Alice's Desktop" (spoofed name)
    D-->>V: List shows two entries with the same name
    V->>M: Connect (unknowingly picks the rogue entry)
    M-->>V: Accept connection
    M->>V: Attacker-controlled / tampered video frames
    Note over V: Without identity verification (AC-01)<br/>and integrity checks (AC-03),<br/>the viewer cannot detect the substitution.
```
