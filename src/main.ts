import { mount } from "svelte";
import App from "./App.svelte";
import "@fontsource-variable/inter";
import "@fontsource-variable/figtree";
import "./app.css";

mount(App, { target: document.getElementById("app")! });
