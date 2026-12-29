import { generateStaticParamsFor, importPage } from 'nextra/pages'
import { useMDXComponents } from '../../mdx-components'

export const generateStaticParams = generateStaticParamsFor('mdxPath')

export async function generateMetadata({ params }) {
  const { mdxPath } = await params
  const { metadata } = await importPage(mdxPath)
  // The home page is the site itself: no "| looped" after its title.
  return mdxPath ? metadata : { ...metadata, title: { absolute: metadata.title } }
}

const { wrapper: Wrapper } = useMDXComponents()

export default async function Page(props) {
  const params = await props.params
  const { default: Content, ...page } = await importPage(params.mdxPath)
  return (
    <Wrapper {...page}>
      <Content {...props} params={params} />
    </Wrapper>
  )
}
