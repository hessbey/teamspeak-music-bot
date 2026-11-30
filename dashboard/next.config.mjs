/** The dashboard is exported as static files, embedded into the bot binary. */
const config = {
  output: 'export',
  reactStrictMode: true,
  images: { unoptimized: true },
  trailingSlash: false,
  // Bundle all CSS (global + CSS Modules of every page) into a single file, loaded through a
  // <link> from the first page on. Otherwise, on client-side navigation, Next.js injects the next
  // page's CSS into <style> tags, which the Content Security Policy (style-src 'self') rejects:
  // the page would render unstyled.
  webpack(cfg, { isServer, dev }) {
    if (!isServer && !dev && cfg.optimization?.splitChunks) {
      cfg.optimization.splitChunks.cacheGroups = {
        ...cfg.optimization.splitChunks.cacheGroups,
        styles: { name: 'styles', type: 'css/mini-extract', chunks: 'all', enforce: true, priority: 100 },
      };
    }
    return cfg;
  },
};
export default config;
