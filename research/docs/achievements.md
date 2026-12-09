# RecompLauncher achievements

When [RecompLauncher](https://recomplauncher.com) starts Open Catbox, the game reports achievements to it over
[Recomp Achievements](https://github.com/elripalda/RecompAchievements)' channel (format version 1). The game's script
still holds the PS4 version's trophy calls, which the Switch build ignores; the port turns them into achievement
events. Started any other way, nothing is sent and nothing changes. The code is `shin/src/achievements.rs`, written in
Rust for this port (the channel format is under the Recomp Achievements License 1.0, kept in `third_party/recomp-achievements`).

This page is for RecompLauncher's list makers and for contributors. RecompLauncher hosts the list; it is saved through
its developer hub (PC recomps, Achievements). [`achievements-list.json`](achievements-list.json) is the project's list, made from the
table below, in the format of Recomp Achievements' `docs/SPEC.md`. Until the hub has it, RecompLauncher shows no
achievements; to test one, put the file in RecompLauncher's `achievements\dev-lists` folder as `open-catbox-project.json`.

## The channel

RecompLauncher starts the launcher with `RL_SESSION` set, and the launcher starts `shin` with its own environment, so
the game sees it too. `RL_SESSION` names a named pipe on Windows (`\\.\pipe\RecompLauncher-<session>`; a name
without `\\.\pipe\` gets it in front, as in the SDK), a Unix socket path on Linux and macOS, and a TCP port on Android
(below). Without it every call is a no-op.

A thread of its own connects and writes, so a frame never waits: the game hands it lines through a queue. A failed
connection (or a lost one) turns achievements off for the run; on Windows a busy pipe is tried again four times, a
quarter second apart. Both sides send one JSON object a line, with its kind in `t`:

| From the game | Fields | When |
|---|---|---|
| `hello` | `sdk: 1`, `console: ""`, `memory: false`, `version`, `game`? | first, on connect |
| `event` | `name`, `frame` | a trophy (below); each name once a run |
| `save_loaded` | `frame` | a save was loaded |
| `casual` | `reason` | unlocks from now on can't be Ranked |
| `presence` | `text` | what the player is doing, when it changes |

`version` is the release version, the launcher's (`launcher/Cargo.toml`, read by `shin/build.rs`). `game` is the port's id in
RecompLauncher's catalog, `open-catbox-project` (`GAME` in `achievements.rs`; v1.2.0 sent none). `frame`
counts the game's updates since start.

The launcher sends `quiet` (it shows the toasts; the game has none) and `list` (an events list has no rules for the
game to run). The game reads both and drops them, about once a second, so the pipe never fills.

**On Android** RecompLauncher's app (0.95 Beta 1) opens Open Catbox with the string extras `RECOMPLAUNCHER` = `1` and
`RL_SESSION` = `tcp:<port>:<key>`, a TCP port on 127.0.0.1 and a key made for this start. `MainActivity.kt` puts both
in the launcher's environment, as on PC. The game runs in a process of its own, so on Play the launcher writes the
session to `rl-session.txt` in the home (`start_game` in `launcher/src/lib.rs`; a start without one removes the
file). The game reads it once at start, removes it and sets `RL_SESSION` (`take_session` in `shin/src/android.rs`).
It then connects to the port and sends the key as the first line, then the same JSON lines as above
(`connect_tcp`). Tested against a stand-in for RecompLauncher's end of the channel in BlueStacks; not yet tested with
RecompLauncher itself, which opens only games its Android catalog lists (open to everyone since 2026-12-03, and listing
Open Catbox). iOS has no RecompLauncher.

## Where each message comes from

- **`event` `trophy_<id>`**: the script's `TROPHY <id>` (`adv/command/trophy.rs`; 28 calls, one with the id in a
  register), ids 1 to 29 and 33. The script decides: the side-story and "everything read" trophies are given by a
  subroutine that first checks the pieces are read. A replayed chapter gives its trophy again; the game sends each name
  once a run, and a repeat would do no harm. Ids 30 to 32 the original executable gave when a gallery opened at 100%,
  and the port does the same where each screen counts its unlocks: the Picture Box when every picture is unlocked
  (`picture_box.rs`, the original's `0x71000479a8`), the Music Box when every track is (`music_box.rs`, `0x71000300ac`),
  the Movie Box when its ten movies are (`movie_box.rs`, `0x7100087ddc`). On screen TROPHY still does nothing, as on the
  Switch.
- **`save_loaded`**: loading a slot from the save menu (story or title), Continue on the title (the auto slot), the
  quick load once confirmed, and `--load`. Roll back, the chapter jumps, the backlog's jump and the event skip move
  within the playthrough and are not loads.
- **`casual`**: `mods` when the game starts with any `--mod` (mods and story mods); `debug` with `--dev`,
  `--fast-forward-to`, `--unsafe-entry-point`, `--capture-messages` or an `--episode` other than 1; `unlock_all` when the scenario
  select's "Unlock all" is accepted.
- **`presence`**: the Discord status's text (`Scene::activity`): the piece and chapter in the story ("Episode1 Legend
  of the golden witch - Arrival at Rokkenjima"), "In the menus" with the gallery's name in one. Checked once a second
  and sent when it changes (at most once every 5 seconds), whether or not Discord status is on.

## The list, proposed

An events list (`"source": "events"`): one achievement per PS4 trophy, the event names below. The platinum (id 0,
"WHEN THEY CRY 4+") has no event; RecompLauncher's Mastered stands in for it. Points follow the PS4 grade: bronze 5,
silver 10, gold 25. Progression: the eight episodes. Win: the two endings of Episode 8, which one is seen depends on
the final choice. None is missable, since every chapter can be played again from the scenario select. No `bonus`.

The English names are project glosses of the Japanese ones, not official.

| Event | PS4 name | English (gloss) | Condition | Grade | Points | Type |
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

How the script gives them: each episode's main story, tea party and "????" give their trophy right after marking the
piece read (`SLOT <piece>, 3`); the trick ending's comes after `SSET 49, 1`. Trophies 11 to 13 come from a subroutine
called at the end of every side story (`TROPHY $a2`, with the range of pieces to check), 33 from one called at the
end of 50 chapters. Their pieces are the save's progress slots: 1 to 8 the episodes, 9 to 16 the tea parties, 17 to 24
the "????"s, 25 to 44 Tsubasa, 45 and 46 Hane, 47 and 48 Saku; slot 49 is the trick ending.

A note for testers: the Picture Box's pictures linked to a movie are unlocked when the movie plays, so skipping one
reportedly leaves a picture locked until it is watched.
