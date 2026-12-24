import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'

// The API is `finder serve`. Proxying it keeps the page and the API on one origin
const api = { '/api': process.env.API_URL ?? 'http://127.0.0.1:8080' }

export default defineConfig({
    plugins: [svelte()],
    server: { proxy: api },
    preview: { proxy: api },
})
