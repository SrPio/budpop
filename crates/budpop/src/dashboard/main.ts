import { createApp } from "vue";
import "../shared/base.css";
import { initLanguage } from "../shared/i18n";
import DashboardApp from "./DashboardApp.vue";

initLanguage().then(() => createApp(DashboardApp).mount("#app"));
