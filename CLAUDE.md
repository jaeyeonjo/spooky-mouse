# Spooky Mouse

A tray app that moves the mouse after a set period without input. Built with Tauri + Rust for both macOS and Windows.

## Language

- Everything committed to this repository is written in English: documentation, code comments, commit messages, and PR text.

## License

- Do not copy or translate source code from Jiggler (GPL-3.0). Its behavior can be used as a reference, but the code is written independently.
- When adding a dependency, check whether it is under a GPL-family license. If it is, report that before adding it.

## Safety

This app synthesizes real input and can shut the computer down. Running it during development acts on this machine for real.

- When testing shutdown code, never execute an actual shutdown. Verify up to the point just before the shutdown call, or use a dry-run path.
- A shutdown always has a cancellable countdown.
- Do not synthesize keyboard events. They are outside the first-version scope, and they end up typed into whichever window has focus.
- The mouse moves only while the machine is idle, and only slightly, near its original position. It stops as soon as the user provides input.
- Announce it before running any code that synthesizes input.

## Platform

- Code that touches the OS (idle-time lookup, input synthesis, shutdown) is split with `#[cfg(target_os = ...)]` and kept separate from shared logic.
- The only development machine is a Mac. If the Windows side has not been compiled and run directly, do not claim it was verified; state that it is unverified.

## First-version scope

Included:

- Mouse movement after idle detection
- Turning it on and off from the tray
- Idle-time setting
- Time-limited run (only the jiggling turns off)
- Shutdown timer (a separate feature, unrelated to jiggling)

Not included: launch at login, keyboard input, conditional behavior. Do not add these unless asked.

## Commands

There is no project scaffold yet. Once the Tauri project exists, list the run, build, test, and lint commands here.
