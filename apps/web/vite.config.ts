import path from "node:path";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig, lazyPlugins } from "vite-plus";

export default defineConfig({
  plugins: lazyPlugins(() => [react(), tailwindcss()]),
  resolve: {
    alias: {
      "@": path.resolve(import.meta.dirname, "./src"),
    },
  },
  build: {
    rolldownOptions: {
      output: {
        codeSplitting: {
          groups: [
            { name: "react-vendor", test: /node_modules[\\/](react|react-dom|scheduler)[\\/]/ },
            { name: "tanstack-vendor", test: /node_modules[\\/]@tanstack[\\/]/ },
            { name: "radix-vendor", test: /node_modules[\\/](radix-ui|@radix-ui)[\\/]/ },
            { name: "icons-vendor", test: /node_modules[\\/]lucide-react[\\/]/ },
          ],
        },
      },
    },
  },
  fmt: { ignorePatterns: ["AGENTS.md", "DESIGN.md"] },
  lint: {
    plugins: ["react", "typescript", "oxc"],
    options: { typeAware: true, typeCheck: true },
    rules: { "react/rules-of-hooks": "error" },
  },
});
