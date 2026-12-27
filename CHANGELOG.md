# Changelog

What changed for the people using Peeroxide, newest first. The app shows this file under "What's new", so keep to its shape: a `## X.Y.Z - YYYY-MM-DD` heading for each version, then one `- ` item per change, with `**bold**` as the only formatting. Changes waiting for a release go under `## Unreleased`, which the app doesn't show.

## 0.6.5 - 2026-12-27

- **The tray (Windows):** closing the window keeps Peeroxide running in the taskbar's corner. If you were sharing, you still are, and the icon has a red dot; if you were watching, you keep hearing it. Right-click the icon to stop, mute apps, change the volume or quit. Settings has a switch to turn it off.
- **Volume above 100%:** turn quiet streams up to 150%, or set your own limit in Settings, as high as you like. Each person's volume is remembered now.
- **Update button:** Peeroxide also looks for a new version while it is running, every 12 hours. If there is one, a button under your name installs it when you click it.
- **What's new:** this list opens once after an update, and any time from the bottom of the left column.

## 0.6.4 - 2026-11-06

- Fixes 0.6.3 closing right after "Checking for updates..." on PCs with Franklin Gothic installed (it comes with Microsoft Office).

## 0.6.3 - 2026-11-06

- **Tailscale and Headscale:** people broadcasting on your tailnet show up in the list by themselves, as long as Tailscale runs on both PCs. Settings has a switch to turn it off.
- **Saved people** who are broadcasting show up in the list too, also over a VPN that hides them from the network list.
- Both sides need 0.6.3 for this.

## 0.6.2 - 2026-11-05

- **A new look:** your name and ID sit at the top left, and the picture uses the whole height of the window.
- **Start broadcasting** opens a window with a picture of every monitor and window to pick from.
- **Themes:** the gear next to your name opens Settings, with six themes, each dark or light, or following the system.
- The numbers over the video (fps, kbps, ...) are hidden now. Settings can show them again.

## 0.6.1 - 2026-09-28

- **Linux:** the first Linux package, for 64-bit systems with glibc 2.35 or newer. It updates itself from now on.

## 0.6.0 - 2026-09-27

- **Sharper video with less CPU:** broadcasts use H.265 if your graphics card can encode it, and H.264 otherwise.
- **60 fps:** new 720p and 1080p qualities at 60 fps, and "Internet / VPN" now runs at 24 fps.
- **Mute apps:** when you share a monitor with sound, tick the apps your viewers shouldn't hear. Voice chats such as Discord and TeamSpeak start ticked, so friends in a call with you don't hear themselves.
- **Mini player:** minimize Peeroxide while watching and the stream stays in a small window on top of the others.
- Everyone needs 0.6: older versions can't connect.

## 0.5.0 - 2026-09-25

- **Automatic updates:** Peeroxide checks for a new version every time it opens, and installs it by itself.
- **Fullscreen:** press F11, double-click the picture, or click the fullscreen button.
- Sharing a window takes much less CPU.

## 0.4.0 - 2026-09-23

- **Sound:** share the sound of a window's app, or of the whole PC with a monitor. Off by default; your microphone is never shared.
- **Viewers** get a mute button and a volume slider, and sound plays in sync with the video.
- Everyone needs 0.4: 0.3 can't connect.

## 0.3.0 - 2026-09-23

- The first version called Peeroxide.
- Share a monitor or a single window with people on your network, or over a virtual one such as Radmin VPN or Hamachi.
- People who are broadcasting show up by themselves, or connect with a connect string.
- Everyone you watch is saved, to reconnect with one click.
- Connections are encrypted, and Peeroxide warns you when someone uses a saved person's name with a different ID.
