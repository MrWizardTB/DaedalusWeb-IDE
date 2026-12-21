<script lang="ts">
  let count = $state(0);
</script>

<main>
  <h1>Hello</h1>
  <button type="button" onclick={() => (count += 1)}>
    Clicked {count} times
  </button>
</main>

<style>
  h1 {
    margin-top: 0;
  }
</style>
