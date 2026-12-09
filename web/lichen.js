(() => {
  // The simulation itself is the Rust lichen engine (crates/mycorust-wasm),
  // built to mycorust.wasm by `make web`. This file only draws it and passes
  // on taps.
  const ENGINE_URL = "./mycorust.wasm";
  const DAYS_PER_SECOND = 3650;
  const DAYS_PER_CALL = 5;
  const MAX_DAYS_OWED = 120;
  // Time one frame may spend living its days; a slow device gets slower years
  const BUDGET_MS = 10;
  const RAIN_STEP = 1.25;
  const FRAGMENTS_PER_TAP = 3;
  // Soil at which the soil layer is at its darkest, and nitrogen at which it is at its greenest
  const DEEP_SOIL = 6;
  const RICH_SOIL = 1;
  // Share of the rock that has to come bare at once to be worth a word
  const A_LOSS = 0.04;

  // In the order of the engine's species
  const LICHENS = [
    { name: "Map crust", short: "crust", color: [189, 209, 56], note: "slow, and it stands sun, drought and dirty air." },
    { name: "Sun rosette", short: "rosette", color: [245, 148, 31], note: "quick where the rock holds water, it grows over its neighbours, and a farm feeds it." },
    { name: "Old beard", short: "beard", color: [168, 224, 214], note: "it lives on dew, on open rock, in clean air." },
    { name: "Rain jelly", short: "jelly", color: [51, 77, 41], note: "it wants shade, long rain and clean air, and it leaves nitrogen behind." },
  ];
  const SMOKE = "smoke";
  const FARM = "farm";
  // What a tap leaves that is not a lichen
  const SOURCES = {
    [SMOKE]: { title: "A tap lets smoke rise, or puts one out", color: [150, 144, 138] },
    [FARM]: { title: "A tap puts a farm there, or takes one away", color: [205, 196, 92] },
  };
  const FIRST_PICK = 1;

  // What is shown under the lichens
  const LAYERS = [
    { name: "rock", hint: "The rock: paler where the sun reaches it, darker in the cracks." },
    { name: "light", hint: "Light and wind. Bright rock is open to both, and dries first." },
    { name: "water", hint: "Water the rock holds. Blue cracks and rough rock stay wet longest." },
    { name: "soil", hint: "Soil the lichens have made, greener where a jelly left nitrogen." },
  ];
  const SHADE = [77, 79, 84];
  const SUNLIT = [148, 145, 138];
  const DARK = [20, 20, 36];
  const BRIGHT = [255, 219, 89];
  const DRY = [51, 43, 36];
  const WET = [64, 158, 242];
  const EARTH = [115, 71, 31];
  const GREEN = [77, 191, 89];
  const SOOT = [46, 40, 38];
  const AMMONIA = [205, 196, 92];

  const canvas = document.getElementById("rock");
  const header = document.querySelector(".top");
  const dock = document.querySelector(".dock");
  const hint = document.getElementById("hint");
  const statYear = document.getElementById("stat-year");
  const statRain = document.getElementById("stat-rain");
  const statBare = document.getElementById("stat-bare");
  const picks = document.getElementById("picks");
  const btnWetter = document.getElementById("btn-wetter");
  const btnDrier = document.getElementById("btn-drier");
  const btnUnder = document.getElementById("btn-under");
  const btnPause = document.getElementById("btn-pause");
  const btnReset = document.getElementById("btn-reset");
  const ctx = canvas.getContext("2d", { alpha: false });

  const marks = [];
  const covers = [];

  let engine = null;
  let GRID = 1;
  let rockImage = null;
  let rockCanvas = null;
  let relief = null;
  let width = 0;
  let height = 0;
  let dpr = 1;
  let cell = 4;
  let left = 0;
  let top = 0;
  let paused = false;
  let frame = 0;
  let lastTime = 0;
  let owed = 0;
  let pick = FIRST_PICK;
  let layer = 0;
  let settled = false;
  let halfTaken = false;
  let full = false;
  let bare = 1;

  function clamp(v, a, b) {
    return Math.max(a, Math.min(b, v));
  }

  function rand(a, b) {
    return a + Math.random() * (b - a);
  }

  function mix(from, to, t) {
    const s = clamp(t, 0, 1);
    return [from[0] + (to[0] - from[0]) * s, from[1] + (to[1] - from[1]) * s, from[2] + (to[2] - from[2]) * s];
  }

  // A render buffer of the engine. Only good until the next engine call that
  // is not a _ptr/_len getter, so views are taken again every frame.
  function view(name, stride) {
    const len = engine[`lichen_${name}_len`]();
    return new Float32Array(engine.memory.buffer, engine[`lichen_${name}_ptr`](), len * stride);
  }

  // The boulder lies between the header and the dock
  function resize() {
    dpr = Math.min(window.devicePixelRatio || 1, 2);
    width = canvas.clientWidth;
    height = canvas.clientHeight;
    canvas.width = Math.max(1, Math.floor(width * dpr));
    canvas.height = Math.max(1, Math.floor(height * dpr));
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const from = header.getBoundingClientRect().bottom;
    const to = dock.getBoundingClientRect().top;
    const side = Math.max(120, Math.min(width - 16, to - from - 16));
    cell = side / GRID;
    left = (width - side) / 2;
    top = Math.max(0, from + (to - from - side) / 2);
  }

  function worldToGrid(px, py) {
    return { x: (px - left) / cell, y: (py - top) / cell };
  }

  function gridToWorld(x, y) {
    return { x: left + x * cell, y: top + y * cell };
  }

  function percent(share) {
    const value = share * 100;
    return `${value.toFixed(value < 9.95 ? 1 : 0)}%`;
  }

  function newSeed() {
    const asked = Number(new URLSearchParams(location.search).get("seed"));
    if (Number.isInteger(asked) && asked > 0) return asked >>> 0;
    return (Math.random() * 0x100000000) >>> 0;
  }

  function seedWorld() {
    // The rain stays as it was set
    const showers = engine.lichen_showers();
    engine.lichen_new(newSeed());
    if (showers > 0) engine.lichen_set_showers(showers);
    GRID = engine.lichen_grid_size();
    rockImage = new ImageData(GRID, GRID);
    rockCanvas = rockCanvas || document.createElement("canvas");
    rockCanvas.width = GRID;
    rockCanvas.height = GRID;

    // A boulder is round: lit from the upper right, darker towards its rim
    relief = new Float32Array(GRID * GRID);
    for (let y = 0; y < GRID; y++) {
      for (let x = 0; x < GRID; x++) {
        const dx = (x + 0.5) / GRID - 0.5;
        const dy = (y + 0.5) / GRID - 0.5;
        const out = Math.hypot(dx, dy) * 2;
        relief[y * GRID + x] = 1.06 - 0.3 * out * out * out + 0.1 * dx - 0.14 * dy;
      }
    }

    marks.length = 0;
    frame = 0;
    owed = 0;
    paused = false;
    settled = false;
    halfTaken = false;
    full = false;
    bare = 1;
    btnPause.textContent = "pause";
    hint.textContent = "Bare rock. The first fragments are on the wind…";
    resize();
  }

  function live(now) {
    owed = Math.min(owed + ((now - lastTime) / 1000) * DAYS_PER_SECOND, MAX_DAYS_OWED);
    const started = performance.now();
    while (owed >= DAYS_PER_CALL && performance.now() - started < BUDGET_MS) {
      engine.lichen_step(DAYS_PER_CALL);
      owed -= DAYS_PER_CALL;
    }
  }

  function ground(i, rock, soil) {
    const exposure = rock[i * 2];
    const holding = rock[i * 2 + 1];
    if (layer === 1) return mix(DARK, BRIGHT, exposure);
    if (layer === 2) return mix(DRY, WET, holding);
    if (layer === 3) {
      const earth = mix(SHADE, EARTH, Math.sqrt(Math.min(soil[i * 2] / DEEP_SOIL, 1)));
      return mix(earth, GREEN, 0.7 * Math.sqrt(Math.min(soil[i * 2 + 1] / RICH_SOIL, 1)));
    }
    // Sunlit rock is paler, and the cracks that hold water darker
    return mix(SHADE, SUNLIT, exposure - 0.35 * (holding - 0.5));
  }

  // Whether the cell next to this one belongs to something else
  function atEdge(cells, x, y) {
    const i = (y * GRID + x) * 2;
    const other = (j) => cells[j] !== cells[i] || cells[j + 1] !== cells[i + 1];
    return (
      (x + 1 < GRID && other(i + 2)) ||
      (x > 0 && other(i - 2)) ||
      (y + 1 < GRID && other(i + GRID * 2)) ||
      (y > 0 && other(i - GRID * 2))
    );
  }

  function drawGround() {
    const side = GRID * cell;
    const glow = ctx.createRadialGradient(
      width / 2,
      top + side / 2,
      side * 0.25,
      width / 2,
      top + side / 2,
      Math.max(width, height) * 0.8
    );
    glow.addColorStop(0, "#222b27");
    glow.addColorStop(1, "#0b0f0d");
    ctx.fillStyle = glow;
    ctx.fillRect(0, 0, width, height);
  }

  function drawRock() {
    const cells = view("cells", 2);
    const rock = view("rock", 2);
    const air = view("air", 2);
    const soil = view("soil", 2);
    const data = rockImage.data;
    // Over another layer the lichens are let through, so that both can be read
    const opacity = layer === 0 ? 1 : 0.45;

    for (let y = 0; y < GRID; y++) {
      for (let x = 0; x < GRID; x++) {
        const i = y * GRID + x;
        const p = i * 4;
        const kind = cells[i * 2];
        if (kind < 0) {
          data[p + 3] = 0;
          continue;
        }
        let color = ground(i, rock, soil);
        if (kind > 0) {
          // Every thallus a shade of its own, to tell it from its neighbours
          const lichen = LICHENS[(kind - 1) % LICHENS.length].color;
          const shade = (0.82 + 0.18 * cells[i * 2 + 1]) * (atEdge(cells, x, y) ? 0.8 : 1);
          color = mix(color, [lichen[0] * shade, lichen[1] * shade, lichen[2] * shade], opacity);
        }
        // Smoke darkens the rock, and ammonia lies over it as a yellow haze
        color = mix(color, SOOT, 0.6 * Math.sqrt(air[i * 2]));
        color = mix(color, AMMONIA, 0.3 * Math.sqrt(air[i * 2 + 1]));
        const lit = relief[i];
        data[p] = clamp(color[0] * lit, 0, 255);
        data[p + 1] = clamp(color[1] * lit, 0, 255);
        data[p + 2] = clamp(color[2] * lit, 0, 255);
        data[p + 3] = 255;
      }
    }

    rockCanvas.getContext("2d").putImageData(rockImage, 0, 0);
    ctx.save();
    ctx.imageSmoothingEnabled = false;
    ctx.shadowColor = "rgba(4, 8, 6, 0.6)";
    ctx.shadowBlur = 30 * dpr;
    ctx.shadowOffsetX = -6 * dpr;
    ctx.shadowOffsetY = 14 * dpr;
    ctx.drawImage(rockCanvas, left, top, GRID * cell, GRID * cell);
    ctx.restore();
  }

  function drawSmoke(now) {
    const smoke = view("smoke", 2);
    for (let p = 0; p < smoke.length; p += 2) {
      const w = gridToWorld(smoke[p], smoke[p + 1]);
      ctx.fillStyle = "rgba(16, 14, 13, 0.85)";
      ctx.beginPath();
      ctx.arc(w.x, w.y, 3.5, 0, Math.PI * 2);
      ctx.fill();
      for (let puff = 0; puff < 4; puff++) {
        const rise = (now / 3600 + puff / 4 + p * 0.13) % 1;
        ctx.fillStyle = `rgba(190, 184, 176, ${0.3 * (1 - rise)})`;
        ctx.beginPath();
        ctx.arc(w.x + Math.sin(rise * 5 + puff + p) * 5 * rise, w.y - rise * 34, 3 + rise * 9, 0, Math.PI * 2);
        ctx.fill();
      }
    }
  }

  // A farm is a barn: a red wall under a dark roof
  function drawFarms() {
    const farms = view("farms", 2);
    for (let p = 0; p < farms.length; p += 2) {
      const w = gridToWorld(farms[p], farms[p + 1]);
      ctx.fillStyle = "rgba(16, 14, 13, 0.85)";
      ctx.fillRect(w.x - 7, w.y - 4, 14, 11);
      ctx.fillStyle = "#b5503c";
      ctx.fillRect(w.x - 5.5, w.y - 2.5, 11, 8);
      ctx.fillStyle = "#2b221c";
      ctx.beginPath();
      ctx.moveTo(w.x - 8.5, w.y - 2.5);
      ctx.lineTo(w.x, w.y - 10);
      ctx.lineTo(w.x + 8.5, w.y - 2.5);
      ctx.closePath();
      ctx.fill();
      ctx.fillStyle = "#f4e4c8";
      ctx.fillRect(w.x - 1.5, w.y + 1, 3, 4.5);
    }
  }

  function drawMarks() {
    for (const m of marks) {
      const w = gridToWorld(m.x, m.y);
      ctx.strokeStyle = `rgba(${m.color[0]}, ${m.color[1]}, ${m.color[2]}, ${0.8 * m.life})`;
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.arc(w.x, w.y, 6 + 22 * (1 - m.life), 0, Math.PI * 2);
      ctx.stroke();
      m.life -= 0.03;
    }
    for (let i = marks.length - 1; i >= 0; i--) {
      if (marks[i].life <= 0) marks.splice(i, 1);
    }
  }

  // A word when the garden reaches something worth one
  function tellStory(thalli, wasBare) {
    if (paused) return;
    if (!settled && thalli > 0) {
      settled = true;
      hint.textContent = "Something has settled. Tap the rock to sow a fragment of your own.";
    } else if (!halfTaken && bare < 0.5) {
      halfTaken = true;
      hint.textContent = "Half the rock is taken. Where two lichens meet, they push.";
    } else if (!full && bare < 0.1) {
      full = true;
      hint.textContent = "Hardly any bare rock is left. Only a loss makes room now.";
    } else if (bare - wasBare > A_LOSS) {
      full = false;
      hint.textContent = "A whole lichen has come off the rock: frost, a rockfall, a snail.";
    }
  }

  function updateHud() {
    const census = view("census", 3);
    let covered = 0;
    let thalli = 0;
    for (let s = 0; s < covers.length; s++) {
      covers[s].textContent = percent(census[s * 3]);
      covered += census[s * 3];
      thalli += census[s * 3 + 1];
    }
    const wasBare = bare;
    bare = Math.max(0, 1 - covered);
    statYear.textContent = `year ${Math.floor(engine.lichen_years())}`;
    statRain.textContent = `${Math.round(engine.lichen_showers())} showers a year`;
    statBare.textContent = `bare ${percent(bare)}`;
    tellStory(thalli, wasBare);
  }

  function tick(now) {
    if (!paused) live(now);
    lastTime = now;
    frame += 1;

    engine.lichen_render();
    drawGround();
    drawRock();
    drawSmoke(now);
    drawFarms();
    drawMarks();
    if (frame % 8 === 0) updateHud();
    requestAnimationFrame(tick);
  }

  function canvasPoint(event) {
    const rect = canvas.getBoundingClientRect();
    const t = event.touches ? event.touches[0] : event;
    return { x: t.clientX - rect.left, y: t.clientY - rect.top };
  }

  function sow(g) {
    const lichen = LICHENS[pick];
    let taken = engine.lichen_sow(pick, g.x, g.y);
    for (let i = 1; i < FRAGMENTS_PER_TAP; i++) {
      taken += engine.lichen_sow(pick, g.x + rand(-2, 2), g.y + rand(-2, 2));
    }
    if (taken > 0) {
      marks.push({ x: g.x, y: g.y, life: 1, color: lichen.color });
      hint.textContent = `${lichen.name}: ${lichen.note}`;
      return;
    }
    engine.lichen_render();
    const inside = g.x >= 0 && g.y >= 0 && g.x < GRID && g.y < GRID;
    const here = inside ? view("cells", 2)[(Math.floor(g.y) * GRID + Math.floor(g.x)) * 2] : -1;
    hint.textContent = here < 0 ? "Only the rock will do." : "That spot is taken. A fragment needs bare rock.";
  }

  // A tap on a smoke or a farm takes it away again, and what it gave off with it
  function putOut(g) {
    const what = engine.lichen_put_out(g.x, g.y);
    if (what === 0) return false;
    marks.push({ x: g.x, y: g.y, life: 1, color: [243, 234, 215] });
    hint.textContent =
      what === 1
        ? "The smoke is out and the air is clean. Watch who comes back, and in what order."
        : "The farm is gone, and its ammonia with it. The beard and the jelly can come back.";
    return true;
  }

  function smoke(g) {
    if (putOut(g)) return;
    if (engine.lichen_smoke(g.x, g.y)) {
      marks.push({ x: g.x, y: g.y, life: 1, color: [190, 184, 176] });
      hint.textContent = "Smoke. The jelly and the beard will not stand it; the crust will.";
    } else {
      hint.textContent = "That is smoke enough. Tap a smoke to put it out.";
    }
  }

  function farm(g) {
    if (putOut(g)) return;
    if (engine.lichen_farm(g.x, g.y)) {
      marks.push({ x: g.x, y: g.y, life: 1, color: AMMONIA });
      hint.textContent = "A farm. Its ammonia feeds the rosette; the beard and the jelly sicken in it.";
    } else {
      hint.textContent = "That is farms enough. Tap a farm to take it away.";
    }
  }

  function choose(next) {
    pick = next;
    for (const button of picks.children) {
      button.setAttribute("aria-pressed", String(button.dataset.pick === String(pick)));
    }
    if (pick === SMOKE) {
      hint.textContent = "A tap now lets smoke rise. Tap a smoke to put it out again.";
    } else if (pick === FARM) {
      hint.textContent = "A tap now puts a farm there, with ammonia in the air around it.";
    } else {
      hint.textContent = `A tap now sows ${LICHENS[pick].name}: ${LICHENS[pick].note}`;
    }
  }

  function addPick(key, color, label) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "pill pick";
    button.dataset.pick = String(key);
    button.title = SOURCES[key] ? SOURCES[key].title : `A tap sows ${LICHENS[key].name}`;
    const dot = document.createElement("i");
    dot.className = "dot";
    dot.style.background = `rgb(${color[0]}, ${color[1]}, ${color[2]})`;
    button.append(dot, label);
    button.addEventListener("click", () => choose(key));
    picks.append(button);
    return button;
  }

  function rain(factor) {
    const before = engine.lichen_showers();
    engine.lichen_set_showers(before * factor);
    const now = engine.lichen_showers();
    statRain.textContent = `${Math.round(now)} showers a year`;
    if (now === before) {
      hint.textContent = factor > 1 ? "It hardly stops raining as it is." : "Any drier and nothing would wake.";
    } else if (factor > 1) {
      hint.textContent = "More showers. The jelly drinks them; the beard, with only its dew, is crowded out.";
    } else {
      hint.textContent = "Fewer showers. The beard has its dew; the jelly and the rosette go thirsty.";
    }
  }

  function wireControls() {
    LICHENS.slice(0, engine.lichen_species()).forEach((lichen, species) => {
      const cover = document.createElement("b");
      cover.textContent = percent(0);
      addPick(species, lichen.color, `${lichen.short} `).append(cover);
      covers.push(cover);
    });
    for (const source of [SMOKE, FARM]) addPick(source, SOURCES[source].color, source);
    choose(FIRST_PICK);

    canvas.addEventListener("pointerdown", (event) => {
      event.preventDefault();
      const p = canvasPoint(event);
      const g = worldToGrid(p.x, p.y);
      if (pick === SMOKE) smoke(g);
      else if (pick === FARM) farm(g);
      else sow(g);
    });

    btnWetter.addEventListener("click", () => rain(RAIN_STEP));
    btnDrier.addEventListener("click", () => rain(1 / RAIN_STEP));

    btnUnder.addEventListener("click", () => {
      layer = (layer + 1) % LAYERS.length;
      btnUnder.textContent = `under: ${LAYERS[layer].name}`;
      hint.textContent = LAYERS[layer].hint;
    });

    btnPause.addEventListener("click", () => {
      paused = !paused;
      btnPause.textContent = paused ? "grow" : "pause";
      hint.textContent = paused ? "The years stand still." : "Ten years a second again.";
    });

    btnReset.addEventListener("click", () => {
      seedWorld();
      updateHud();
    });

    // The dock grows and shrinks with what its pills say
    new ResizeObserver(resize).observe(dock);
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
    hint.textContent = "Bare rock. The first fragments are on the wind…";
    updateHud();
    requestAnimationFrame((now) => {
      lastTime = now;
      requestAnimationFrame(tick);
    });
  }

  start();
})();
