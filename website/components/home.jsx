import Link from 'next/link'
import { DOWNLOAD, REPOSITORY } from '../site'
import { TwoDecks } from './two-decks'

const Part = ({ file, width, height, alt }) => (
  <img className="part" src={`/${file}.webp`} width={width} height={height} alt={alt} loading="lazy" />
)

const Download = () => (
  <div className="get">
    <a className="download" href={DOWNLOAD}>
      Download for Windows
    </a>
    <span>Windows 10 or 11, 64 bit. Free, with its source code.</span>
  </div>
)

export const Home = () => (
  <div className="home">
    <header className="opening">
      <h1>Two tracks, one beat</h1>
      <p>
        looped is a DJ application for Windows. It mixes the music files you already have, on up to four
        decks, with a mouse or with a console.
      </p>
      <Download />
      <p className="next">
        New to mixing? Start from <Link href="/guide/first-mix">your first mix</Link>.
      </p>
    </header>

    <TwoDecks />

    <section className="whole">
      <h2>Everything in one window</h2>
      <p>
        Waveforms at the top, decks and mixer in the middle, your library below. What belongs to a deck has
        its colour, so in the dark you know what you are touching.
      </p>
      <img
        className="part"
        src="/window.webp"
        width={1400}
        height={1080}
        alt="The looped window: two scrolling waveforms, two tracks with their pads, the sampler, the decks with their jog wheels, the mixer with the effects, and the library"
      />
    </section>

    <section className="detail">
      <div>
        <h2>Jump and repeat in time</h2>
        <p>
          Each track keeps eight hot cues, with names and colours. Loops go from a quarter of a beat to 32
          beats, and with rolls and beat jump they stay on the beat.
        </p>
      </div>
      <Part file="window-pads" width={580} height={168} alt="Deck A: title, time left, key, BPM and eight pads" />
    </section>

    <section className="detail">
      <div>
        <h2>Shape the sound</h2>
        <p>
          Equaliser, filter and volume for each deck, and six effects that follow the tempo. Key lock keeps
          the pitch while you change speed, and quiet tracks play as loud as the others.
        </p>
      </div>
      <Part file="window-mixer" width={728} height={340} alt="The mixer, with the six effects and the crossfader in the middle" />
    </section>

    <section className="detail wide">
      <div>
        <h2>Scratch with a mouse</h2>
        <p>
          Turn the jog wheels with one hand and cut the sound from the keyboard with the other. The most used
          controls have a <Link href="/guide/keyboard">key</Link>, and you can choose which. On a small
          screen without the wheels, you scratch on the waveform.
        </p>
      </div>
      <Part file="window-wheels" width={968} height={340} alt="The two jog wheels with their Scratch buttons, and the mixer between them" />
    </section>

    <section className="detail wide">
      <div>
        <h2>Find the next track</h2>
        <p>
          Recognise a track by its cover, and see where it is quiet or full. Hear it in the headphones before you load it. Give your favourites up to five stars. Search while you type, line up what comes next, and see what you already played. <b>Matches</b>{' '}
          leaves only the tracks that go well with the one playing, by tempo and key.
        </p>
      </div>
      <Part file="window-library" width={1400} height={238} alt="The library, with playlists, and cover, wave, BPM, key and rating of each track" />
    </section>

    <section className="facts">
      <div>
        <h2>With a console</h2>
        <p>
          The Numark Mixtrack Platinum FX works in full: jog wheels, scratching, pads, lights and screens.
          The Mixtrack Pro FX is supported too, but nobody has tried it on a real one yet.
          Other consoles work as sound cards for now, not with their controls.
        </p>
      </div>
      <div>
        <h2>With your music</h2>
        <p>
          MP3, WAV, AIFF, FLAC and M4A. If you use Serato DJ, your crates, cues and loops are already there.
          looped only reads your files: it never changes them.
        </p>
      </div>
      <div>
        <h2>With nobody watching</h2>
        <p>
          No account, and nothing is collected. looped goes online only to ask GitHub for a new version, and
          you can turn that off. More in the <Link href="/privacy">privacy page</Link>.
        </p>
      </div>
    </section>

    <section className="ending">
      <h2>Try it at home first</h2>
      <p>looped is young. Mix with it for a few evenings before you take it to a night in public.</p>
      <Download />
      <div className="warning">
        <h3>Windows may show a warning</h3>
        <p>
          The installer is not signed yet, so Windows may say that it does not know who made it. In that case press <b>More info</b>, then{' '}
          <b>Run anyway</b>. If you prefer, <a href={`${REPOSITORY}#build-it`}>build it from the source</a>.
        </p>
        <p>
          We are asking the SignPath Foundation to sign it: see the <Link href="/code-signing">code signing policy</Link>.
        </p>
      </div>
    </section>
  </div>
)
