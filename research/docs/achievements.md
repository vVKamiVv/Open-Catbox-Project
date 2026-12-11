# RecompLauncher achievements

Which achievements Open Catbox has, how the game detects them, and how it reports them to
[RecompLauncher](https://recomplauncher.com). This page is for maintainers of the achievement list in RecompLauncher's
hub and for contributors changing the game's side.

## Summary

- The game's script still contains the PS4 version's trophy calls (`TROPHY <id>`). The Switch release ignores them.
  The port turns each one into an achievement event named `trophy_<id>`.
- Three trophies (30 to 32) were not script calls on the PS4: the executable gave them when a gallery was opened with
  everything unlocked. The port does the same.
- The game reports events only when RecompLauncher started it. RecompLauncher passes a channel address in the
  `RL_SESSION` environment variable; without it, the achievement code does nothing. Started any other way (the
  launcher's own Play, the command line), the game sends nothing and behaves the same.
- The channel is Recomp Achievements' ([elripalda/RecompAchievements](https://github.com/elripalda/RecompAchievements)),
  format version 1, under the Recomp Achievements License 1.0 (copy in `third_party/recomp-achievements/`). The game
  side is written for this port: `shin/src/achievements.rs`.

## The list

RecompLauncher hosts the achievement list, not the game. A list maintainer enters it through RecompLauncher's
developer hub (PC recomps, Achievements). The project's list is [`achievements-list.json`](achievements-list.json),
in the format of Recomp Achievements' `docs/SPEC.md`, made from the [table below](#achievements). Its header:

| Field | Value |
|---|---|
| `game` | `open-catbox-project`, the port's id in RecompLauncher's catalog |
| `source` | `events`: the game sends named events; the list has no memory rules for RecompLauncher to evaluate |
| `console` | `switch` |
| `versions` | `>=1.2.1` (the first version that sends `game`) |

RecompLauncher's hub holds this list (as of 2026-12-11), so RecompLauncher shows Open Catbox's achievements.

To test a list before it is in the hub, copy `achievements-list.json` to `achievements\dev-lists\open-catbox-project.json`
in RecompLauncher's data folder. RecompLauncher uses a list there instead of the hub's (RecompLauncher's `ach.rs`,
`list_for`).

RecompLauncher opens a channel (sets `RL_SESSION`) only for a signed-in account and a listed game with an achievement
list ([launcher.md, RecompLauncher](launcher.md#recomplauncher)).

## The channel

### Connecting

RecompLauncher starts the Open Catbox launcher with `RL_SESSION` set. The launcher starts the game (`shin`) with its
own environment, so the game inherits the variable. What `RL_SESSION` holds depends on the system:

| System | `RL_SESSION` | The game connects to |
|---|---|---|
| Windows | a pipe name | the named pipe `\\.\pipe\RecompLauncher-<session>`; a value without the `\\.\pipe\` prefix gets it added, as in Recomp Achievements' SDK |
| Linux, macOS | a path | the Unix socket at that path |
| Android | `tcp:<port>:<key>` | TCP on 127.0.0.1 at `<port>`; the game sends `<key>` and a newline first, then the same JSON lines as elsewhere (`connect_tcp`) |

The game connects once, at start (`achievements::start`). A thread of its own connects and writes, so the game never
waits for the channel: the game hands it lines through a queue. On Windows a busy pipe is retried four times, a
quarter of a second apart. If connecting fails, or the connection is lost later, achievements stay off for the rest
of that run; the game logs "RecompLauncher is not reachable" or "Lost RecompLauncher".

**Android.** RecompLauncher's Android app opens Open Catbox with `RL_SESSION` as an intent extra. The game runs in a
separate process from the launcher, so the launcher writes the session to `rl-session.txt` in its home folder when the
player presses Play, and the game reads that file once at start, deletes it (the key serves one start) and sets
`RL_SESSION` from it (`take_session` in `shin/src/android.rs`). How the launcher receives the extra and writes the
file is in [launcher.md, RecompLauncher](launcher.md#recomplauncher).

iOS has no RecompLauncher, so no achievements.

### Messages

Both sides send one JSON object per line. The field `t` gives the message kind.

| From the game | Fields | Sent when |
|---|---|---|
| `hello` | `sdk: 1`, `console: ""`, `memory: false`, `game`, `version` | first, on connect |
| `event` | `name`, `frame` | a trophy is awarded ([below](#where-each-message-comes-from)); each name at most once per run |
| `save_loaded` | `frame` | a save was loaded |
| `casual` | `reason` | something happened after which RecompLauncher must count unlocks as Casual, not Ranked |
| `presence` | `text` | what the player is doing changed |

- `game` is `open-catbox-project` (`GAME` in `shin/src/achievements.rs`). v1.1.0 to v1.2.0 did not send it; v1.2.1 is the first
  release that does.
- `version` is the release version: `shin/build.rs` reads it from `launcher/Cargo.toml`. It is left out if that read
  fails.
- `frame` counts the game's updates since it started. RecompLauncher uses it to judge how fast unlocks come.

RecompLauncher sends `quiet` (it shows the unlock pop-ups itself; the game has none) and `list` (the achievement list;
an events list has no rules for the game to run). The game reads and discards both, after each write and about once a
second when idle, so the pipe or socket never fills up.

## Where each message comes from

- **`event` `trophy_<id>`, ids 1 to 29 and 33:** the script's `TROPHY <id>` command (`shin/src/adv/command/trophy.rs`).
  The script decides when to award each one (see [How the script awards trophies](#how-the-script-awards-trophies)).
  Replaying a chapter runs its `TROPHY` again; the game sends each event name only once per run, and a repeat in a
  later run is harmless. On screen, `TROPHY` still shows nothing, as on the Switch.
- **`event` `trophy_30` to `trophy_32`:** opening a gallery when every entry in it is unlocked, as the original
  executable did:

  | Event | Gallery | Condition | Port | Original |
  |---|---|---|---|---|
  | `trophy_30` | Picture Box | every picture unlocked | `shin/src/picture_box.rs` | `0x71000479a8` |
  | `trophy_31` | Music Box | every track unlocked | `shin/src/music_box.rs` | `0x71000300ac` |
  | `trophy_32` | Movie Box | all ten movies unlocked | `shin/src/movie_box.rs` | `0x7100087ddc` |

- **`save_loaded`:** loading a slot from the save menu (in the story or from the title), Continue on the title (the
  auto slot), the quick load once the player confirms it, and the `--load` command-line option. Rolling back, the
  chapter jumps, the backlog's jump and the event skip move within the current playthrough and are not loads.
- **`casual`**, with one of three reasons:
  - `mods`: the game was started with any `--mod` (file mods and story mods alike);
  - `debug`: the game was started with `--dev`, `--fast-forward-to`, `--unsafe-entry-point`, `--capture-messages`, or
    an `--episode` other than 1;
  - `unlock_all`: the player accepted the scenario select's "Unlock all".
- **`presence`:** the same text as the Discord status (`Scene::activity` in `shin/src/app.rs`): in the story, the
  episode and chapter ("Episode1 Legend of the golden witch - Arrival at Rokkenjima"); in menus, "In the menus", with
  the gallery's name in a gallery. The game checks it once a second and sends it when it changes, at most once every
  5 seconds, whether or not the Discord status setting is on.

## Achievements

The list is an events list (`"source": "events"`): one achievement per PS4 trophy, each unlocked by the event in the
first column.

- The PS4 platinum trophy (id 0, "WHEN THEY CRY 4+") has no event; RecompLauncher's own "Mastered" status takes its
  place.
- Points follow the PS4 trophy grade: bronze 5, silver 10, gold 25.
- Type `progression`: the eight episodes. Type `win`: the two endings of Episode 8; the final choice decides which one
  the player sees. The rest have no type.
- None is missable: every chapter can be played again from the scenario select. No achievement is marked `bonus`.
- The English names are the project's translations of the Japanese ones, not official titles.

| Event | PS4 name | English name | Condition | Grade | Points | Type |
|---|---|---|---|---|---|---|
| `trophy_1` | ようこそ、六軒島へ | Welcome to Rokkenjima | Episode 1: reach "Arrival at Niijima Airport", after the prologue | bronze | 5 | progression |
| `trophy_2` | 黄金の魔女の伝説 | Legend of the Golden Witch | Finish Episode 1 | silver | 10 | progression |
| `trophy_3` | 黄金の魔女の手番 | Turn of the Golden Witch | Finish Episode 2 | silver | 10 | progression |
| `trophy_4` | 黄金の魔女の宴 | Banquet of the Golden Witch | Finish Episode 3 | silver | 10 | progression |
| `trophy_5` | 黄金の魔女の同盟 | Alliance of the Golden Witch | Finish Episode 4 | silver | 10 | progression |
| `trophy_6` | 黄金の魔女の終わり | End of the Golden Witch | Finish Episode 5 | silver | 10 | progression |
| `trophy_7` | 黄金の魔女の夜明け | Dawn of the Golden Witch | Finish Episode 6 | silver | 10 | progression |
| `trophy_8` | 黄金の魔女の葬送曲 | Requiem of the Golden Witch | Finish Episode 7 | silver | 10 | progression |
| `trophy_9` | 黄金の魔女の黄昏 ～手品～ | Twilight of the Golden Witch: Trick | Episode 8: see the trick ending (the final choice) | silver | 10 | win |
| `trophy_10` | 黄金の魔女の黄昏 ～魔法～ | Twilight of the Golden Witch: Magic | Episode 8: see the magic ending (the final choice) | gold | 25 | win |
| `trophy_11` | 黄金の魔女の贈り物 | Gift of the Golden Witch | Read all 20 Tsubasa stories | silver | 10 | |
| `trophy_12` | 黄金の魔女の虚妄 | Delusion of the Golden Witch | Read both Hane stories | silver | 10 | |
| `trophy_13` | 黄金の魔女の遺言 | Testament of the Golden Witch | Read both Saku stories | silver | 10 | |
| `trophy_14` | Episode1お茶会 | Episode 1 Tea Party | Finish Episode 1's tea party | bronze | 5 | |
| `trophy_15` | Episode1裏お茶会 | Episode 1 Hidden Tea Party | Finish Episode 1's "????" | bronze | 5 | |
| `trophy_16` | Episode2お茶会 | Episode 2 Tea Party | Finish Episode 2's tea party | bronze | 5 | |
| `trophy_17` | Episode2裏お茶会 | Episode 2 Hidden Tea Party | Finish Episode 2's "????" | bronze | 5 | |
| `trophy_18` | Episode3お茶会 | Episode 3 Tea Party | Finish Episode 3's tea party | bronze | 5 | |
| `trophy_19` | Episode3裏お茶会 | Episode 3 Hidden Tea Party | Finish Episode 3's "????" | bronze | 5 | |
| `trophy_20` | Episode4お茶会 | Episode 4 Tea Party | Finish Episode 4's tea party | bronze | 5 | |
| `trophy_21` | Episode4裏お茶会 | Episode 4 Hidden Tea Party | Finish Episode 4's "????" | bronze | 5 | |
| `trophy_22` | Episode5お茶会 | Episode 5 Tea Party | Finish Episode 5's tea party | bronze | 5 | |
| `trophy_23` | Episode5裏お茶会 | Episode 5 Hidden Tea Party | Finish Episode 5's "????" | bronze | 5 | |
| `trophy_24` | Episode6お茶会 | Episode 6 Tea Party | Finish Episode 6's tea party | bronze | 5 | |
| `trophy_25` | Episode6裏お茶会 | Episode 6 Hidden Tea Party | Finish Episode 6's "????" | bronze | 5 | |
| `trophy_26` | Episode7お茶会 | Episode 7 Tea Party | Finish Episode 7's tea party | bronze | 5 | |
| `trophy_27` | Episode7裏お茶会 | Episode 7 Hidden Tea Party | Finish Episode 7's "????" | bronze | 5 | |
| `trophy_28` | Episode8お茶会 | Episode 8 Tea Party | Finish Episode 8's tea party | bronze | 5 | |
| `trophy_29` | Episode8裏お茶会 | Episode 8 Hidden Tea Party | Finish Episode 8's "????" | silver | 10 | |
| `trophy_30` | Pictureハンター | Picture Hunter | Open the Picture Box with every picture unlocked | gold | 25 | |
| `trophy_31` | Musicハンター | Music Hunter | Open the Music Box with every track unlocked | gold | 25 | |
| `trophy_32` | Movieハンター | Movie Hunter | Open the Movie Box with every movie unlocked | gold | 25 | |
| `trophy_33` | 愛がなければ視えない | Without Love, It Cannot Be Seen | Finish any chapter once every piece is read and both Episode 8 endings are seen | gold | 25 | |

## How the script awards trophies

The facts in this section come from reading the game's script (`main.snr`), not from the port's code; the port only
forwards what the script does. `sdu scenario export-script` shows the script ([modkit.md](modkit.md#story-patches)). The facts were read from the English
script and nobody has re-checked them since; engine-internals §10 counts the same 28 TROPHY calls.

- The script has 28 `TROPHY` calls, covering ids 1 to 29 and 33. One of them takes its id from a register.
- Each episode's main story, tea party and "????" awards its trophy right after marking that piece as read
  (`SLOT <piece>, 3`). The trick ending's trophy (9) comes after `SSET 49, 1`.
- Trophies 11 to 13 come from one subroutine, called at the end of every side story as `TROPHY $a2` with the range of
  pieces to check; it awards the trophy only when every piece in the range is read.
- Trophy 33 comes from a subroutine called at the end of 50 chapters, which first checks that everything is read.
- The pieces are the save's progress slots: 1 to 8 the episodes, 9 to 16 the tea parties, 17 to 24 the "????"s, 25 to
  44 the Tsubasa stories, 45 and 46 Hane, 47 and 48 Saku. Slot 49 records the trick ending.

## Testing status

- Android: the extras, `rl-session.txt` and the TCP channel were tested against a stand-in for RecompLauncher's end
  of the channel, not yet with RecompLauncher itself ([launcher.md, RecompLauncher](launcher.md#recomplauncher)).
