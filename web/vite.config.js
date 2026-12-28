import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig, loadEnv } from 'vite'

export default defineConfig(({ mode }) => {
    // Same `.env` as compose, the variables of the shell win over it
    const { API_PORT = '8080', API_URL = `http://127.0.0.1:${API_PORT}` } =
        loadEnv(mode, `${import.meta.dirname}/..`, 'API_')

    // The API is `finder serve`. Proxying it keeps the page and the API on one origin
    const api = { '/api': API_URL }

    return {
        plugins: [svelte()],
        server: { proxy: api },
        preview: { proxy: api },
    }
})
