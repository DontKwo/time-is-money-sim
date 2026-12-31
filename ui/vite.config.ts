import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import stylex from "@stylexjs/unplugin";
import { viteSingleFile } from "vite-plugin-singlefile";

const uiDir = path.dirname(fileURLToPath(import.meta.url));
const astryxDir = path.resolve(uiDir, "../packages/astryx-ui/src");
const uiNodeModules = path.resolve(uiDir, "node_modules");
const distDir = path.resolve(uiDir, "dist");

function inlineExtraStylexAsset(): Plugin {
  return {
    name: "astryx-inline-stylex-css",
    enforce: "post",
    closeBundle(): void {
      const htmlPath = path.join(distDir, "index.html");
      const stylexCssPath = path.join(distDir, "assets", "stylex.css");
      if (!fs.existsSync(htmlPath) || !fs.existsSync(stylexCssPath)) {
        return;
      }
      const css = fs.readFileSync(stylexCssPath, "utf-8");
      const html = fs.readFileSync(htmlPath, "utf-8");
      if (css.trim() && !html.includes(css)) {
        fs.writeFileSync(htmlPath, html.replace("</head>", `<style>${css}</style></head>`), "utf-8");
      }
      fs.rmSync(stylexCssPath, { force: true });
    },
  };
}

export default defineConfig({
  base: "./",
  plugins: [
    stylex.vite({
      useCSSLayers: false,
      treeshake: {
        definedConsts: true,
      },
      aliases: {
        "@dontkwo/astryx-ui/tokens.stylex": [path.join(astryxDir, "tokens.stylex.ts")],
        "@dontkwo/astryx-ui/*": [path.join(astryxDir, "*")],
        "@dontkwo/astryx-ui": [path.join(astryxDir, "index.ts")],
      },
      unstable_moduleResolution: {
        type: "commonJS",
        rootDir: uiDir,
      },
    }),
    react(),
    viteSingleFile(),
    inlineExtraStylexAsset(),
  ],
  worker: {
    format: "es",
  },
  resolve: {
    alias: [
      {
        find: /^@dontkwo\/astryx-ui\/(.+)$/,
        replacement: path.join(astryxDir, "$1"),
      },
      {
        find: /^@dontkwo\/astryx-ui$/,
        replacement: path.join(astryxDir, "index.ts"),
      },
      {
        find: /^@lifesim-wasm\/(.+)$/,
        replacement: path.resolve(uiDir, "../target/wasm-pkg/$1"),
      },
      {
        find: "@stylexjs/stylex",
        replacement: path.join(uiNodeModules, "@stylexjs/stylex"),
      },
    ],
    dedupe: ["react", "react-dom", "@stylexjs/stylex"],
  },
  build: {
    outDir: "dist",
    emptyOutDir: true,
    assetsInlineLimit: 100000000,
    chunkSizeWarningLimit: 5000,
  },
});
