<script setup lang="ts">
const { data } = await useFetch("/api/hello");
const count = ref(0);
</script>

<template>
  <main>
    <h1>{{ data?.message }}</h1>
    <button type="button" @click="count += 1">Clicked {{ count }} times</button>
  </main>
</template>
