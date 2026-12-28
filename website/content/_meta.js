export default {
  index: {
    title: 'Home',
    type: 'page',
    display: 'hidden',
    theme: {
      layout: 'full',
      sidebar: false,
      toc: false,
      breadcrumb: false,
      pagination: false,
      timestamp: false,
      copyPage: false
    }
  },
  guide: { title: 'Guide', type: 'page' },
  'whats-new': {
    title: "What's new",
    type: 'page',
    theme: { sidebar: false, breadcrumb: false, pagination: false, timestamp: false, copyPage: false }
  }
}
