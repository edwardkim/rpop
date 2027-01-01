import { defineConfig } from 'vite';

export default defineConfig(({ mode }) => ({
  // Pages can live at /<repository>/, a custom domain or a preview subpath.
  base: mode === 'pages' ? './' : '/',
  publicDir: mode === 'pages' ? false : 'public',
  server: {
    port: 5173,
    fs: {
      allow: ['..'],
    },
  },
  build: {
    target: 'es2022',
    outDir: mode === 'pages' ? 'dist-pages' : 'dist',
    // Verify the bundle in memory without packaging any locally staged assets.
    copyPublicDir: mode !== 'check',
    write: mode !== 'check',
  },
}));
