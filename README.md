<p align="center"><img src="packaging/linux/deskzoo.svg" width="112" alt="DeskZoo"></p>

<h1 align="center">DeskZoo</h1>

<p align="center">English · <a href="README.vi.md">Tiếng Việt</a></p>

<p align="center">Little animals that live on your desktop. Draw them, add them, edit them.</p>

DeskZoo is a desktop pet overlay for Windows and Linux (X11). Animals roam your whole screen on a transparent layer, react to your cursor and to food, and can be made from any PNG sprite sheet you add yourself. A fresh install starts empty.

It is a fork of [Khoai Fish](https://github.com/khoai-tay-lab/khoai-fish) and is released under the [MIT license](LICENSE).

<p align="center"><img src="docs/demo.gif" width="640" alt="Cat, dog and rabbit wandering over a desktop, one being picked up and carried"></p>
<p align="center"><sub>Rendered from the app's own simulation and sprites on a mock desktop. Pets rest, wander, and can be picked up and dropped.</sub></p>

## Settings

<p align="center"><img src="docs/ui-pets.png" width="720" alt="Pets page with a live preview"></p>
<p align="center"><img src="docs/ui-actions.png" width="720" alt="Editing a pet's actions"></p>

## Features

- **Six pets built in.** Cat, dog, rabbit, fox, pig and hamster, each added with one click from the pet library.
- **Bring your own sprites.** Add a pet from a PNG sheet where each row is one action. Image pets are drawn on Windows only for now.
- **Edit actions in the app.** Change speed, duration, frequency and triggers, add a new action from a one-row PNG, and set the on-screen height.
- **Reacts to its surroundings.** Pets respond to the cursor and to food you drop, and interact with open folders and windows.
- **Character pets.** Prefer not to draw? Build an animal from text glyphs and colors in the settings window. Fish, farm and pet presets are included.
- **Small.** One native Rust binary. Measured on a Windows machine at roughly 10 MB of RAM with a few pets running.

## Getting started

Build from source (stable Rust toolchain):

```sh
cargo build --release
```

The binaries are in `target/release/`:

| Binary | What it does |
|---|---|
| `deskzoo-ui` | Settings window (English and Vietnamese) |
| `deskzoo --daemon` | Runs the animals on your desktop |

On Ubuntu or Debian, install these first:

```sh
sudo apt-get install -y libx11-dev libxrender-dev libxfixes-dev libgtk-3-dev \
  libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev
```

Linux needs an **X11** session with a compositor. Wayland and XWayland are not supported.

Packaged installers are built by the Release workflow. Check the Releases page for the latest one.

## Add your own pet

1. Draw a sprite sheet: transparent PNG, the animal **facing right**, feet touching the bottom of each frame.
2. Put each action on its own row, with equal-size frames left to right.
3. Name the file with its frame size, for example `cat_16x12.png`. Without a size, frames are assumed to be square.
4. In `deskzoo-ui`, click **Add pet (PNG)**, then **Save & Apply**.

The first three rows are named `walk`, `sit` and `sleep`. Later rows are named `action3`, `action4` and so on, and you can rename them in the **Actions** tab.

Limits: frames up to 128×128 px, whole sheet up to 2048×2048 px.

Two ready-made sheets are in [`assets/examples`](assets/examples):

- [`cat_16x12.png`](assets/examples/cat_16x12.png): walk, sit, sleep.
- [`cat5_16x12.png`](assets/examples/cat5_16x12.png): the same plus eat and run, to try custom actions.

### Actions

Each pet is a folder `pets/<name>/` next to the config file, containing `sheet.png` and `pet.json`. You can edit actions in the app or by hand:

```json
{
  "frame": [16, 12],
  "height": 60,
  "faces_left": false,
  "actions": {
    "walk": { "row": 0, "frames": 2, "fps": 7, "moving": true, "weight": 4, "seconds": 5 },
    "sit":  { "row": 1, "frames": 1 },
    "eat":  { "row": 3, "frames": 2, "fps": 3, "when": "food" }
  }
}
```

| Field | Meaning |
|---|---|
| `row`, `frames`, `fps` | Row in the sheet, number of frames, playback speed |
| `moving` | The pet keeps walking during this action |
| `weight`, `seconds` | Each turn of the idle cycle lasts `weight × seconds` |
| `when` | `cursor`, `food`, `click` or `held` to play only on that event; omit it for the normal cycle |
| `height` | On-screen height in px at size 1.0; chosen automatically if omitted |
| `faces_left` | Set to `true` if your art faces left |

Only one action runs per event, so give each event a single action. Renaming a pet in the app does not break its link to the sheet.

## Quitting

Right-click the DeskZoo icon in the notification area (next to the clock) and choose **Quit**. The menu also opens the settings window. If the icon is hidden, click the **^** arrow to show it. You can also run `deskzoo.exe --stop`, or use the stop button in the settings window.

## Playing with your pets

Press a pet to pick it up, drag it anywhere on the screen, and let go to put it down. A quick click makes it hop. Give a pet its own reaction with the `click` and `held` triggers above. The mouse is only captured while the pointer is over a pet; everywhere else clicks go straight through to your apps.

## Where files live

| | Windows | Linux |
|---|---|---|
| Config and pets | `%APPDATA%\deskzoo\` | `~/.config/deskzoo/` |
| State | `%LOCALAPPDATA%\deskzoo\state.json` | `~/.local/state/deskzoo/state.json` |

## Command line

```sh
deskzoo --daemon [--config PATH] [--species PATH] [--debug-windows]
deskzoo --stop
```

`--species` loads the animals from a file, for example `assets/themes/farm.json`, and **ignores** the list in the settings window.

## Not done yet

- Image pets on the Linux overlay.
- Triggers other than cursor and food.
- Auto-update is disabled, because DeskZoo does not publish its own update feed yet.

## Development

```sh
cargo test
```

GitHub Actions runs tests and builds on Linux and Windows for every push to `main`.

## Credits

Based on [Khoai Fish](https://github.com/khoai-tay-lab/khoai-fish) by khoai-tay-lab, MIT licensed.
