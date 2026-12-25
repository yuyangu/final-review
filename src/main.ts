import "./style.css";
import { initApp } from "./app";

if (/Android/i.test(navigator.userAgent)) {
  document.documentElement.classList.add("is-android");
}

void initApp();
