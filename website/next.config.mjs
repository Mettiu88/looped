import nextra from 'nextra'

export default nextra({})({
  // Only files: nothing runs on the server that hosts them.
  output: 'export',
  turbopack: { root: import.meta.dirname }
})
