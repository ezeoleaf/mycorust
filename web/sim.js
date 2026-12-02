(() => {
  // The simulation itself is the Rust engine (crates/mycorust-wasm), built to
  // mycorust.wasm by `make web`. This file only draws it and passes on taps.
  const ENGINE_URL = "./mycorust.wasm";
  const STEP_MS = 1000 / 60;
  const MAX_CATCH_UP = 4;
  const TRAIL_BANDS = 8;
  const SKY_SETTLE_STEPS = 90;

  // Indexed by what myco_season() and myco_weather() return
  const SEASONS = ["spring", "summer", "autumn", "winter"];
  const WEATHER = ["clear", "rain", "sun", "warm", "cold", "snow"];
  const WEATHER_BY_SEASON = {
    spring: ["clear", "rain", "sun", "warm"],
    summer: ["sun", "warm", "clear", "rain"],
    autumn: ["clear", "rain", "cold", "sun"],
    winter: ["cold", "snow", "clear", "cold"],
  };
  const WEATHER_HINTS = {
    clear: "A quiet sky. Tap the soil to leave a crumb.",
    rain: "Rain is soaking the crumbs. The hyphae love this.",
    sun: "Sunlight on the soil. Fruiting feels close.",
    warm: "Warm air. The network takes it a little easier in the heat.",
    cold: "A chill. The network is taking its time.",
    snow: "Snow dust. Growth is sleepy and pale.",
  };
  const SOIL = {
    spring: { deep: [18, 36, 28], rich: [92, 168, 88], light: [210, 232, 170] },
    summer: { deep: [28, 40, 18], rich: [140, 170, 62], light: [240, 214, 110] },
    autumn: { deep: [32, 22, 14], rich: [168, 98, 42], light: [232, 176, 92] },
    winter: { deep: [18, 28, 36], rich: [92, 128, 148], light: [210, 226, 236] },
  };

  const canvas = document.getElementById("soil");
  const hint = document.getElementById("hint");
  const statSeason = document.getElementById("stat-season");
  const statWeather = document.getElementById("stat-weather");
  const statTips = document.getElementById("stat-tips");
  const statMush = document.getElementById("stat-mush");
  const statMood = document.getElementById("stat-mood");
  const btnFeed = document.getElementById("btn-feed");
  const btnSky = document.getElementById("btn-sky");
  const btnPause = document.getElementById("btn-pause");
  const btnReset = document.getElementById("btn-reset");
  const ctx = canvas.getContext("2d", { alpha: false });

  const crumbs = [];
  const flakes = [];
  const motes = [];

  let engine = null;
  let GRID = 1;
  let soilImage = null;
  let soilCanvas = null;
  let hero = null;
  let width = 0;
  let height = 0;
  let dpr = 1;
  let cell = 8;
  let paused = false;
  let frame = 0;
  let lastTime = 0;
  let owed = 0;
  let germinated = false;
  let lastMood = "";
  let seasonName = "spring";
  let weather = "clear";
  let skyWaiting = "";
  let skySince = 0;
  let tipCount = 0;
  let fruitCount = 0;

  function clamp(v, a, b) {
    return Math.max(a, Math.min(b, v));
  }

  function lerp(a, b, t) {
    return a + (b - a) * t;
  }

  function rand(a, b) {
    return a + Math.random() * (b - a);
  }

  // A render buffer of the engine. Only good until the next engine call that
  // is not a _ptr/_len getter, so views are taken again every frame.
  function view(name, stride) {
    const len = engine[`myco_${name}_len`]();
    return new Float32Array(engine.memory.buffer, engine[`myco_${name}_ptr`](), len * stride);
  }

  function shadowOffset() {
    const s = seasonName;
    if (s === "summer") return { x: 3.2, y: 4.4 };
    if (s === "winter") return { x: 1.4, y: 2.2 };
    if (s === "autumn") return { x: 2.8, y: 3.2 };
    return { x: 2.2, y: 3.4 };
  }

  function applyTheme() {
    document.body.dataset.season = seasonName;
    document.body.dataset.weather = weather;
    statSeason.textContent = seasonName;
    statWeather.textContent = weather;
  }

  // Pick up what the engine's season and weather have become
  function readSky(fromUi) {
    const nextSeason = SEASONS[engine.myco_season()] || "spring";
    let nextWeather = WEATHER[engine.myco_weather()] || "clear";
    // Weather on the edge between two kinds flips back and forth; wait for it to settle
    if (fromUi || nextWeather === weather) {
      skyWaiting = "";
    } else {
      if (nextWeather !== skyWaiting) {
        skyWaiting = nextWeather;
        skySince = frame;
      }
      if (frame - skySince < SKY_SETTLE_STEPS) nextWeather = weather;
    }
    if (nextSeason === seasonName && nextWeather === weather) return;
    const weatherChanged = nextWeather !== weather;
    seasonName = nextSeason;
    weather = nextWeather;
    applyTheme();
    if (weatherChanged && !fromUi && !paused && germinated) {
      hint.textContent = WEATHER_HINTS[weather];
    }
  }

  function resize() {
    dpr = Math.min(window.devicePixelRatio || 1, 2);
    width = canvas.clientWidth;
    height = canvas.clientHeight;
    canvas.width = Math.max(1, Math.floor(width * dpr));
    canvas.height = Math.max(1, Math.floor(height * dpr));
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    cell = Math.min(width, height) / GRID;
  }

  function worldToGrid(px, py) {
    const ox = (width - GRID * cell) / 2;
    const oy = (height - GRID * cell) / 2;
    return {
      x: clamp((px - ox) / cell, 0.5, GRID - 1.5),
      y: clamp((py - oy) / cell, 0.5, GRID - 1.5),
    };
  }

  function gridToWorld(x, y) {
    const ox = (width - GRID * cell) / 2;
    const oy = (height - GRID * cell) / 2;
    return { x: ox + x * cell, y: oy + y * cell };
  }

  function dropCrumb(px, py, fromUi) {
    const g = worldToGrid(px, py);
    engine.myco_feed(g.x, g.y, 5.5, 0.85);
    engine.myco_drop_spore(g.x + rand(-1.2, 1.2), g.y + rand(-1.2, 1.2));
    crumbs.push({ x: g.x, y: g.y, life: 1 });
    if (fromUi) {
      hint.textContent = "yum. it smelled that.";
    }
  }

  function newSeed() {
    const asked = Number(new URLSearchParams(location.search).get("seed"));
    if (Number.isInteger(asked) && asked > 0) return asked >>> 0;
    return (Math.random() * 0x100000000) >>> 0;
  }

  function seedWorld() {
    engine.myco_new(newSeed());
    GRID = engine.myco_grid_size();
    soilImage = new ImageData(GRID, GRID);
    soilCanvas = soilCanvas || document.createElement("canvas");
    soilCanvas.width = GRID;
    soilCanvas.height = GRID;
    cell = Math.min(width, height) / GRID;

    crumbs.length = 0;
    flakes.length = 0;
    motes.length = 0;
    germinated = false;
    frame = 0;
    owed = 0;
    paused = false;
    seasonName = "";
    btnPause.textContent = "pause";
    hint.textContent = "A spore is looking for a cozy spot…";
    readSky(true);

    hero = { x: GRID / 2, y: GRID * 0.18, vx: 0.01, vy: 0.12 };
  }

  // The first spore drifts down on the page; the engine takes over where it lands
  function stepHero() {
    if (!hero) return;
    hero.x += hero.vx;
    hero.y += hero.vy;
    hero.vy += 0.0022;
    hero.vx *= 0.99;
    if (hero.y >= GRID / 2) {
      engine.myco_plant(hero.x, hero.y, 4);
      engine.myco_feed(hero.x, hero.y, 14, 0.95);
      germinated = true;
      hero = null;
      hint.textContent = "It found a home. Tap to feed it crumbs.";
    }
  }

  function stepEffects() {
    if (weather === "rain" || weather === "snow") spawnFlakes();
    if (seasonName === "autumn" && frame % 8 === 0) spawnMote();
    stepFlakes();
    stepMotes();
  }

  function stepCrumbs() {
    for (const c of crumbs) c.life -= 0.02;
    for (let i = crumbs.length - 1; i >= 0; i--) {
      if (crumbs[i].life <= 0) crumbs.splice(i, 1);
    }
  }

  function spawnFlakes() {
    const want = weather === "snow" ? 70 : 90;
    while (flakes.length < want) {
      flakes.push({
        x: rand(-20, width + 20),
        y: rand(-height * 0.2, height),
        vx: weather === "snow" ? rand(-0.35, 0.35) : rand(-0.8, 0.2),
        vy: weather === "snow" ? rand(0.6, 1.5) : rand(6, 11),
        r: weather === "snow" ? rand(1.4, 3.2) : rand(0.6, 1.3),
        a: rand(0.25, 0.7),
        kind: weather,
      });
    }
  }

  function stepFlakes() {
    for (const f of flakes) {
      f.x += f.vx;
      f.y += f.vy;
      if (weather === "snow") f.x += Math.sin(frame * 0.04 + f.y * 0.02) * 0.4;
      if (f.y > height + 12) {
        f.y = -8;
        f.x = rand(-20, width + 20);
      }
    }
    if (weather !== "rain" && weather !== "snow") {
      for (let i = flakes.length - 1; i >= 0; i--) {
        flakes[i].y += flakes[i].vy;
        flakes[i].a -= 0.04;
        if (flakes[i].a <= 0 || flakes[i].y > height + 20) flakes.splice(i, 1);
      }
    }
  }

  function spawnMote() {
    if (motes.length > 40) return;
    motes.push({
      x: rand(0, width),
      y: rand(-20, height * 0.4),
      vx: rand(-0.4, 0.15),
      vy: rand(0.4, 1.1),
      rot: rand(0, Math.PI * 2),
      spin: rand(-0.04, 0.04),
      life: 1,
      hue: rand(18, 40),
    });
  }

  function stepMotes() {
    for (const m of motes) {
      m.x += m.vx;
      m.y += m.vy;
      m.rot += m.spin;
      m.life -= 0.003;
    }
    for (let i = motes.length - 1; i >= 0; i--) {
      if (motes[i].life <= 0 || motes[i].y > height + 20) motes.splice(i, 1);
    }
  }

  function drawSoil() {
    const pal = SOIL[seasonName];
    ctx.fillStyle = `rgb(${pal.deep[0]}, ${pal.deep[1]}, ${pal.deep[2]})`;
    ctx.fillRect(0, 0, width, height);

    const ox = (width - GRID * cell) / 2;
    const oy = (height - GRID * cell) / 2;
    const soil = view("soil", 1);
    const data = soilImage.data;
    const sunLift = weather === "sun" || weather === "warm" ? 18 : weather === "cold" || weather === "snow" ? -12 : 0;

    for (let y = 0; y < GRID; y++) {
      const shade = 0.72 + (y / GRID) * 0.38;
      for (let x = 0; x < GRID; x++) {
        const i = y * GRID + x;
        const n = soil[i];
        const p = i * 4;
        const r = lerp(pal.deep[0], pal.rich[0], n);
        const g = lerp(pal.deep[1], pal.rich[1], n);
        const b = lerp(pal.deep[2], pal.rich[2], n);
        const spark = n > 0.55 ? (n - 0.55) * 0.8 : 0;
        data[p] = clamp(r * shade + spark * pal.light[0] + sunLift, 0, 255);
        data[p + 1] = clamp(g * shade + spark * pal.light[1] + sunLift * 0.7, 0, 255);
        data[p + 2] = clamp(b * shade + spark * pal.light[2] + sunLift * 0.4, 0, 255);
        data[p + 3] = 255;
      }
    }

    soilCanvas.getContext("2d").putImageData(soilImage, 0, 0);
    ctx.imageSmoothingEnabled = true;
    ctx.drawImage(soilCanvas, ox, oy, GRID * cell, GRID * cell);

    const light = ctx.createRadialGradient(
      width * 0.72,
      height * 0.08,
      20,
      width * 0.5,
      height * 0.55,
      Math.max(width, height) * 0.85
    );
    if (weather === "sun" || weather === "warm") {
      light.addColorStop(0, "rgba(255, 230, 150, 0.22)");
      light.addColorStop(0.45, "rgba(255, 210, 120, 0.05)");
    } else if (weather === "cold" || weather === "snow") {
      light.addColorStop(0, "rgba(190, 220, 240, 0.16)");
      light.addColorStop(0.45, "rgba(140, 170, 200, 0.04)");
    } else {
      light.addColorStop(0, "rgba(255, 255, 230, 0.08)");
      light.addColorStop(0.45, "rgba(255, 255, 230, 0.02)");
    }
    light.addColorStop(1, "rgba(0, 0, 0, 0.28)");
    ctx.fillStyle = light;
    ctx.fillRect(ox, oy, GRID * cell, GRID * cell);

    const pebbles = view("pebbles", 2);
    const sh = shadowOffset();
    const stone = Math.max(1.6, cell * 0.62);
    for (let p = 0; p < pebbles.length; p += 2) {
      const w = gridToWorld(pebbles[p], pebbles[p + 1]);
      ctx.fillStyle = "rgba(8, 12, 10, 0.4)";
      ctx.beginPath();
      ctx.ellipse(w.x + sh.x * 0.5, w.y + sh.y * 0.5, stone, stone * 0.7, 0, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillStyle = "rgba(126, 132, 124, 0.9)";
      ctx.beginPath();
      ctx.ellipse(w.x, w.y, stone, stone * 0.78, 0, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillStyle = "rgba(214, 220, 208, 0.35)";
      ctx.beginPath();
      ctx.ellipse(w.x - stone * 0.3, w.y - stone * 0.28, stone * 0.4, stone * 0.24, -0.5, 0, Math.PI * 2);
      ctx.fill();
    }

    for (const c of crumbs) {
      const w = gridToWorld(c.x, c.y);
      ctx.fillStyle = `rgba(20, 12, 6, ${0.22 * c.life})`;
      ctx.beginPath();
      ctx.ellipse(w.x + 2, w.y + 4, 16 * c.life, 6 * c.life, 0, 0, Math.PI * 2);
      ctx.fill();
      const g = ctx.createRadialGradient(w.x, w.y, 2, w.x, w.y, 28 * c.life);
      g.addColorStop(0, `rgba(232, 196, 112, ${0.55 * c.life})`);
      g.addColorStop(1, "rgba(232, 196, 112, 0)");
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.arc(w.x, w.y, 28 * c.life, 0, Math.PI * 2);
      ctx.fill();
    }
  }

  // Segments come oldest first, so each age band is one run of them
  function trailBands(segments) {
    const bands = [];
    const count = segments.length / 5;
    let from = 0;
    for (let b = TRAIL_BANDS - 1; b >= 0 && from < count; b--) {
      let to = from;
      while (to < count && segments[to * 5 + 4] >= b / TRAIL_BANDS) to++;
      if (to > from) {
        const age = (b + 0.5) / TRAIL_BANDS;
        bands.push({ from, to, fade: 0.04 + 0.91 * (1 - age) });
        from = to;
      }
    }
    return bands;
  }

  function strokeLines(lines, stride, from, to, offsetX, offsetY, fade) {
    const ox = (width - GRID * cell) / 2 + offsetX;
    const oy = (height - GRID * cell) / 2 + offsetY;
    ctx.beginPath();
    for (let i = from; i < to; i++) {
      const p = i * stride;
      ctx.moveTo(ox + lines[p] * cell, oy + lines[p + 1] * cell);
      ctx.lineTo(ox + lines[p + 2] * cell, oy + lines[p + 3] * cell);
    }
    ctx.globalAlpha = fade;
    ctx.stroke();
    ctx.globalAlpha = 1;
  }

  function hyphaColor() {
    const s = seasonName;
    if (s === "autumn") return { body: "rgba(255, 228, 186, 0.95)", glow: "rgba(255, 244, 214, 0.45)" };
    if (s === "winter") return { body: "rgba(236, 246, 255, 0.92)", glow: "rgba(210, 230, 255, 0.4)" };
    if (s === "summer") return { body: "rgba(255, 250, 220, 0.95)", glow: "rgba(255, 236, 170, 0.4)" };
    return { body: "rgba(255, 244, 214, 0.95)", glow: "rgba(255, 252, 236, 0.4)" };
  }

  function drawSpore(x, y, big) {
    const w = gridToWorld(x, y);
    ctx.fillStyle = "rgba(10, 14, 12, 0.3)";
    ctx.beginPath();
    ctx.ellipse(w.x + 1.5, w.y + 3, big ? 5 : 2.2, big ? 2 : 1, 0, 0, Math.PI * 2);
    ctx.fill();
    ctx.fillStyle = big ? "#f4e4c8" : "rgba(243, 234, 215, 0.7)";
    ctx.beginPath();
    ctx.arc(w.x, w.y, big ? 4.5 : 1.8, 0, Math.PI * 2);
    ctx.fill();
    if (big) {
      ctx.fillStyle = "rgba(255, 255, 255, 0.45)";
      ctx.beginPath();
      ctx.arc(w.x - 1.4, w.y - 1.4, 1.3, 0, Math.PI * 2);
      ctx.fill();
    }
  }

  function drawMycelium() {
    const ox = (width - GRID * cell) / 2;
    const oy = (height - GRID * cell) / 2;
    const sh = shadowOffset();
    const col = hyphaColor();
    const segments = view("segments", 5);
    const links = view("links", 5);
    const tips = view("tips", 3);
    const fruits = view("fruits", 4);
    const spores = view("spores", 2);
    tipCount = tips.length / 3;
    fruitCount = fruits.length / 4;

    ctx.save();
    ctx.beginPath();
    ctx.rect(ox, oy, GRID * cell, GRID * cell);
    ctx.clip();
    ctx.lineCap = "round";
    ctx.lineJoin = "round";

    const bands = trailBands(segments);
    const body = Math.max(1.3, cell * 0.36);

    ctx.strokeStyle = "rgba(8, 12, 10, 0.42)";
    ctx.lineWidth = body * 1.9;
    for (const b of bands) strokeLines(segments, 5, b.from, b.to, sh.x, sh.y, b.fade * 0.85);

    // Fused hyphae share food along these
    ctx.strokeStyle = col.glow;
    ctx.lineWidth = Math.max(0.6, body * 0.45);
    strokeLines(links, 5, 0, links.length / 5, 0, 0, 0.4);

    ctx.strokeStyle = col.body;
    ctx.lineWidth = body;
    for (const b of bands) strokeLines(segments, 5, b.from, b.to, 0, 0, b.fade);

    ctx.strokeStyle = col.glow;
    ctx.lineWidth = body * 0.4;
    for (const b of bands) {
      if (b.fade < 0.5) continue;
      strokeLines(segments, 5, b.from, b.to, -0.6, -0.8, b.fade * 0.55);
    }

    for (let p = 0; p < tips.length; p += 3) {
      const w = gridToWorld(tips[p], tips[p + 1]);
      const energy = clamp(tips[p + 2], 0, 1);
      ctx.fillStyle = "rgba(8, 12, 10, 0.35)";
      ctx.beginPath();
      ctx.ellipse(w.x + sh.x * 0.6, w.y + sh.y * 0.6, 3.2, 1.8, 0, 0, Math.PI * 2);
      ctx.fill();
      const glow = ctx.createRadialGradient(w.x - 1, w.y - 1, 0.4, w.x, w.y, 5 + energy * 3);
      glow.addColorStop(0, "rgba(255, 252, 240, 1)");
      glow.addColorStop(0.45, `rgba(255, 236, 190, ${0.7 + energy * 0.3})`);
      glow.addColorStop(1, "rgba(255, 236, 190, 0)");
      ctx.fillStyle = glow;
      ctx.beginPath();
      ctx.arc(w.x, w.y, 2.6 + energy * 2.1, 0, Math.PI * 2);
      ctx.fill();
    }

    for (let p = 0; p < spores.length; p += 2) drawSpore(spores[p], spores[p + 1], false);
    if (hero) drawSpore(hero.x, hero.y, true);

    for (let p = 0; p < fruits.length; p += 4) {
      const x = fruits[p];
      const y = fruits[p + 1];
      const age = fruits[p + 2];
      const left = fruits[p + 3] - age;
      const w = gridToWorld(x, y);
      // Pops up when it sprouts, shrinks away when its time is up
      const grow = clamp(Math.min(age * 2.2, left * 2.2), 0, 1);
      const bob = Math.sin(frame * 0.04 + x * 1.7 + y * 0.9) * 0.8 * grow;
      const cap = 8.5 * grow;
      ctx.fillStyle = "rgba(8, 12, 10, 0.38)";
      ctx.beginPath();
      ctx.ellipse(w.x + 1.5, w.y + 8 * grow + bob, 7.5 * grow, 2.2 * grow, 0, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillStyle = "#efe0c4";
      ctx.beginPath();
      ctx.roundRect
        ? ctx.roundRect(w.x - 1.6 * grow, w.y - 2 * grow + bob, 3.2 * grow, 9 * grow, 2 * grow)
        : ctx.rect(w.x - 1.6 * grow, w.y - 2 * grow + bob, 3.2 * grow, 9 * grow);
      ctx.fill();
      const capGrad = ctx.createLinearGradient(w.x, w.y - 8 * grow + bob, w.x, w.y + bob);
      capGrad.addColorStop(0, "#f08a6c");
      capGrad.addColorStop(0.55, "#e07a5f");
      capGrad.addColorStop(1, "#c45d45");
      ctx.fillStyle = capGrad;
      ctx.beginPath();
      ctx.ellipse(w.x, w.y - 3.2 * grow + bob, cap, cap * 0.62, 0, Math.PI, Math.PI * 2);
      ctx.fill();
      ctx.fillStyle = "rgba(255, 236, 214, 0.5)";
      ctx.beginPath();
      ctx.ellipse(w.x - cap * 0.32, w.y - 4.6 * grow + bob, 2.1 * grow, 1.3 * grow, -0.4, 0, Math.PI * 2);
      ctx.fill();
    }
    ctx.restore();
  }

  function drawWeather() {
    if (weather === "sun" || weather === "warm") {
      ctx.save();
      ctx.translate(width * 0.78, height * 0.08);
      ctx.rotate(frame * 0.002);
      ctx.strokeStyle = weather === "warm" ? "rgba(255, 196, 90, 0.12)" : "rgba(255, 224, 140, 0.14)";
      ctx.lineWidth = 10;
      for (let i = 0; i < 10; i++) {
        ctx.beginPath();
        ctx.moveTo(28, 0);
        ctx.lineTo(90 + Math.sin(frame * 0.03 + i) * 8, 0);
        ctx.stroke();
        ctx.rotate(Math.PI / 5);
      }
      ctx.restore();
      const sun = ctx.createRadialGradient(width * 0.78, height * 0.08, 8, width * 0.78, height * 0.08, 90);
      sun.addColorStop(0, "rgba(255, 244, 200, 0.85)");
      sun.addColorStop(0.35, "rgba(255, 210, 110, 0.35)");
      sun.addColorStop(1, "rgba(255, 210, 110, 0)");
      ctx.fillStyle = sun;
      ctx.beginPath();
      ctx.arc(width * 0.78, height * 0.08, 90, 0, Math.PI * 2);
      ctx.fill();
    }

    if (seasonName === "autumn") {
      for (const m of motes) {
        ctx.save();
        ctx.translate(m.x, m.y);
        ctx.rotate(m.rot);
        ctx.fillStyle = `hsla(${m.hue}, 70%, 48%, ${0.7 * m.life})`;
        ctx.beginPath();
        ctx.ellipse(0, 0, 5, 2.4, 0, 0, Math.PI * 2);
        ctx.fill();
        ctx.restore();
      }
    }

    if (flakes.length) {
      for (const f of flakes) {
        if (f.kind === "snow") {
          ctx.fillStyle = `rgba(255, 255, 255, ${f.a})`;
          ctx.beginPath();
          ctx.arc(f.x, f.y, f.r, 0, Math.PI * 2);
          ctx.fill();
        } else {
          ctx.strokeStyle = `rgba(186, 214, 230, ${f.a})`;
          ctx.lineWidth = f.r;
          ctx.beginPath();
          ctx.moveTo(f.x, f.y);
          ctx.lineTo(f.x + f.vx * 1.4, f.y + 10);
          ctx.stroke();
        }
      }
    }

    if (weather === "cold" || weather === "snow") {
      ctx.fillStyle = "rgba(180, 210, 230, 0.08)";
      ctx.fillRect(0, 0, width, height);
    }
    if (weather === "rain") {
      ctx.fillStyle = "rgba(40, 60, 70, 0.08)";
      ctx.fillRect(0, 0, width, height);
    }
  }

  function moodText() {
    if (!germinated) return "waking up";
    if (paused) return "napping";
    if (tipCount === 0) return "waiting for a crumb";
    if (weather === "snow") return "bundled up";
    if (weather === "rain") return "drinking rain";
    if (weather === "sun") return "basking";
    if (weather === "warm") return "toasty";
    if (weather === "cold") return "shivering";
    if (tipCount > 90) return "busy little city";
    if (tipCount > 22) return "stretching";
    return "sniffing around";
  }

  function updateHud() {
    applyTheme();
    statTips.textContent = `tips ${tipCount}`;
    statMush.textContent = `sprouts ${fruitCount}`;
    const mood = moodText();
    if (mood !== lastMood) {
      statMood.textContent = mood;
      lastMood = mood;
    }
  }

  function tick(now) {
    // Engine steps follow the clock, not the display's refresh rate
    owed = Math.min(owed + (now - lastTime) / STEP_MS, MAX_CATCH_UP);
    lastTime = now;
    const steps = Math.floor(owed);
    owed -= steps;

    for (let i = 0; i < steps; i++) {
      frame += 1;
      stepEffects();
      if (paused) continue;
      stepHero();
      stepCrumbs();
      engine.myco_step(1);
    }
    readSky(false);

    engine.myco_render();
    drawSoil();
    drawMycelium();
    drawWeather();
    if (frame % 8 === 0) updateHud();
    requestAnimationFrame(tick);
  }

  function canvasPoint(event) {
    const rect = canvas.getBoundingClientRect();
    const t = event.touches ? event.touches[0] : event;
    return { x: t.clientX - rect.left, y: t.clientY - rect.top };
  }

  function cycleSky() {
    const options = WEATHER_BY_SEASON[seasonName];
    const next = options[(options.indexOf(weather) + 1) % options.length];
    engine.myco_nudge_weather(WEATHER.indexOf(next));
    readSky(true);
    hint.textContent = `${WEATHER_HINTS[weather]} (it will drift back with the season)`;
  }

  function wireControls() {
    canvas.addEventListener("pointerdown", (event) => {
      event.preventDefault();
      const p = canvasPoint(event);
      dropCrumb(p.x, p.y, true);
    });

    btnFeed.addEventListener("click", () => {
      dropCrumb(width * 0.5 + rand(-80, 80), height * 0.5 + rand(-80, 80), true);
    });

    btnSky.addEventListener("click", cycleSky);

    statSeason.addEventListener("click", () => {
      engine.myco_next_season();
      readSky(true);
      hint.textContent = `${seasonName} has arrived.`;
    });

    btnPause.addEventListener("click", () => {
      paused = !paused;
      btnPause.textContent = paused ? "grow" : "pause";
      hint.textContent = paused ? "Shhh. It is napping." : WEATHER_HINTS[weather];
    });

    btnReset.addEventListener("click", () => {
      seedWorld();
      updateHud();
    });
  }

  async function loadEngine() {
    const response = await fetch(ENGINE_URL);
    if (!response.ok) throw new Error(`${ENGINE_URL}: ${response.status}`);
    // The module imports nothing
    const { instance } = await WebAssembly.instantiate(await response.arrayBuffer(), {});
    return instance.exports;
  }

  async function start() {
    window.addEventListener("resize", resize);
    resize();
    try {
      engine = await loadEngine();
    } catch (error) {
      console.error(error);
      hint.textContent = "The engine did not load. Build it with `make web` and serve this folder over http.";
      return;
    }
    seedWorld();
    wireControls();
    updateHud();
    requestAnimationFrame((now) => {
      lastTime = now;
      requestAnimationFrame(tick);
    });
  }

  start();
})();
