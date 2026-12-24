import type { NextConfig } from 'next';

const isBuild = process.env.NODE_ENV === 'production';

const nextConfig: NextConfig = {
  devIndicators: false,
  outputFileTracingRoot: process.cwd(),
  ...(isBuild ? { output: 'export' as const } : {
    async rewrites() {
      return [
        { source: '/docs', destination: '/docs/index.html' },
        { source: '/docs/:path((?:guides|overview|security|reference)/[^/]+)', destination: '/docs/:path/index.html' },
      ];
    },
  }),
  distDir: process.env.NEXT_DIST_DIR || (isBuild ? '.next-build' : '.next-dev'),
  images: {
    unoptimized: true,
  },
};

export default nextConfig;
