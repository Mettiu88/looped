// Brings here what the rest of the repository already has, so that nothing is written twice:
// the icon, the pictures of the window and the changelog.
import { copyFile, mkdir, readFile, writeFile } from 'node:fs/promises'
import sharp from 'sharp'

const repo = new URL('../', import.meta.url)
const here = new URL('./', import.meta.url)

await mkdir(new URL('public/', here), { recursive: true })
await copyFile(new URL('crates/looped/icon/looped.svg', repo), new URL('public/icon.svg', here))

// Parts of the window, in points: left, top, width and height. The wide one has the jog wheels, in
// the narrow one the parts are smaller and can be read in the guide.
const wide = {
  window: [0, 0, 1400, 1080],
  'window-wheels': [216, 502, 968, 340],
  'window-library': [0, 842, 1400, 238]
}
const narrow = {
  'window-top': [0, 0, 1160, 44],
  'window-waveforms': [0, 46, 1160, 168],
  'window-deck': [0, 502, 216, 340],
  'window-sampler': [0, 390, 1160, 110],
  'window-effects': [444, 508, 272, 272],
  'window-pads': [0, 216, 580, 168],
  'window-mixer': [216, 502, 728, 340]
}
// The pictures have two pixels for each point.
const scale = 2
const cut = async (file, [left, top, width, height]) =>
  sharp(await readFile(new URL(`docs/images/${file}.png`, repo))).extract({
    left: Math.round(left * scale),
    top: Math.round(top * scale),
    width: Math.round(width * scale),
    height: Math.round(height * scale)
  })
for (const [picture, parts] of [['window', wide], ['narrow-window', narrow]]) {
  for (const [name, part] of Object.entries(parts)) {
    const file = await (await cut(picture, part)).webp({ quality: 88 }).toBuffer()
    await writeFile(new URL(`public/${name}.webp`, here), file)
  }
}
// Other pictures, of single parts.
for (const name of ['four-decks', 'grid', 'keys', 'sounds']) {
  const file = await sharp(await readFile(new URL(`docs/images/${name}.png`, repo))).webp({ quality: 88 }).toBuffer()
  await writeFile(new URL(`public/${name}.webp`, here), file)
}
// What other sites show next to a link to this one.
await writeFile(
  new URL('public/share.jpg', here),
  await (await cut('window', [0, 0, 1400, 735])).resize(1200, 630).jpeg({ quality: 88 }).toBuffer()
)

const changes = await readFile(new URL('CHANGELOG.md', repo), 'utf8')
await writeFile(
  new URL('content/whats-new.md', here),
  changes
    .replace(/^# Changelog$/m, "# What's new")
    // Not in the version that can be downloaded yet.
    .replace(/^## Unreleased$[\s\S]*?(?=^## )/m, '')
)
