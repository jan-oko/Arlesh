import React from "react";
import ReactDOM from "react-dom/client";
import "./i18n/index";
import { isReplyWindowLabel } from "@/api/reply-window";
import { currentWindowLabel } from "@/api/window-label";
import { loadRuleTables } from "@/api/rules";

function render(node: React.ReactNode): void {
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>{node}</React.StrictMode>,
  );
}

// Each is loaded on its own, so a reply window brings in none of the board's stores.
if (isReplyWindowLabel(currentWindowLabel())) {
  void import("@/components/ReplyWindow/ReplyWindow").then(({ default: ReplyWindow }) => render(<ReplyWindow />));
} else {
  // The rule tables are read once, before the first render, so no rule call ever waits on them.
  void Promise.all([import("./App"), loadRuleTables()]).then(([{ default: App }]) => render(<App />));
}
