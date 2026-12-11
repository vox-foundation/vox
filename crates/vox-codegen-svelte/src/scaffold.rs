//! SvelteKit static adapter SPA + Tauri 2 scaffold generator (`SVELTE-04`).

/// Emit standard SvelteKit + Vite + Tailwind v4 + Bits-UI/Paneforge/Lucide-Svelte scaffold files.
#[must_use]
pub fn emit_sveltekit_scaffold(
    app_name: Option<&str>,
    include_tauri: bool,
) -> Vec<(String, String)> {
    let pkg_name = app_name
        .map(slugify)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "vox-svelte-app".to_string());

    let tauri_dep = if include_tauri {
        ",\n    \"@tauri-apps/api\": \"^2.0.0\""
    } else {
        ""
    };

    let package_json = format!(
        r#"{{
  "name": "{pkg_name}",
  "version": "0.1.0",
  "private": true,
  "type": "module",
  "scripts": {{
    "dev": "vite dev",
    "build": "vite build",
    "preview": "vite preview",
    "check": "svelte-kit sync && svelte-check --tsconfig ./tsconfig.json"
  }},
  "devDependencies": {{
    "@sveltejs/adapter-static": "^3.0.8",
    "@sveltejs/kit": "^2.17.0",
    "@sveltejs/vite-plugin-svelte": "^5.0.0",
    "@tailwindcss/vite": "^4.0.0",
    "svelte": "^5.25.0",
    "svelte-check": "^4.1.0",
    "tailwindcss": "^4.0.0",
    "typescript": "^5.7.0",
    "vite": "^6.2.0"
  }},
  "dependencies": {{
    "bits-ui": "^1.0.0",
    "lucide-svelte": "^0.475.0",
    "paneforge": "^1.0.0",
    "zod": "^3.24.0"{tauri_dep}
  }}
}}
"#
    );

    let svelte_config = r#"import adapter from "@sveltejs/adapter-static";
import { vitePreprocess } from "@sveltejs/vite-plugin-svelte";

/** @type {import("@sveltejs/kit").Config} */
const config = {
  preprocess: vitePreprocess(),
  kit: {
    adapter: adapter({
      pages: "build",
      assets: "build",
      fallback: "index.html",
      precompress: false,
      strict: false,
    }),
  },
};

export default config;
"#
    .to_string();

    let vite_config = r#"import { sveltekit } from "@sveltejs/kit/vite";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [tailwindcss(), sveltekit()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
});
"#
    .to_string();

    let tsconfig = r#"{
  "extends": "./.svelte-kit/tsconfig.json",
  "compilerOptions": {
    "strict": true,
    "moduleResolution": "bundler",
    "target": "ES2022",
    "module": "ESNext",
    "allowJs": true,
    "checkJs": false,
    "esModuleInterop": true,
    "skipLibCheck": true
  }
}
"#
    .to_string();

    let app_html = format!(
        r#"<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0, viewport-fit=cover" />
    <title>{pkg_name}</title>
    %sveltekit.head%
  </head>
  <body data-sveltekit-preload-data="hover">
    <div style="display: contents">%sveltekit.body%</div>
  </body>
</html>
"#
    );

    let app_css = "@import \"tailwindcss\";\n".to_string();

    let layout_ts = "export const ssr = false;\nexport const prerender = false;\n".to_string();

    let layout_svelte = r#"<script lang="ts">
  import "../app.css";
  let { children }: { children?: import("svelte").Snippet } = $props();
</script>

{@render children?.()}
"#
    .to_string();

    vec![
        ("package.json".to_string(), package_json),
        ("svelte.config.js".to_string(), svelte_config),
        ("vite.config.ts".to_string(), vite_config),
        ("tsconfig.json".to_string(), tsconfig),
        ("src/app.html".to_string(), app_html),
        ("src/app.css".to_string(), app_css),
        ("src/routes/+layout.ts".to_string(), layout_ts),
        ("src/routes/+layout.svelte".to_string(), layout_svelte),
    ]
}

fn slugify(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}
