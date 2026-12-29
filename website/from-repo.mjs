// Brings here what the rest of the repository already has, so that nothing is written twice:
// the icon, the picture of the window and the changelog.
import { copyFile, mkdir, readFile, writeFile } from 'node:fs/promises'
import sharp from 'sharp'

const repo = new URL('../', import.meta.url)
const here = new URL('./', import.meta.url)
const picture = await readFile(new URL('docs/images/window.png', repo))

await mkdir(new URL('public/', here), { recursive: true })
await copyFile(new URL('crates/looped/icon/looped.svg', repo), new URL('public/icon.svg', here))

// Parts of the window, measured on its size of 1160 x 1080 points.
const parts = {
  window: [0, 0, 1160, 1080],
  'window-top': [0, 0, 1160, 44],
  'window-waveforms': [0, 46, 1160, 168],
  'window-deck': [0, 502, 216, 340],
  'window-sampler': [0, 390, 1160, 110],
  'window-effects': [444, 508, 272, 272],
  'window-pads': [0, 216, 580, 168],
  'window-mixer': [216, 502, 728, 340],
  'window-library': [0, 842, 1160, 238]
}
const { width } = await sharp(picture).metadata()
const scale = width / 1160
const cut = ([left, top, width, height]) =>
  sharp(picture).extract({
    left: Math.round(left * scale),
    top: Math.round(top * scale),
    width: Math.round(width * scale),
    height: Math.round(height * scale)
  })
for (const [name, part] of Object.entries(parts)) {
  const file = await cut(part).webp({ quality: 88 }).toBuffer()
  await writeFile(new URL(`public/${name}.webp`, here), file)
}
// Other pictures, of single parts.
for (const name of ['four-decks', 'grid', 'sounds']) {
  const file = await sharp(await readFile(new URL(`docs/images/${name}.png`, repo))).webp({ quality: 88 }).toBuffer()
  await writeFile(new URL(`public/${name}.webp`, here), file)
}
// What other sites show next to a link to this one.
await writeFile(
  new URL('public/share.jpg', here),
  await cut([0, 0, 1160, 609]).resize(1200, 630).jpeg({ quality: 88 }).toBuffer()
)

const changes = await readFile(new URL('CHANGELOG.md', repo), 'utf8')
await writeFile(
  new URL('content/whats-new.md', here),
  changes
    .replace(/^# Changelog$/m, "# What's new")
    // Not in the version that can be downloaded yet.
    .replace(/^## Unreleased$[\s\S]*?(?=^## )/m, '')
)
