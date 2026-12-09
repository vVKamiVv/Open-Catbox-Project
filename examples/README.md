# Example mod

`example-mod/` is a mod for Open Catbox, made only from this project's own art and words (no game files). The
website offers it zipped as `example-mod.zip` (built by `.github/workflows/pages.yml`); the guide is
`site/modding.html`.

- `mod.json`: its name, author, version and description, as the launcher's Mods page shows them.
- `title/logo.png`: replaces the `logo` texture of `/title.txa`, the title screen's logo (1014×360, as the game's).
- `text.tsv`: changes line 110, the second line of Episode 1.

`title/logo.png` is drawn from `logo-wings.svg` (the first launcher icon's wings) and the launcher's fonts with
ImageMagick 7, from this folder. The fonts ship as WOFF2, which ImageMagick can't read, so they are unpacked to TTF
first (`pip install fonttools brotli`):

```powershell
$f="$env:TEMP/catbox-fonts" -replace "\\", "/"; New-Item -ItemType Directory -Force $f | Out-Null
foreach ($n in "Cinzel", "CormorantGaramond-Italic") {
  python -m fontTools.ttLib.woff2 decompress -o "$f/$n.ttf" "../launcher/ui/fonts/$n.woff2" }
magick -size 1014x360 xc:none `( -background none logo-wings.svg -resize 330x290 `) -gravity west -geometry +4+0 -composite +gravity `
  -font "$f/Cinzel.ttf" -pointsize 84 -stroke "#2a0d16" -strokewidth 10 -fill "#2a0d16" -annotate +350+182 "Open Catbox" `
  -stroke none -fill "#f7e3a6" -annotate +350+182 "Open Catbox" `
  -font "$f/CormorantGaramond-Italic.ttf" -pointsize 68 -stroke "#2a0d16" -strokewidth 8 -fill "#2a0d16" -annotate +356+266 "an example mod" `
  -stroke none -fill "#e2b65a" -annotate +356+266 "an example mod" `
  -depth 8 -strip -define png:compression-level=9 example-mod/title/logo.png
```

Checked on 2026-11-29 with the English script: the title screen shows the logo, and line 110 the new text.
