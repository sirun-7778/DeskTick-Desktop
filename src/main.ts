import { createApp } from "vue";
import { createPinia } from "pinia";
import App from "./App.vue";
import "./style.css";
import "./themes/obsidian.css";
import "./themes/braun.css";
import "./themes/night-focus.css";

createApp(App).use(createPinia()).mount("#app");
