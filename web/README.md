# mycorust on the web

Five pages, served as plain files:

- **`index.html`**, the home page: what the project is, and the way into the three gardens.
- **`mycelium.html`**, the mycelium garden. A spore drifts down, germinates, and starts exploring. Tap the soil to leave sugar crumbs. Seasons turn on their own; weather (rain, sun, warm, cold, snow) changes the light, the soil, and how fast the network grows. Use **sky** to push the weather to something else for a while, and the season pill to skip to the next season.
- **`lichen.html`**, the lichen garden. Four lichens settle a bare boulder, ten years a second. Pick a lichen and tap the rock to sow fragments of it, pick **smoke** and tap to dirty the air around a spot, or pick **farm** to leave ammonia around one. A tap on a smoke or a farm takes it away again. **wetter** and **drier** change how many showers fall in a year, and **under** shows the light, the water or the soil beneath the lichens.
- **`cordyceps.html`**, the cordyceps garden. An ant colony forages on a forest floor, with a few dead ants hung beside its trails: a forager that walks under one catches the fungus, and weeks later leaves the trail and bites into a leaf. Pick **hang a dead ant** and tap to hang another, or pick **food** and tap to put food down or take it away. **wetter** and **drier** change how many days of a year it rains, the speed button goes from ants walking to a year in eight seconds, and **under** shows the undergrowth, the spores on the ground or the trails.
- **`how-it-works.html`**, a page on the rules of the three engines, the Tokyo experiment, maps of your own, the tools in the repo and the papers behind them.

The gardens are the real engines: `crates/mycorust-wasm` wraps `mycorust-mycelium`, `mycorust-lichen` and `mycorust-cordyceps` in a small C ABI (`myco_*`, `lichen_*` and `cordyceps_*`, no wasm-bindgen), built into one `mycorust.wasm`. `mycelium.js`, `lichen.js` and `cordyceps.js` only draw what they read out of the module's memory and pass on taps. The same seed grows the same garden: add `?seed=42` to the URL of any of them.

The gardens share `styles.css`; the home page and `how-it-works.html` are plain HTML with a stylesheet of their own (`docs.css`) and the pictures in `img/`. The mycelium garden used to be `index.html`, so the home page sends a link with a `?seed=` on to `mycelium.html`.

## Build

The gardens need `mycorust.wasm` next to their pages. It is not checked in; from the repo root:

```bash
rustup target add wasm32-unknown-unknown   # once
make web
```

## Local

```bash
cd web
python3 -m http.server 8765
```

Then open http://localhost:8765 (the engines are fetched, so opening a garden from disk does not work).

## GitHub Pages

The workflow in `.github/workflows/pages.yml` builds the engines and uploads this folder on every push to `main` that touches `web/`, the engine crates, or the build files.

In the GitHub repo:

1. **Settings → Pages**
2. Source: **GitHub Actions**

The first run can also be started with **Actions → Deploy web → Run workflow**.
