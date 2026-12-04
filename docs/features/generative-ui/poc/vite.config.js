import { defineConfig } from 'vite';
export default defineConfig({ build: { outDir: 'dist', rollupOptions: { input: { gptvis: 'gptvis.html', vega: 'vega.html', vega2: 'vega2.html' } } } });
