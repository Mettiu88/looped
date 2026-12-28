// A part of the window. Its width is the one it has in the application.
export const Shot = ({ file, width, height, alt }) => (
  <img className="part" src={`/${file}.webp`} width={width} height={height} alt={alt} style={{ width }} />
)
