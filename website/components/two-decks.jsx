'use client'

import { useEffect, useRef, useState } from 'react'

const BASS = 'rgb(110 70 220)'
const MIDS = 'rgb(235 130 40)'
const TREBLE = 'rgb(255 240 170)'
const A_BPM = 124
const B_BPM = 121
// Seconds that B takes to come in time.
const CATCH_UP = 0.6

// Always the same number for the same beat: the drawing must not flicker.
const chance = n => {
  const x = Math.sin(n * 127.1) * 43758.5453
  return x - Math.floor(x)
}

// Height of bass, mids and treble at a point of an invented track, measured in beats.
function heights(beat, track) {
  const whole = Math.floor(beat)
  const part = beat - whole
  const quarter = Math.floor(beat * 4)
  const grain = 0.75 + 0.25 * chance(Math.floor(beat * 60) + track)
  const kick = Math.exp(-part * 5)
  const notes = (0.22 + 0.22 * chance(quarter + track * 31)) * Math.exp(-(beat * 4 - quarter) * 0.8)
  const hat = part >= 0.5 ? 0.24 * Math.exp(-(part - 0.5) * 16) : 0.1 * Math.exp(-part * 30)
  return [kick * 0.92 * grain, (notes + 0.06) * grain, hat * grain]
}

function draw(canvas, position, bpm, track) {
  const ratio = window.devicePixelRatio || 1
  const width = canvas.clientWidth
  const height = canvas.clientHeight
  if (canvas.width !== Math.round(width * ratio) || canvas.height !== Math.round(height * ratio)) {
    canvas.width = Math.round(width * ratio)
    canvas.height = Math.round(height * ratio)
  }
  const pen = canvas.getContext('2d')
  pen.setTransform(ratio, 0, 0, ratio, 0, 0)
  pen.clearRect(0, 0, width, height)
  const middle = width / 2
  // Both decks have the same seconds across, like in the application.
  const beatWidth = (width / Math.min(8, Math.max(3.5, width / 130))) * (60 / bpm)

  const first = Math.ceil(position - middle / beatWidth)
  for (let beat = first; beat <= position + middle / beatWidth; beat++) {
    pen.fillStyle = beat % 4 === 0 ? 'rgb(200 60 60 / .9)' : 'rgb(255 255 255 / .28)'
    pen.fillRect(middle + (beat - position) * beatWidth, 0, 1, height)
  }
  const columns = [[], [], []]
  for (let x = 0; x < width; x += 1.5) {
    heights(position + (x - middle) / beatWidth, track).forEach((h, band) => columns[band].push([x, h]))
  }
  ;[BASS, MIDS, TREBLE].forEach((colour, band) => {
    pen.fillStyle = colour
    for (const [x, h] of columns[band]) pen.fillRect(x, (height * (1 - h)) / 2, 1.5, height * h)
  })
  pen.fillStyle = '#fff'
  pen.fillRect(middle - 1, 0, 2, height)
}

const apart = decks => {
  const distance = decks.b - decks.a
  return distance - Math.round(distance)
}

export function TwoDecks() {
  const top = useRef(null)
  const bottom = useRef(null)
  const decks = useRef({ a: 16, b: 16.38, bpm: B_BPM, catching: null })
  const refresh = useRef(() => {})
  const [synced, setSynced] = useState(false)

  useEffect(() => {
    const still = window.matchMedia('(prefers-reduced-motion: reduce)')
    let frame = 0
    let before = 0
    let visible = false

    const paint = () => {
      draw(top.current, decks.current.a, A_BPM, 1)
      draw(bottom.current, decks.current.b, decks.current.bpm, 2)
    }
    const step = now => {
      const d = decks.current
      const seconds = Math.min(0.1, (now - before) / 1000)
      before = now
      d.a += (seconds * A_BPM) / 60
      if (d.catching) {
        d.catching.done = Math.min(1, d.catching.done + seconds / CATCH_UP)
        const left = (1 - d.catching.done) ** 3
        d.bpm = A_BPM + (d.catching.bpm - A_BPM) * left
        d.b = d.a + d.catching.beats + d.catching.apart * left
      } else {
        d.b += (seconds * d.bpm) / 60
      }
      paint()
      frame = requestAnimationFrame(step)
    }
    const update = () => {
      cancelAnimationFrame(frame)
      if (visible && !still.matches) {
        before = performance.now()
        frame = requestAnimationFrame(step)
      } else {
        // Who does not want movement sees the result at once.
        const d = decks.current
        if (d.catching && still.matches) {
          d.bpm = A_BPM
          d.b = d.a + d.catching.beats
          d.catching.done = 1
        }
        paint()
      }
    }
    refresh.current = update
    const seen = new IntersectionObserver(([entry]) => {
      visible = entry.isIntersecting
      update()
    })
    seen.observe(top.current)
    const size = new ResizeObserver(paint)
    size.observe(top.current)
    still.addEventListener('change', update)
    return () => {
      cancelAnimationFrame(frame)
      seen.disconnect()
      size.disconnect()
      still.removeEventListener('change', update)
    }
  }, [])

  const press = () => {
    const d = decks.current
    if (synced) {
      d.catching = null
      d.bpm = B_BPM
      d.b += 0.38
    } else {
      d.catching = { done: 0, bpm: d.bpm, apart: apart(d), beats: Math.round(d.b - d.a) }
    }
    setSynced(!synced)
    refresh.current()
  }

  return (
    <figure className="two-decks">
      <div className="deck a">
        <span>A</span>
        <canvas ref={top} aria-hidden="true" />
      </div>
      <div className="deck b">
        <span>B</span>
        <canvas ref={bottom} aria-hidden="true" />
      </div>
      <figcaption>
        <button type="button" onClick={press}>
          {synced ? 'Undo' : 'Sync B'}
        </button>
        <span aria-live="polite">
          {synced
            ? 'In time: both decks at 124 BPM, and the beats line up.'
            : 'A plays at 124 BPM, B at 121: the beats drift apart. Press Sync.'}
        </span>
      </figcaption>
    </figure>
  )
}
