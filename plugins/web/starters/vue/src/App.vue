<script setup lang="ts">
import { ref } from "vue";

const count = ref(0);
</script>

<template>
  <main>
    <h1>Hello</h1>
    <button type="button" @click="count += 1">Clicked {{ count }} times</button>
  </main>
</template>

<style scoped>
h1 {
  margin-top: 0;
}
</style>
