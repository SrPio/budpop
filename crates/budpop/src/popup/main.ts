import { createApp } from "vue";
import "../shared/base.css";
import { initLanguage } from "../shared/i18n";
import PopupApp from "./PopupApp.vue";

initLanguage().then(() => createApp(PopupApp).mount("#app"));
