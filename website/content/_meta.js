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
  // No dates: they come from the history, which is cut where the site is built.
  guide: { title: 'Guide', type: 'page', theme: { timestamp: false } },
  'whats-new': {
    title: "What's new",
    type: 'page',
    theme: { sidebar: false, breadcrumb: false, pagination: false, timestamp: false, copyPage: false }
  }
}
