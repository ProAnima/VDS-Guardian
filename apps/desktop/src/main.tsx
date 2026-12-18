import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { resolveLocale } from "./i18n";
import { applyDocumentPreferences, getInitialLanguage, readTheme, resolveTheme, storageKeys, systemLanguages } from "./shared/preferences";
import "./brand/proanima.css";
import "./brand/proanima-motion.css";
import "./styles/tokens.css";
import "./styles/shell.css";
import "./styles/dashboard.css";
import "./styles/workspace.css";
import "./styles/tooltip.css";
import "./styles/settings.css";

const root = document.getElementById("root");
const initialTheme = readTheme(localStorage.getItem(storageKeys.theme));
applyDocumentPreferences(resolveLocale(getInitialLanguage(), systemLanguages()), resolveTheme(initialTheme, matchMedia("(prefers-color-scheme: dark)").matches));

if (root) {
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
