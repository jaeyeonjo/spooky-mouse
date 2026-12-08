<p align="center">
  <img src="design/app-icon-b.svg" width="128" height="128" alt="Spooky Mouse icon: a ghost-shaped cursor">
</p>

<h1 align="center">Spooky Mouse</h1>

<p align="center">A free, open-source mouse jiggler for macOS and Windows: a small tray app that moves the mouse after a set period without input.</p>

<p align="center"><a href="https://github.com/jaeyeonjo/spooky-mouse/releases/latest/download/Spooky-Mouse-macOS.dmg"><b>Download for macOS</b></a> · Apple Silicon and Intel · MIT license</p>

Spooky Mouse is a mouse jiggler, also called a mouse mover: it gives the cursor a small automatic nudge while you are away from the computer. When nothing has touched the keyboard or mouse for the time you choose, the cursor makes a quick zigzag and returns to where it was. It repeats while you are away and stops the moment you use the mouse or keyboard again.

It also has a shutdown timer that turns the computer off after a set time, with a countdown you can cancel.

## Features

- **Moves only while you are away.** The first move comes after the idle time you set, then again every idle time or every 30 seconds, whichever is shorter.
- **Small, quick movement.** The cursor zigzags 40 px to the right and back along the same path in under a fifth of a second, then rests exactly where it started.
- **Gets out of your way.** Any mouse movement, click or key press stops it at once.
- **Idle time from 5 seconds to 1 hour.** Common values are one click away in the menu; a slider window offers the rest.
- **Time-limited run.** Switch moving off automatically after 30 minutes to 8 hours.
- **Optional ghost.** Show a see-through ghost in the middle of the screen while the mouse is being moved. On by default; turn it off from the menu.
- **Shutdown timer.** Shut the computer down in 30 minutes to 3 hours. A 60-second countdown window always comes first and can be cancelled.
- **No keyboard input.** The app never types anything.

## Install

### macOS

1. **[Download Spooky Mouse for macOS](https://github.com/jaeyeonjo/spooky-mouse/releases/latest/download/Spooky-Mouse-macOS.dmg)** (DMG for Apple Silicon and Intel, macOS 10.15 or later). Release notes and older versions are on the [releases page](https://github.com/jaeyeonjo/spooky-mouse/releases).
2. Open the DMG and drag **Spooky Mouse** into **Applications**.
3. Open Spooky Mouse from Applications.

The app is not notarized by Apple, so macOS blocks it the first time with a message that it could not verify the app. To open it anyway:

1. Close the message.
2. Open **System Settings → Privacy & Security** and scroll down to the note about Spooky Mouse.
3. Click **Open Anyway**, confirm, and enter your password if asked.

macOS remembers the choice; later launches open normally. Alternatively, run this once in Terminal after copying the app:

```sh
xattr -dr com.apple.quarantine "/Applications/Spooky Mouse.app"
```

### Windows

Windows downloads are not published yet. The Windows version has not been tested on a Windows machine. You can build it from source (see [Building from source](#building-from-source)).

## Using it

Spooky Mouse lives in the menu bar on macOS and in the notification area on Windows. It has no main window and no Dock icon. Click the ghost-cursor icon to open the menu:

| Menu item | What it does |
| --- | --- |
| Status line | Shows whether it is on, waiting, or moving the mouse |
| Enabled | Turns moving on or off |
| Move after no input for | How long to wait without input before moving. **Custom…** opens a slider from 5 seconds to 1 hour |
| Turn off after | Switches moving off after the chosen time. The menu shows the time left |
| Show Ghost While Moving | Shows a see-through ghost in the middle of the screen while moving |
| Shut down computer | Starts the shutdown timer. **Cancel shutdown** stops it |
| Quit Spooky Mouse | Quits the app |

The icon shows what the app is doing:

- Eyes closed: off, or waiting for permission
- Eyes open: on, waiting for the idle time to pass
- Rippling hem: moving the mouse

Settings are kept between launches in `settings.json`:

- macOS: `~/Library/Application Support/io.github.jaeyeonjo.spooky-mouse/`
- Windows: `%APPDATA%\io.github.jaeyeonjo.spooky-mouse\`

### macOS permissions

- **Accessibility** is needed to move the mouse. macOS asks the first time the app is turned on. If you skipped the prompt, choose **Open Accessibility Settings…** from the menu, allow Spooky Mouse, then restart the app. When you run it from a terminal, the terminal app needs the permission instead.
- **Automation** (System Events) is needed only for the shutdown timer. macOS asks the first time a shutdown is requested.

Because the app is not notarized, macOS treats each new version as a different app. After installing an update, if the menu still says it needs Accessibility permission even though Spooky Mouse is switched on in the list, select Spooky Mouse in **System Settings → Privacy & Security → Accessibility**, remove it with **−**, add `/Applications/Spooky Mouse.app` again with **+**, switch it on, and restart the app.

### Shutdown timer

When the timer runs out, a countdown window appears on top of everything for 60 seconds. Press **Cancel shutdown** or Esc to stop it. If the computer sleeps through the end of the timer, the countdown starts over when it wakes rather than shutting down straight away.

Apps with unsaved work can still hold up the shutdown, as they would with a shutdown from the system menu.

### The ghost and screen sharing

The ghost is an ordinary window on top of the screen, so it also appears in screen shares and recordings. Turn it off from the menu if that matters to you.

## FAQ

### What is a mouse jiggler?

A mouse jiggler is a program that moves the mouse pointer by itself, so the computer sees mouse movement while nobody is using it. Spooky Mouse is a software mouse jiggler: no hardware is needed.

### Is Spooky Mouse free?

Yes. It is free and open source under the MIT license, with no ads, accounts or tracking.

### Does it work on Apple Silicon Macs?

Yes. The macOS download is one app for both Apple Silicon (M1 and later) and Intel Macs, on macOS 10.15 or later.

### Does it work on Windows?

The code supports Windows, but Windows downloads are not published yet and the Windows version has not been tested on a Windows machine. You can build it from source.

### Will it get in the way while I am working?

No. It moves the mouse only after the idle time you set has passed with no input, and it stops the moment you move the mouse, click or press a key. Each move is a 40 px zigzag that returns the cursor exactly where it was.

### Does it press keys?

No. Spooky Mouse never sends keyboard input, so it cannot type into whatever window is open.

### Why does macOS say it cannot verify the app?

The app is not signed with an Apple Developer ID or notarized by Apple. See [Install](#macos) for how to open it the first time.

### How is it different from other mouse jigglers such as Jiggler?

It is a different, independently written app. It runs from the menu bar or notification area, is built with Rust and Tauri for both macOS and Windows, and also includes a shutdown timer and an optional ghost overlay while it moves the mouse.

## Building from source

Requirements:

- [Rust](https://rustup.rs) (stable)
- The [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your system
- The Tauri CLI: `cargo install tauri-cli --version "^2"`

Build an installable app:

```sh
git clone https://github.com/jaeyeonjo/spooky-mouse.git
cd spooky-mouse
cargo tauri build
```

The result is in `target/release/bundle/`.

To build one macOS app for both Apple Silicon and Intel, as the releases do:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cd src-tauri
cargo tauri build --target universal-apple-darwin --bundles dmg
```

### Running during development

```sh
SPOOKY_MOUSE_DRY_RUN=1 cargo run -p spooky-mouse
```

With `SPOOKY_MOUSE_DRY_RUN` set, the app prints what it would do instead of moving the mouse or shutting down. Leave the variable out to move the mouse for real. Debug builds never shut the computer down, with or without the variable.

Tests and lints:

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all --check
```

## Platform status

- **macOS:** developed and used here.
- **Windows:** written for Windows, but only the core logic has been type-checked for it. The app has not been built or run on a Windows machine yet. Reports are welcome.

## License

[MIT](LICENSE)
