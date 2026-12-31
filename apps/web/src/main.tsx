import { createRoot } from "react-dom/client";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import {
  createHashHistory,
  createRootRoute,
  createRouter,
  RouterProvider,
} from "@tanstack/react-router";
import { ThemeProvider } from "@/components/theme-provider";
import { Workspace } from "@/features/downloads/components/workspace";
import { getFreshnessPolicy } from "@/lib/query-freshness";
import { applyThemeSettings, loadThemeSettings } from "@/lib/theme";
import "@/styles/app.css";

applyThemeSettings(loadThemeSettings());

const queryClient = new QueryClient({
  defaultOptions: { queries: { ...getFreshnessPolicy("STANDARD"), retry: false } },
});
const routeTree = createRootRoute({ component: Workspace });
const router = createRouter({ routeTree, history: createHashHistory() });

createRoot(document.getElementById("root")!).render(
  <QueryClientProvider client={queryClient}>
    <ThemeProvider>
      <RouterProvider router={router} />
    </ThemeProvider>
  </QueryClientProvider>,
);
