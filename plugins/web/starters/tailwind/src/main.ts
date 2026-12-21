import "./style.css";

const app = document.querySelector<HTMLDivElement>("#app");
if (!app) throw new Error("The page has no #app");

app.innerHTML = `
  <main class="mx-auto mt-16 max-w-xl px-4">
    <h1 class="text-4xl font-semibold">Hello</h1>
    <button type="button" class="mt-6 rounded-md bg-brand px-4 py-2 text-white hover:opacity-90">Click me</button>
  </main>
`;

const button = app.querySelector("button");
let count = 0;

button?.addEventListener("click", () => {
  count += 1;
  button.textContent = `Clicked ${count} times`;
});
