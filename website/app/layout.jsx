import { Inter } from 'next/font/google'
import { Footer, Layout, Navbar } from 'nextra-theme-docs'
import { Head } from 'nextra/components'
import Link from 'next/link'
import { getPageMap } from 'nextra/page-map'
import 'nextra-theme-docs/style.css'
import './style.css'
import { ADDRESS, REPOSITORY } from '../site'

// The typeface of the application. It is served by this site, not by Google.
const inter = Inter({ subsets: ['latin'] })

const description =
  'A free DJ application for Windows: four decks, sync, effects and recording, with the music files you already have.'

export const metadata = {
  metadataBase: new URL(ADDRESS),
  title: { default: 'looped, a free DJ application for Windows', template: '%s | looped' },
  description,
  icons: '/icon.svg',
  openGraph: { siteName: 'looped', description, images: '/share.jpg' }
}

const navbar = (
  <Navbar
    logo={
      <span className="logo">
        <img src="/icon.svg" alt="" width={28} height={28} />
        looped
      </span>
    }
    projectLink={REPOSITORY}
  />
)

const footer = (
  <Footer className="footer">
    <p>
      looped is free software, under the <a href={`${REPOSITORY}/blob/main/LICENSE`}>GPL 3.0 or later</a>.
    </p>
    <p>
      It is an independent project, not affiliated with Serato or Numark. Their names are trademarks of
      their owners.
    </p>
    <p>
      <Link href="/privacy">Privacy</Link> · <Link href="/code-signing">Code signing policy</Link>
    </p>
  </Footer>
)

export default async function RootLayout({ children }) {
  return (
    <html lang="en" dir="ltr" className={inter.className} suppressHydrationWarning>
      <Head backgroundColor={{ light: '#1b1d21', dark: '#1b1d21' }} color={{ hue: 210, saturation: 77, lightness: { light: 68, dark: 68 } }} />
      <body>
        <Layout
          navbar={navbar}
          footer={footer}
          pageMap={await getPageMap()}
          docsRepositoryBase={`${REPOSITORY}/tree/main/website`}
          // The site is dark like the application.
          darkMode={false}
          nextThemes={{ forcedTheme: 'dark', defaultTheme: 'dark' }}
          search={null}
          copyPageButton={false}
          editLink={null}
          feedback={{ content: null }}
        >
          {children}
        </Layout>
      </body>
    </html>
  )
}
