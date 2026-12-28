import React from "react";
import ReactDOM from "react-dom/client";
import { RouterProvider } from "@tanstack/react-router";
import "./index.css";
import { ErrorBoundary } from "./components/layout/ErrorBoundary";
import { appTheme } from "./lib/theme";
import { Providers } from "./app/providers";
import { router } from "./app/router";

// Theme init BEFORE mount (P3-2): the singleton paints the stored preference
// (light/dark manual) or follows the OS (system/absent) before React renders,
// so there is no theme flash. daud01-temas.spec.ts sets `vanta-theme` via
// addInitScript and main reads it here.
appTheme();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {/* P1-6a: a render throw anywhere must not white-screen the window. */}
    <ErrorBoundary>
      {/* P3-4: QueryClient for the entity data layer. */}
      <Providers>
        {/* P3-3: single-route tree — the surface travels in validated search
            params, so the shell never remounts on navigation. */}
        <RouterProvider router={router} />
      </Providers>
    </ErrorBoundary>
  </React.StrictMode>,
);
