<script>
  import { getPlace } from './bootstrapRouter.js'
  import { getPosition } from './position.js'

  let { from = $bindable(), to = $bindable(), walk = $bindable(), busy, onsearch } = $props()

  function submit(event) {
    event.preventDefault()
    onsearch()
  }

  let locating = $state(false)
  let problem = $state('')
  let here = $state.raw(null) // { place: "lat,lng", label, accuracy }

  // `from` keeps the exact coordinates, the address is only shown: it is the nearest corner
  async function useMyLocation() {
    locating = true
    problem = ''
    try {
      const { latitude, longitude, accuracy } = await getPosition()

      console.log("Using user location")

      const place = `${latitude.toFixed(5)},${longitude.toFixed(5)}`
      const { label } = await getPlace(place)
      here = { place, label, accuracy: Math.round(accuracy) }
      from = place
    } catch (failure) {
      problem = failure.message
    }
    locating = false
  }
</script>

<form onsubmit={submit}>
  <label>From
    <input bind:value={from} placeholder="Carrera 27 #36-14, a place or lat,lng" required>
  </label>
  <button type="button" disabled={locating} onclick={useMyLocation}>
    {locating ? 'Locating…' : 'Use my location'}
  </button>
  {#if problem}<p class="error" role="alert">{problem}</p>{/if}
  {#if here && here.place === from}<p>Near {here.label} (±{here.accuracy} m)</p>{/if}
  <label>To
    <input bind:value={to} placeholder="An address, a place or lat,lng" required>
  </label>
  <label>Walk up to {walk} m
    <input type="range" min="100" max="1500" step="100" bind:value={walk}>
  </label>
  <button disabled={busy}>{busy ? 'Searching…' : 'Find buses'}</button>
</form>

<style>
  form, label { display: flex; flex-direction: column; gap: 4px; }
  form { gap: 8px; }
  p { margin: 0; }
  .error { color: #c00; }
  input, button { padding: 8px; font: inherit; }
</style>
