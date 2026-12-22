<script>
  let { from = $bindable(), to = $bindable(), walk = $bindable(), busy, onsearch } = $props()

  function submit(event) {
    event.preventDefault()
    onsearch()
  }
</script>

<form onsubmit={submit}>
  <label>From
    <input bind:value={from} placeholder="Carrera 27 #36-14, a place or lat,lng" required>
  </label>
  <label>To
    <input bind:value={to} placeholder="Or click the map" required>
  </label>
  <label>Walk up to {walk} m
    <input type="range" min="100" max="1500" step="100" bind:value={walk}>
  </label>
  <button disabled={busy}>{busy ? 'Searching…' : 'Find buses'}</button>
</form>

<style>
  form, label { display: flex; flex-direction: column; gap: 4px; }
  form { gap: 8px; }
  input, button { padding: 8px; font: inherit; }
</style>
