# mycorust on the web

A cozy in-browser mycelium garden. Open the page and a spore drifts down, germinates, and starts exploring. Tap the soil to leave sugar crumbs. Seasons turn on their own; weather (rain, sun, warm, cold, snow) changes the light, the soil, and how fast the network grows. Use **sky** to push the weather to something else for a while, and the season pill to skip to the next season.

The garden is the real engine: `crates/mycorust-wasm` wraps `mycorust-core` in a small C ABI (`myco_*`, no wasm-bindgen) and `sim.js` only draws what it reads out of the module's memory and passes on taps. The same seed grows the same garden: add `?seed=42` to the URL.

## Build

The page needs `mycorust.wasm` next to `index.html`. It is not checked in; from the repo root:

```bash
rustup target add wasm32-unknown-unknown   # once
make web
```

## Local

```bash
cd web
python3 -m http.server 8765
```

Then open http://localhost:8765 (the engine is fetched, so opening `index.html` from disk does not work).

## GitHub Pages

The workflow in `.github/workflows/pages.yml` builds the engine and uploads this folder on every push to `main` that touches `web/`, the engine crates, or the build files.

In the GitHub repo:

1. **Settings → Pages**
2. Source: **GitHub Actions**

The first run can also be started with **Actions → Deploy web → Run workflow**.
