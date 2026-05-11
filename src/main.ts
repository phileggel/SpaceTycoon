import App from "@/shell/App.svelte";
import "./styles/index.css";
import { mount } from "svelte";

const root = document.getElementById("root");
if (!root) throw new Error("Root element not found");

mount(App, { target: root });
