# PengTube

YouTube on your in-game phone. Watch some penguins or search for anything you want! Just whip out your phone and open the PengTube app.

## Needs

PengVIn 0.3.3 or newer.

`yt-dlp` and `ffmpeg`, from your system's packages. To paste links, `wl-clipboard` (Wayland) or `xclip` or `xsel` (X11).

## What it uses

- `yt-dlp` asks YouTube and YouTube Music for searches, playlists and videos. PengTube sends them what you search for and the links you paste, nothing else about you.
- `ffmpeg`, started by `sh` with `head`, gets the thumbnails from `i.ytimg.com`, and plays the video and sound from the address YouTube gives.
- `wl-paste`, `xclip` or `xsel` reads the clipboard when you press Ctrl+V.

## Features

- **Search YouTube** right from the phone, with thumbnails.
- **Paste any YouTube link** into the search box with Ctrl+V: a video (watch, youtu.be, Shorts, live, embed) plays straight away; a playlist, mix, album or channel (@handle, /c/, /user/, /channel/) fills the feed. YouTube Music links work too, and so do a playlist's or channel's id on its own.
- **Penguin button**: the penguin icon beside the search box, performs a random penguin search.
- **Autoplay**: when a video ends, the next one starts. Switch it off at the top.
- **Play in BG**: switch it on at the top, then put the phone away and keep listening.
- **Volume**: choose the slider at the top to adjust.
- **Video controls**: pause/play, scrub << or >> by 10 sec, play next.
- **Landscape**: turn the phone on its side and the video fills the whole screen. Back shows PengTube beside it, with the feed next to the video.
- **Now playing**: the video's title scrolls under the search box.
- PengTube opens just as you left it, and keeps Autoplay, Play in BG and the volume for next time.

## Controls

| Keyboard | Controller | Action |
| --- | --- | --- |
| Arrows or WASD | D-pad or left stick | Navigation |
| Enter or left click | A | Select |
| Space | X | Pause or play |
| R, or your own key for turning the phone | Press the right stick | Turn the phone |
| Tab | Y | In landscape: full screen, and back |
| Esc, Backspace or right click | B | Back, leave the search box, or close PengTube |
| Ctrl+V | | Paste into the search box |
| Ctrl+Backspace | | Clear the search box |

Typing a search needs a keyboard.

## Credits

ę

The penguin in the icon is Tux, by Larry Ewing (lewing@isc.tamu.edu) with The GIMP, who lets anyone use and change it who names both.

The text is drawn in DejaVu Sans, under the license in `fonts/LICENSE`.

PengTube is free software under the GPL, version 3 or later: see `LICENSE`.
