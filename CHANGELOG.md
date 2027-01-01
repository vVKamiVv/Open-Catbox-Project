# Changelog

What changed in each release. Releases after v1.2.5 group their changes by type, as in
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Version numbers don't strictly follow
[Semantic Versioning](https://semver.org): a patch release (the last number) can add small features too.

## v1.3.0 — 2027-01-01

### Added

- **Simplified Chinese** is now available in the launcher, in-game menus, README and website (#10).
  In **Languages**, choose **Basic** or **Restored** and click **Download** to get SNSTeam’s patch from MEGA.
  You can also import a ZIP file or, on desktop, an unpacked folder.

### Fixed

- **Android** now reopens the audio output when you connect or disconnect Bluetooth headphones or start casting
  with sound, so you can keep playing without restarting the game (#8).
- **macOS** now saves your progress when you quit with Cmd+Q or choose Quit from the Dock (#11).

### Security

- **Translation ZIPs** now have a 2 GiB unpacking limit. The launcher checks free space, rejects duplicate patch
  files and checks that the patch matches the game before replacing an installed translation.

## v1.2.10 — 2026-12-31

### Fixed

- **macOS:** the game no longer closes right after pressing Play before a window opens.

## v1.2.9 — 2026-12-27

### Added

- **Android:** a **Graphics** option under **Settings → Troubleshooting** to switch between Automatic (Vulkan),
  OpenGL ES and Vulkan.
- **RecompLauncher:** system requirements (minimum and recommended PC, graphics APIs and notes) now show on Open
  Catbox's RecompLauncher page.

### Fixed

- **Android:** phones whose Vulkan driver fails on start (such as Adreno 610) now switch to OpenGL ES on the next
  start again; this fallback had stopped working in v1.2.3.

## v1.2.8 — 2026-12-25

### Added

- **Website:** a part on touch controls: where the buttons are and what each swipe does.

### Changed

- **Mods:** on Windows, the launcher now refuses a mod `.zip` when a file or folder name in it isn't allowed there, such
  as one with `:` or `?`, or one that ends in a dot. Rename it and zip the mod again.
- **Website:** a new look.

### Security

- **Mods:** on Windows, a mod `.zip` made to do harm could write files outside the mods folder. The launcher now
  refuses it.
- **Libraries:** updated most of the ones with known security problems, among them those that unpack mods, language
  downloads and `.nup` files.

## v1.2.7 — 2026-12-23

### Fixed

- **Linux:** the AppImage no longer closes when the opening movie should start, as it did on CachyOS, Arch and other
  recent systems.
- **Linux:** the game in the AppImage now starts on recent systems with an X11 desktop.
- **Linux:** the AppImage can now play movies with your system's GStreamer, not only with `ffmpeg`.
- **Linux:** web links in the AppImage's launcher now open on recent systems.
- **Linux:** the `.deb` and `.rpm` now install a keyboard library that the game needs on X11 desktops. Updating from
  the launcher doesn't add it: if the game doesn't start, install `libxkbcommon-x11-0` (Debian, Ubuntu) or
  `libxkbcommon-x11` (Fedora).
- **Movies:** if a movie can't be played, the game skips it instead of closing.
- **Downloads:** `SHA256SUMS.txt` no longer lists `latest.json`, whose checksum didn't match.

## v1.2.6 — 2026-12-22

### Fixed

- **Discord status:** when you play through RecompLauncher, your profile shows only Open Catbox's status, not
  RecompLauncher's as well. This needs a RecompLauncher version newer than v0.95.0-beta.2.

## v1.2.5 — 2026-12-18

- **Linux:** the AppImage's folders can now be opened by every user, not only by root, so sandboxes such as
  Firejail can start it.

## v1.2.4 — 2026-12-18

- **Languages:** the Play and Languages pages no longer show a translator's or publisher's name next to each
  language's name; each language keeps its credits line. The Languages and About pages now say that the fan
  translations were made for the Switch release, not for Open Catbox, and, like RecompLauncher's setup, ask you not to
  contact their authors for help with Open Catbox.

## v1.2.3 — 2026-12-16

- **Mods and story patches:** a broken mod or patch no longer closes the game. A picture, sound or mask it asks for
  that doesn't exist is left out, and a file far too large is refused.
- **Save transfer:** the code is no longer sent to every device on the network. To receive from a launcher of version
  1.2.2 or older, type in the address it shows: it is no longer found by itself.
- **Saves:** when the game can't read your save, it sets the file aside and starts a new one. A second unreadable save
  is now kept next to the first instead of replacing it.
- **Translations:** if an update can't finish, the version you had is kept.

## v1.2.2 — 2026-12-12

- **Backlog:** replaying a voiced passage plays its lines one after another, not all at once, as on the Switch. With
  voice focus on, the music lowers while they play, and closing the backlog stops them.
- **Updates on Windows:** if an update cannot finish, Open Catbox keeps the game version it came with.

## v1.2.1 — 2026-12-04

- **RecompLauncher on Android:** opened from RecompLauncher's Android app, Open Catbox reports your achievements to
  it, and RecompLauncher keeps the app up to date.
- **Play page:** fits short windows. The page scrolls up to the top, and Play stays on screen.
- **Launcher:** could sometimes open with no saves and no title picture. It now always loads them.

## v1.2.0 — 2026-12-03

- **New icon:** a blue O and a red C, on every system and on the website.
- **New launcher look:** maroon and gold with a sidebar, over the title picture your save has reached. Play says how
  far your save is, and Enter plays. Settings → Title picture picks any other one your save has reached. Music has its
  own page on every system.
- **New website redesign**, with a Changelog page.
- **RecompLauncher:** your copy of the game is checked when you pick it, so another game's file is refused.

## v1.1.0 — 2026-12-02

- **RecompLauncher:** Open Catbox is ready to be installed, set up and played from
  [RecompLauncher](https://recomplauncher.com), which sets the game up from your own dump, keeps Open Catbox up to
  date and backs up your saves. It shows up there once RecompLauncher lists it. Not yet tested on Linux and macOS.
- **Setup:** besides an NSP, the game can be an XCI or a `.nup`. A `.nup` needs no keys, and Japanese comes from the
  update inside the dump when it holds one.
- **Portable downloads:** each release also has a `.zip` for Windows and macOS and a `.tar.gz` for Linux, which
  RecompLauncher uses, and the AppImage is there a second time as `OpenCatbox-<version>-linux-x86_64.AppImage`. On
  Windows, the unzipped folder also runs on its own, keeping everything inside it.
- **sdu downloads renamed:** `sdu-extractor-windows-x64.zip`, `sdu-extractor-linux-x86_64.tar.gz` and
  `sdu-extractor-macos-universal.tar.gz` (were `sdu-windows.zip`, `sdu-linux.tar.gz` and `sdu-macos.tar.gz`), so
  RecompLauncher never takes the modding tool for the game.
- **Logs of the last 5 runs:** the game keeps `shin.1.log` to `shin.4.log` beside `shin.log`, so a crash's log
  survives starting again.
- **From RecompLauncher:** stopping the game there closes it too, and button prompts start in the style of the
  controller RecompLauncher reports.
- **RecompLauncher achievements:** started from RecompLauncher, the game reports the PS4 version's trophies, such as
  finishing an episode or completing a gallery, as achievements.
- **Controllers (Windows, Linux, macOS):** many more controllers are recognised, and the game ignores the controller
  while its window is in the background.

## v1.0.2 — 2026-12-02

- **iPhone and iPad:**
  - The launcher's music plays instead of sticking at 0:00, and the lock screen shows it with its buttons.
  - Tapping a file button twice no longer leaves the file picker stuck.
- **Launcher:**
  - When a track doesn't start, the music player says so.
  - Settings changed while a mod is being added or the game data is moving are no longer undone when it finishes.
  - Uninstalling with "also delete my data" now removes mods and screenshots too, and empties the saves folder.
  - Its settings and playlists are saved through a temporary file, so a power cut while saving can no longer reset
    them.
- **Loading a save** made in a scene without music stops the music that was playing, as on the Switch.
- **Settings:** the launcher's Fullscreen option no longer ends up saved in the game's own settings. A
  `settings.json` the game can't read is kept as `settings.unreadable` instead of being replaced, so your key bindings
  aren't lost.
- **Fewer crashes:**
  - A damaged or crafted save, imported or received from another device, is refused instead of crashing the game or
    the launcher.
  - So are broken mod files (pictures, sounds, fonts, script patches), and a music track whose loop has no sound in
    it. A music track or sound effect that won't load is skipped, as pictures and movies already were.
- **Modding tool (`sdu`):** names inside game or mod files can no longer make it write outside the output folder.

## v1.0.1 — 2026-12-02

- **Launcher:** the music player plays on phones, where it stayed silent: it now starts the sound with the tap itself.
- **iPhone and iPad:**
  - AltStore installs the app again; its source now lists every permission the app asks for.
  - The launcher's music, and the game's sound with **Sound in the background** on, keep playing when the phone is
    locked or another app is in front. The lock screen and Control Center show the track, with play and pause.
  - **Open in Open Catbox** from Files, Messages, Mail or AirDrop: a mod's `.zip` is added, and a `SAVEDATA` is
    imported once you say yes.
  - Low Power Mode holds the game to 30 frames a second.
  - A new icon (with iOS 18's dark and tinted ones) and a launch screen.
  - Controllers rumble for choosing and errors (under **Vibration**), and their light bar glows gold.

## v1.0.0 — 2026-12-02

**Known issue:** music in the launcher's music player doesn't play. This will be fixed in the next release.

- **iPhone and iPad** (iOS 15 or later): one app with the launcher and the game, installed with AltStore or
  SideStore. Add the source from the downloads page, and each new version shows there as an update. Setup takes your
  NSP and `prod.keys` from the Files app. Touch and controllers work, and menus give a light tap you can feel
  (**Vibration** in Config → Advanced turns it off). Exit in the title brings you back to the launcher.
- **Launcher:** the Saves tab shows how far a save has got: how much of each episode is read and which are finished,
  how many of the Tea Party, ????, Tsubasa, Hane and Saku stories are finished, and how full the Picture, Music and
  Movie Boxes are.
- **Screenshots:** F12 saves the screen (in the story on a phone, a Screenshot button beside the picture). The
  launcher's new Screenshots tab shows them; tap one to see it large, delete it, or share it on a phone.
- **Moving a save to another device:** in the Saves tab, **Send…** shows a code, and **Receive…** on the other
  computer or phone, on the same network, fetches the save with it. It asks first, and backs up the save it replaces.
- **Android:** two new rows in Config → Advanced. **Borders** makes the space beside the picture plain black
  instead of art, and **Quick buttons** hides the Quick save, Quick load and Screenshot buttons there.
- **Launcher on phones:** the music player has a tab of its own, **Music**, and the launcher fits a phone held
  sideways.

## v0.6.0 — 2026-12-01

- **Quick save and quick load:** in the story, F5, P or ZR saves to the bookmark the save menu last used, with the
  game's "Writing save data" notice; Quick load (F9, L or ZL) asks, then continues from that bookmark. Both work
  wherever the system menu would open, and on Android they are buttons beside the picture.
- **Skip** runs at the Switch's speed at any frame rate; at 30 fps it used to move at half speed.
- **Character Box:** pinch to zoom in up to twice on touch; closing the viewer zooms back out.
- **As on the Switch:** a line that runs to four rows keeps the message box at its usual size, and a save made just
  after answering a quiz or minigame shows the answer given instead of a fresh question.
- **Fewer crashes:** a picture, sprite, movie or minigame that won't load (a broken mod file, for example) is left
  out, and a gallery or the scenario select that won't open brings you back to the title with an error sound, instead
  of stopping the game or freezing the title.
- **Android:** leaving the app and coming back no longer risks a crash, and tapping the app's icon while the game is
  in the background brings the game back instead of closing it. While the game still runs, the launcher asks you to
  close it before restoring or importing a save.
- **Launcher:** the animated sky takes about a quarter of the work, so the launcher runs smoother, above all on
  phones. A language download that stalls gives up after 30 seconds instead of waiting forever.

## v0.5.1 — 2026-12-01

- **Updates on Android:** the app tells you when a new version is out. **Update now** downloads it in your browser;
  open it to install it over the old one, keeping your data and saves.
- **Story timing:** moves and waits on a single layer ran twice, so some scenes paused twice as long as on the
  Switch. They now match the original.
- **Fewer crashes:** sounds, damaged or modded files, unusual script values and a few movie decoders no longer stop
  the game; it skips what it can't read and carries on.
- **Saves:** a save is written safely to disk before it replaces the old one, so a power cut can't empty it.
  Loading a save made right after a choice keeps the choice.
- **Mods:** changing a launcher setting no longer turns disabled mods back on or loses their order.
- **Launcher:** setup, language installs and moving the data folder ask you to close the game first. Choosing the
  game's own data folder no longer risks emptying `data.rom`, and two save backups in one second no longer overwrite
  each other.
- The mouse no longer counts as a controller on PC, and scrolling sideways no longer scrolls down.
- Closing the save menu or the backlog by tapping plays one sound, as on the Switch.
- `sdu` writes mono tracks at the right length.

## v0.5.0 — 2026-11-30

- **Android:** one app with the launcher and the game, for Android 9 or later on phones, tablets and Chromebooks.
  Setup takes your NSP and `prod.keys` from the device. Touch, controllers and movies work. Pictures, music and
  movies saved from the galleries go to the Pictures, Music and Movies folders, under Umineko. On phones where Vulkan
  fails, the game switches to OpenGL ES on its next start.
- **Touch buttons** (Android): when you play by touch, the button prompts make way for buttons beside the picture
  (below it on tablets) for Save, Back, Play, Zoom and the rest. A controller or keyboard brings the prompts back.
  The space around the picture shows the Music Box background instead of black.
- **Pinch to zoom** in the Picture Box: two fingers zoom in up to twice full size and move the picture.
- The curtain wipe after **Start** on the title now plays on phones too.
- The Config screen's **PC** tab is now called **Advanced**. On Android it has Resolution, Keep screen on, Status bar
  and Sound in the background instead of the window settings.
- Menus no longer cut off their right edge in windows wider than 16:9.
- Mods zipped on Windows unpack into their folders on every system.
- The launcher's Play page scrolls in a short window instead of hiding its top.

## v0.4.0 — 2026-11-29

- **Mods:** a new **Mods** tab in the launcher adds mods from a folder or a `.zip`, turns them on and off and puts
  them in order. Mods can change pictures, sprites, music, voices and movies with PNG and Ogg files, change any text
  (lines, choices, chapter titles, tips, menus), and even change the story.
- **Make your own:** a [modding guide](https://vvkamivv.github.io/Open-Catbox-Project/modding.html) with an example
  mod, and `sdu`, the tool that turns the game's files into ones you can edit, now comes with each release.
- Pictures and sprites saved from the galleries are no longer shifted by one pixel.
- Discord status: the button to this project now reads **Github**.

## v0.3.2 — 2026-11-28

- **Discord status:** with Discord open, your profile shows the episode and chapter you are reading, and a button to
  this project. Turn it off with **Discord status** in Config → PC.
- The game no longer risks running out of stack space when it starts on Windows.

## v0.3.1 — 2026-11-07

- **Several saves:** pick which save to play with on the Play screen. **New save…** starts the game from the
  beginning without touching your other saves. Window and control settings are shared by all of them.
- **Saves** in the launcher: each save's slots and play time, backups you can restore, export or delete, and an
  automatic backup each time you press Play. Import a save from there too; files the game cannot read are refused.
- Config menu: switching tabs after scrolling the PC tab no longer leaves the other tabs scrolled down.

## v0.3.0 — 2026-11-07

- **Linux and macOS:** the game and the launcher run there too. Linux: an AppImage, a `.deb` and an `.rpm`, with movies
  through GStreamer. macOS 11 or later (Apple Silicon and Intel): a `.dmg`, with movies through VideoToolbox; the app
  is not signed by Apple, so it needs allowing once in System Settings (see the README).
- **Please note:** Linux and macOS should work, but have not been tested as thoroughly as Windows, and the macOS
  version has not been tried on a real Mac at all yet. Problems are welcome as issues.
- A movie that has ended keeps its last frame on screen, as on the Switch, instead of going blank.
- Random screen shakes move independently left-right and up-down again, instead of along a diagonal.
- Wipes start on the frame they are called, as on the Switch, instead of one frame later.
- Skipping no longer waits for movies to play out, as on the Switch.
- A computer without a working sound output plays silently instead of the game stopping at the start.
- When the system cannot decode the movies, they are skipped instead of the game stopping.
- Website, and issue forms for bugs, differences from the Switch version and ideas.

## v0.2.7 — 2026-11-07

- Launcher music player: tracks no longer loop forever, and it has shuffle, repeat (list, one track or off) and playlists.
- The music player has its own settings in Settings → Music: how many times a track loops, the fade-out at its end, and whether it keeps playing when the game starts.

## v0.2.6 — 2026-11-07

- System menu: long scene titles wrap between words instead of mid-word.
- Down advances the story, as on the Switch.
- A damaged or unreadable save file is now explained on the title screen instead of only in the log.
- Play time also counts on the title and in the galleries.
- With the Confirm button set to Bottom, the "skip this event" hint shows the right button.
- The speaker's name box is the right width again.
- In Tips, Config and the backlog, text fades out under the window's edge as on the Switch.
- The mouse cursor hides after 3 seconds without moving.
- Launcher music player: a search box, a seek bar, and crossfades between tracks (set the length in Settings).
- The launcher checks for updates while it stays open, and Version history has a Check for updates button.

## v0.2.5 — 2026-11-07

- Launcher: a music playlist beside Play, with the game's soundtrack from your game files. Hide it any time.
- Picture Box: button help for Zoom, Hide UI and Previous, and L goes back to a picture's previous version.

## v0.2.4 — 2026-11-07

- Story swipes, as on the Switch: right opens the menu, down hides the text box, left shows the touch buttons
  (auto, skip, backlog, previous and next chapter).
- Overwriting a save updates its picture right away.

## v0.2.3 — 2026-11-07

- Lip-sync fixed: mouths open fully when speaking and close when silent, as in the original.

## v0.2.2 — 2026-11-07

- **Exit** in the title menu.
- The PC tab and Controls screen now match the game's lettering.
- Launcher: import a save file from Settings.
- Launcher: "The game is starting…" no longer stays on screen.

## v0.2.1 — 2026-11-07

- The launcher keeps everything in its own folder: settings, game data and saves. Your existing setup moves in
  automatically.
- Setup can use a game folder you already have.
- Shorter, clearer text in the launcher.
- Release notes display properly.

## v0.2.0 — 2026-11-07

- The launcher now installs itself: no administrator rights, with shortcuts and an uninstaller.
- New **PC** tab in Config: window mode and size, V-Sync, frame-rate cap, supersampling, button prompts and the
  confirm button.
- **Controls**: rebind every action for keyboard, mouse and controller.
- Button prompts match your device: Xbox, PlayStation, Switch or keyboard.
- **Save from the galleries**: pictures, music, movies and character sprites.
- Runs at the right speed on 120 and 144 Hz screens.
- 99.7 % like the original.

## v0.1.0 — 2026-11-06

- First release: the whole game, played from your own Switch dump.
- Every menu, the galleries, voices, music, movies and visual effects.
- Mouse, touch and controller support.
- The launcher: sets up the game and the translations, and updates itself.

## Before the fork (upstream shin 0.8.1 and earlier)

The history of the upstream [shin](https://github.com/DCNick3/shin) engine up to 0.8.1, where this port forked
from it.

### Version 0.8.1

This version only contains some improvements to savedata handling in sdu.

- Fix a bug where some savefiles were not decoded properly due to several missing `.align` calls
- Update naming of some savefile fields to reflect latest RE
- Implement savefile encoding, accessible via `sdu save encode`. This allows one to edit the decoded savefile and to
  insert it back into the game.

### Version 0.8.0

- Implement wipes. Now instead of flickering on, the scene changes are animated, like in the original implementation.
- Implement novel mode messagebox.
- Implement LayerGroup rendering with masks (MASKLOAD command).
- Now we release builds for aarch64 linux (because why not).

- Add fallbacks from SPIR-V shaders to wgsl ones, allowing us to run on platforms not supporting SPIR-V shaders.
- Rewrite `shin-tasks`. Now it is no longer a fork of `bevy_tasks`, but a much simpler library setting up rayon &
  async-executor tasks pools. May support wasm in the future.

- Relax looping assertion in shin-core to allow more NXA files to be decoded.
- Add a new bustup extraction mode into `sdu`: `bake`. It will combine all the bustup parts, allowing to get a sprite
  that looks close to its in-game appearance without fiddling with files.
  This representation is, however, very inefficient in terms of storage space.

### Version 0.7.0

This is a release that contains big rewrites under the hood. They might not improve compatibility that much initially (I
would expect the compat to be worse, actually), but will make implementing some engine features possible at all.

- Rewrite of the rendering engine to actually use the shaders/render passes in an equivalent to the way original game
  does it.
- Addition of `shin-window`: a common framework for starting a winit window, initializing wgpu and handling input. This
  makes test apps (like `shin-video`'s play example) easier to maintain. This is also where most of the web support will
  be contained.
- Rewrite of the input handling to somewhat resemble what the original game does.
- Rewrite of the `MessageLayer` to include all the features the original game has. Now we have messagebox sliding
  animations, overflow handling, keywait animations and voice support (though this still needs implementation from
  the audio engine side).
- Rewrite of the `LayerGroup`, `PageLayer` and `ScreenLayer` classes, which are much closer to what the game does.
- Stub implementation of `NewDrawableLayer` framework, paving the way for implementing various funny effects the script
  uses sometimes.
- Rewrite of `PictureLayer` and `BustupLayer` to no longer use stitched together textures (RIP), but do it the same way
  game does, by rendering in blocks. This indirectly fixes the ugly face seams we were getting due to some rounding
  bugs.

### Version 0.6.1

This release adds support for getting raw opus audio from nxa files to `sdu`. This allows preserving audio data without
additional re-encoding losses.

It also updates various dependencies of the engine, but this shouldn't change the visible functionality.

### Version 0.6.0

This is just an update of the changes accumulated over the year. This doesn't improve compat, mostly small internal
changes

- Add a very basic linear scenario disassembler. The output format is not stable yet, probably should work on making it
  compatible with what `shin-asm` expects.
- Implement & expose in sdu `shin-asm`: a way-too-much over-engineered assembler for SNR files. It is still largely
  unfinished and can assemble only very basic files.
- Add an optional gstreamer backend to `shin-video`, allowing for hardware-accelerated decoding. Not built by default,
  unsure on how to distribute on windows yet.
- Use typed `NumberSpec` values, which will get lowered to a more concrete type than `i32` when computed.
- Various dependency updates.

### Before that

Before this, I did not keep any changelog, sorry. Looking at the commits is the best you will get
