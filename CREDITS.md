# Credits

## shin

The Open Catbox Project is built on **[shin](https://github.com/DCNick3/shin)**, the open-source re-implementation of
Entergram's visual-novel engine created by **DCNick3**. Its engine, data-format libraries (`shin-core`) and tools
(`sdu`) are the foundation everything here builds on; this project would not exist without them.

The code was imported from shin's `master` branch at commit `2405086` (December 2025), the result of three years of
work (October 2022 to December 2025). Contributors, as they appear in shin's history:

- Nikita Strygin
- ⭐️NINIKA⭐️
- Nickie S
- Neurochitin
- meew0
- xmoe

Thank you, all of you.

## Open Catbox Project

- TruEKami

Open Catbox's name and icons are set in Cinzel (by Natanael Gama, SIL OFL). Anyone who wishes to make a better
look for the project is encouraged and welcome to.

## The English translations

The port is made to play either of two English translations of *Umineko: The Symphony of Catbox and Dreams*. Both
were made for the Switch release, not for Open Catbox, and neither is part of this repository. The launcher downloads
them from their authors when the game is set up. Please don't contact their authors for help with Open Catbox.

- **[umineko-catbox-english](https://github.com/andOlga/umineko-catbox-english)** by **andOlga** and its
  contributors, who are credited in the [patch's own README](https://github.com/andOlga/umineko-catbox-english#credits).
  That README allows, and encourages, re-hosting or mirroring its downloads as long as they link back to the canonical
  URL; wherever this project offers or mirrors the patch, it does so with that permission and always links back to
  <https://github.com/andOlga/umineko-catbox-english>.
- **[Catbox X](https://github.com/Foxdear/umineko-catbox-X-english)** by **Foxdear**, a revision of the above. It is
  downloaded from its author's releases only and is not part of this project.

## The Simplified Chinese translation

**[SNSTeam (日不落汉化组)](https://github.com/Umineko-Project-CN/umineko-catbox-chinese)** made the Switch translation.
The launcher downloads Basic or Restored from [the team's public folder](https://www.snsteam.club/download/saku/).
Players can also import a local copy. Please direct questions about Open Catbox to this project.

## References

The launcher reads the Switch dump with its own code (`launcher/src/nx/`). The formats were worked out from
[switchbrew](https://switchbrew.org/) and from [hactool](https://github.com/SciresM/hactool) by SciresM (ISC
licence) and LibHac by Alex Barney, which document the NCA, PFS0, RomFS and BKTR (patch) structures.

## winit

`third_party/winit` is a copy of [winit](https://github.com/rust-windowing/winit) 0.30.9 by its contributors
(Apache-2.0, its `LICENSE` kept beside it), with small changes for Android and iOS listed in its `PATCHED.md`.

## Recomp Achievements

The game reports achievements to [RecompLauncher](https://recomplauncher.com) over the channel described by
[Recomp Achievements](https://github.com/elripalda/RecompAchievements) by Ripalda (`shin/src/achievements.rs`, written
in Rust for this project; none of its library is included). Its license, the Recomp Achievements License 1.0, is in
`third_party/recomp-achievements/LICENSE`.

## SDL

On Windows, Linux and macOS the game reads controllers through [SDL3](https://www.libsdl.org/) by Sam Lantinga and
its contributors (zlib licence), built into the game.

## Fonts

The port's own menu texts use [Gelasio](https://github.com/SorkinType/Gelasio) by Eben Sorkin and
[Cinzel](https://github.com/NDISCOVER/Cinzel) by Natanael Gama (`shin/fonts`); the launcher and the website use Cinzel
and [Cormorant Garamond](https://github.com/CatharsisFonts/Cormorant) by Christian Thalmann and
[Shippori Mincho B1](https://github.com/fontdasu/ShipporiMincho) by the Shippori Mincho Project Authors, cut to the
characters used (`launcher/ui/fonts`). All are under the SIL Open Font License 1.1.

## The game

*Umineko no Naku Koro ni* is by **07th Expansion**; the Switch release this port runs is by **Entergram**.

## License

shin is licensed under the Mozilla Public License 2.0, and so is this project (see [LICENSE](LICENSE)): files from
shin keep that license, and changes to them and new files in this repository are released under it too.

The licences of every library and font the port is built with are in
[`launcher/ui/THIRD-PARTY-NOTICES.txt`](launcher/ui/THIRD-PARTY-NOTICES.txt), which the launcher shows under About and
the sdu downloads carry. `launcher/scripts/notices.ps1` rewrites it (cargo-about, `about.toml`).
