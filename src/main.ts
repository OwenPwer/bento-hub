import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { mountMainView } from "./main-view";
import { mountMenuView } from "./menu-view";

function currentLabel(): string {
  try {
    return getCurrentWebviewWindow().label;
  } catch {
    // Plain browser preview (`npm run dev` outside Tauri): fall back to the main view.
    return "main";
  }
}

function bootstrap(): void {
  const app = document.getElementById("app");
  if (!app) {
    return;
  }
  const label = currentLabel();
  document.documentElement.dataset.window = label;
  document.body.classList.add(label === "menu" ? "is-menu" : "is-main");

  if (label === "menu") {
    void mountMenuView(app);
  } else {
    void mountMainView(app);
  }
}

bootstrap();
