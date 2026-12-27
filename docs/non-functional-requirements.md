# Non-Functional Requirements

This document lists the non-functional requirements (NFR) for Peeroxide, grouped by quality attribute.

```mermaid
mindmap
  root((Non-Functional<br/>Requirements))
    Performance
      Latency
      Frame rate
      Resource efficiency
      Background efficiency
      Audio/video sync
    Reliability
      Packet loss tolerance
      Fault isolation
      Fail-open updates
      Always reachable
    Portability
      Single codebase
      Self-contained binaries
    Usability
      Zero-config discovery
      Responsive UI
    Security
      Transport confidentiality
      Peer authenticity
      Update authenticity
    Maintainability
      Modular architecture
```

## Performance

| ID | Requirement | Description |
|----|-------------|-------------|
| NFR-01 | Latency | End-to-end (capture-to-display) latency should stay under approximately 150 ms on a typical wired/Wi-Fi LAN. This applies to audio (capture-to-playback) as well as video. |
| NFR-02 | Frame Rate | The system should sustain at least 30 FPS at 1080p on typical consumer hardware from the last ~5 years, and 60 FPS at 1080p when the broadcaster has a hardware video encoder. |
| NFR-03 | Resource Efficiency | The application should use hardware-accelerated encode/decode (e.g., NVENC, Quick Sync, VideoToolbox, VAAPI) when available, to minimize CPU load during capture, encoding, and decoding. |
| NFR-13 | Audio/Video Synchronization | When audio is shared, it should play within about 45 ms before to 125 ms after the matching video (the detectability thresholds of ITU-R BT.1359). Sync is achieved by delaying audio, never by delaying video. |
| NFR-18 | Clean Boost | Volume above 100% (FR-27) shall never send a sample beyond the output's full scale: peaks are turned down smoothly instead of being cut off. It adds no delay (NFR-13), and up to 100% the sound is exactly what it would be without it. The audio callback stays free of locks and allocation. |
| NFR-16 | Background Efficiency | In the tray with nothing running, the application should use practically no CPU. While it only plays a stream's audio in the background, it should not decode the video. |

## Reliability

| ID | Requirement | Description |
|----|-------------|-------------|
| NFR-04 | Packet Loss Tolerance | The video pipeline should degrade gracefully (minor visual artifacts, momentary freeze) rather than crash or hang when UDP packet loss occurs. |
| NFR-05 | Fault Isolation | A failure or crash in one broadcaster/viewer session should not affect other unrelated sessions running on the same peer. |
| NFR-14 | Fail-Open Updates | Checking for and installing updates must never keep the user from the installed version: when offline or on any error, startup continues within about 5 seconds, and a failed update leaves the current version intact and working. A check while running (FR-26) that fails stays silent and is repeated an hour later, and a session in progress is never interrupted to restart. |
| NFR-17 | Always Reachable | The main window is only hidden while a working tray icon exists to bring it back. If the taskbar restarts, the icon returns by itself. If the icon can't be created, closing the window ends the application, as it does without the tray. |

## Portability

| ID | Requirement | Description |
|----|-------------|-------------|
| NFR-06 | Cross-Platform Codebase | The application shall be built from a single Rust codebase that compiles and runs natively on Windows (10 and 11), macOS, and Linux (both X11 and Wayland sessions). |
| NFR-07 | Minimal Runtime Dependencies | The application should be distributable as a self-contained binary per platform, avoiding mandatory external runtime installs (e.g., no separately installed system-wide FFmpeg requirement). |

## Usability

| ID | Requirement | Description |
|----|-------------|-------------|
| NFR-08 | Zero-Configuration Discovery | Users should be able to find and connect to peers without manually entering IP addresses or ports. |
| NFR-09 | Responsive UI | The GUI shall remain responsive (non-blocking) while capturing, encoding, decoding, streaming, or discovering peers. |

## Security

| ID | Requirement | Description |
|----|-------------|-------------|
| NFR-10 | Transport Confidentiality | Video and control traffic should be protected against passive eavesdropping by other devices on the LAN (see `abuse-cases.md`, Information Disclosure). |
| NFR-11 | Peer Authenticity | The system should provide a way for a viewer to verify that a broadcaster's advertised identity has not been spoofed (see `abuse-cases.md`, Spoofing). |
| NFR-15 | Update Authenticity | The application shall only install updates that carry a valid signature from the project's release key (kept offline, never in the repository or on GitHub) and that are strictly newer than the running version (see `abuse-cases.md`, AC-12). |

## Maintainability

| ID | Requirement | Description |
|----|-------------|-------------|
| NFR-12 | Modular Architecture | Capture, encoding, networking, discovery, and GUI concerns shall be separated into independent modules/crates to ease independent testing and evolution (e.g., swapping the GUI framework or codec later without touching networking code). |

## Status Notes

- NFR-02 and NFR-03: on Windows, the broadcaster encodes H.265 on the graphics card through Media Foundation (the encoders the NVIDIA, AMD and Intel drivers provide), which sustains 1080p at 60 FPS (5.8 ms per frame on a Radeon RX 6600, worst case). Without such an encoder, and on macOS and Linux for now, it encodes H.264 on the CPU, which sustains 1080p at 30 FPS but not always at 60. Decoding is done on the CPU for both codecs.
- NFR-07: the H.265 decoder (libde265) and the H.264 codec (OpenH264) are compiled into the executable; nothing has to be installed separately. The hardware encoders come with the graphics driver.
