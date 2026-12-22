import { RouterProvider } from "@tanstack/react-router";
import { createRoot } from "react-dom/client";
import { getRouter } from "./router";

import "./index.css";
import { StrictMode } from "react";
import { ThemeProvider } from "./components/theme-provider";

const router = getRouter();

createRoot(document.getElementById("app")!).render(
  <StrictMode>
    <ThemeProvider>
      <RouterProvider router={router} />
    </ThemeProvider>
  </StrictMode>
);
