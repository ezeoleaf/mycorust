(() => {
  // The simulation itself is the Rust cordyceps engine (crates/mycorust-wasm),
  // built to mycorust.wasm by `make web`. This file only draws it and passes
  // on taps.
  const ENGINE_URL = "./mycorust.wasm";
  // How fast time goes, in days a second
  const SPEEDS = [
    { name: "ants", days: 0.3, hint: "Slow enough to watch the ants walk: a day in three seconds." },
    { name: "days", days: 4, hint: "Four days a second." },
    { name: "seasons", days: 45, hint: "A year in eight seconds." },
  ];
  const FIRST_SPEED = 1;
  const STEPS_PER_CALL = 18;
  // Seconds of time the garden may fall behind before it lets the rest go
  const MAX_SECONDS_OWED = 0.25;
  // Time one frame may spend living its steps; a slow device gets slower days
  const BUDGET_MS = 10;
  const DAYS_IN_YEAR = 365;
  const RAIN_STEP = 1.25;
  // Spores on a cell at which their haze is at its thickest
  const THICK_SPORES = 0.004;
  // Dead ants with the fungus alive in them that make a wave, and that end one
  const A_WAVE = 20;
  const A_LULL = 5;

  // What a forager is doing, as the engine numbers it
  const ANTS = [
    { color: [243, 234, 215], size: 1 },
    // On her way home with food
    { color: [255, 224, 140], size: 1 },
    // With the fungus in her
    { color: [235, 90, 80], size: 1.25 },
    // Off the trail on her last morning
    { color: [235, 90, 80], size: 1.6, ring: true },
  ];

  // How far a dead ant has got, as the engine numbers it, and the key each is counted under
  const GROWING = 0;
  const RIPE = 1;
  const STAGE_KEYS = [0, 1, 3, 2, 3];
  const KEYS = [
    { name: "growing", color: [240, 160, 60], title: "A dead ant on a leaf, with a stalk growing out of her head" },
    { name: "ripe", color: [255, 236, 150], title: "A dead ant with a ripe stalk, which sheds spores on damp nights" },
    { name: "taken", color: [190, 220, 235], title: "A dead ant another fungus has grown over: she sheds nothing" },
    { name: "husks", color: [140, 128, 112], title: "A dead ant with nothing alive in her: spent, or dried out" },
  ];

  const DEAD = "dead";
  const FOOD = "food";
  // What a tap leaves
  const PICKS = {
    [DEAD]: { label: "hang a dead ant", title: "A tap hangs a dead ant with a ripe stalk", color: KEYS[RIPE].color },
    [FOOD]: { label: "food", title: "A tap puts food there, or takes it away", color: [160, 214, 96] },
  };

  // What is shown under the ants
  const LAYERS = [
    { name: "floor", hint: "The forest floor: green thickets, pale trails, and a violet haze where spores lie." },
    { name: "damp", hint: "Undergrowth. Blue thickets keep the air damp, and here a stalk needs damp air to grow." },
    { name: "spores", hint: "Spores on the ground. They fall under ripe stalks on damp nights, and do not last." },
    { name: "trails", hint: "Trails. An ant with food marks her way home, and the others follow the smell." },
  ];
  const LITTER = [74, 60, 44];
  const THICKET = [40, 74, 44];
  const PATH = [226, 208, 164];
  const SPORES = [188, 122, 250];
  const DARK = [18, 20, 26];
  const DRY = [62, 50, 38];
  const WET = [64, 158, 242];
  const NEST = [120, 86, 58];

  const canvas = document.getElementById("floor");
  const header = document.querySelector(".top");
  const dock = document.querySelector(".dock");
  const hint = document.getElementById("hint");
  const statYear = document.getElementById("stat-year");
  const statRain = document.getElementById("stat-rain");
  const statColony = document.getElementById("stat-colony");
  const statInfected = document.getElementById("stat-infected");
  const dead = document.getElementById("dead");
  const picks = document.getElementById("picks");
  const btnWetter = document.getElementById("btn-wetter");
  const btnDrier = document.getElementById("btn-drier");
  const btnSpeed = document.getElementById("btn-speed");
  const btnUnder = document.getElementById("btn-under");
  const btnPause = document.getElementById("btn-pause");
  const btnReset = document.getElementById("btn-reset");
  const ctx = canvas.getContext("2d", { alpha: false });

  const marks = [];
  const counts = [];

  let engine = null;
  let GRID = 1;
  let STEPS = 1;
  let floorImage = null;
  let floorCanvas = null;
  let litter = null;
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
  let pick = DEAD;
  let layer = 0;
  let speed = FIRST_SPEED;
  let told = {};
  let wave = false;
  let quiet = false;

  function clamp(v, a, b) {
    return Math.max(a, Math.min(b, v));
  }

  function mix(from, to, t) {
    const s = clamp(t, 0, 1);
    return [from[0] + (to[0] - from[0]) * s, from[1] + (to[1] - from[1]) * s, from[2] + (to[2] - from[2]) * s];
  }

  function rgb(color, alpha = 1) {
    return `rgba(${color[0]}, ${color[1]}, ${color[2]}, ${alpha})`;
  }

  // A render buffer of the engine. Only good until the next engine call that
  // is not a _ptr/_len getter, so views are taken again every frame.
  function view(name, stride) {
    const len = engine[`cordyceps_${name}_len`]();
    return new Float32Array(engine.memory.buffer, engine[`cordyceps_${name}_ptr`](), len * stride);
  }

  // The floor lies between the header and the dock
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

  function newSeed() {
    const asked = Number(new URLSearchParams(location.search).get("seed"));
    if (Number.isInteger(asked) && asked > 0) return asked >>> 0;
    return (Math.random() * 0x100000000) >>> 0;
  }

  function seedWorld() {
    // The rain stays as it was set
    const rainy = engine.cordyceps_rainy_days();
    engine.cordyceps_new(newSeed());
    if (rainy > 0) engine.cordyceps_set_rainy_days(rainy);
    GRID = engine.cordyceps_grid_size();
    STEPS = engine.cordyceps_steps_in_day();
    floorImage = new ImageData(GRID, GRID);
    floorCanvas = floorCanvas || document.createElement("canvas");
    floorCanvas.width = GRID;
    floorCanvas.height = GRID;

    // Leaf litter is not all one shade
    litter = new Float32Array(GRID * GRID);
    for (let i = 0; i < litter.length; i++) litter[i] = 0.9 + 0.2 * Math.random();

    marks.length = 0;
    frame = 0;
    owed = 0;
    paused = false;
    told = {};
    wave = false;
    quiet = false;
    btnPause.textContent = "pause";
    hint.textContent = "A colony at work. A few dead ants hang beside its trails…";
    resize();
  }

  function live(now) {
    const pace = SPEEDS[speed].days * STEPS;
    owed = Math.min(owed + ((now - lastTime) / 1000) * pace, Math.max(1, MAX_SECONDS_OWED * pace));
    const started = performance.now();
    while (owed >= 1 && performance.now() - started < BUDGET_MS) {
      const steps = Math.min(Math.floor(owed), STEPS_PER_CALL);
      engine.cordyceps_step(steps);
      owed -= steps;
    }
  }

  function ground(i, floor, lying) {
    const trail = Math.sqrt(lying[i * 2]);
    const spores = Math.sqrt(Math.min(lying[i * 2 + 1] / THICK_SPORES, 1));
    if (layer === 1) return mix(DRY, WET, floor[i]);
    if (layer === 2) return mix(DARK, SPORES, spores);
    if (layer === 3) return mix(DARK, PATH, trail);
    const leaves = mix(LITTER, THICKET, floor[i]);
    const shade = litter[i];
    const trodden = mix([leaves[0] * shade, leaves[1] * shade, leaves[2] * shade], PATH, 0.6 * trail);
    return mix(trodden, SPORES, 0.6 * spores);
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
    glow.addColorStop(0, "#1f2a1f");
    glow.addColorStop(1, "#0a0e0b");
    ctx.fillStyle = glow;
    ctx.fillRect(0, 0, width, height);
  }

  function drawFloor() {
    const floor = view("floor", 1);
    const lying = view("ground", 2);
    const data = floorImage.data;
    for (let i = 0; i < GRID * GRID; i++) {
      const color = ground(i, floor, lying);
      const p = i * 4;
      data[p] = color[0];
      data[p + 1] = color[1];
      data[p + 2] = color[2];
      data[p + 3] = 255;
    }

    floorCanvas.getContext("2d").putImageData(floorImage, 0, 0);
    ctx.save();
    ctx.imageSmoothingEnabled = false;
    ctx.shadowColor = "rgba(4, 8, 6, 0.6)";
    ctx.shadowBlur = 30 * dpr;
    ctx.shadowOffsetX = -6 * dpr;
    ctx.shadowOffsetY = 14 * dpr;
    ctx.drawImage(floorCanvas, left, top, GRID * cell, GRID * cell);
    ctx.restore();
  }

  // The nest is a mound of earth with a way in
  function drawNest() {
    const nest = view("nest", 2);
    const w = gridToWorld(nest[0], nest[1]);
    const r = 2.6 * cell;
    const mound = ctx.createRadialGradient(w.x - r * 0.3, w.y - r * 0.3, r * 0.1, w.x, w.y, r);
    mound.addColorStop(0, rgb(mix(NEST, [255, 255, 255], 0.25)));
    mound.addColorStop(1, rgb(mix(NEST, [0, 0, 0], 0.35)));
    ctx.fillStyle = mound;
    ctx.beginPath();
    ctx.arc(w.x, w.y, r, 0, Math.PI * 2);
    ctx.fill();
    ctx.fillStyle = "rgba(20, 13, 9, 0.9)";
    ctx.beginPath();
    ctx.arc(w.x, w.y, r * 0.3, 0, Math.PI * 2);
    ctx.fill();
  }

  // Food is a patch of green with a few leaves on it, as wide as an ant can load up from
  function drawFood() {
    const food = view("food", 2);
    const leaf = PICKS[FOOD].color;
    for (let p = 0; p < food.length; p += 2) {
      const w = gridToWorld(food[p], food[p + 1]);
      ctx.fillStyle = rgb(leaf, 0.22);
      ctx.beginPath();
      ctx.arc(w.x, w.y, 3 * cell, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillStyle = rgb(leaf, 0.9);
      for (let i = 0; i < 5; i++) {
        const turn = (i / 5) * Math.PI * 2 + p;
        const out = i === 0 ? 0 : 1.5 * cell;
        ctx.beginPath();
        ctx.arc(w.x + Math.cos(turn) * out, w.y + Math.sin(turn) * out, Math.max(1.5, 0.6 * cell), 0, Math.PI * 2);
        ctx.fill();
      }
    }
  }

  // A dead ant with the fungus alive in her is a diamond, and a husk a small square
  function drawDead() {
    const hanging = view("dead", 3);
    const size = clamp(cell * 0.6, 2.2, 5);
    const tally = [0, 0, 0, 0];
    for (const living of [false, true]) {
      for (let p = 0; p < hanging.length; p += 3) {
        const stage = hanging[p + 2];
        if ((stage === GROWING || stage === RIPE) !== living) continue;
        const key = STAGE_KEYS[stage];
        tally[key] += 1;
        const w = gridToWorld(hanging[p], hanging[p + 1]);
        ctx.fillStyle = rgb(KEYS[key].color);
        ctx.strokeStyle = "rgba(20, 13, 9, 0.85)";
        ctx.lineWidth = 1;
        if (!living) {
          ctx.fillRect(w.x - size * 0.5, w.y - size * 0.5, size, size);
          ctx.strokeRect(w.x - size * 0.5, w.y - size * 0.5, size, size);
          continue;
        }
        const reach = stage === RIPE ? size * 1.25 : size * 0.9;
        ctx.beginPath();
        ctx.moveTo(w.x, w.y - reach);
        ctx.lineTo(w.x + reach, w.y);
        ctx.lineTo(w.x, w.y + reach);
        ctx.lineTo(w.x - reach, w.y);
        ctx.closePath();
        ctx.fill();
        ctx.stroke();
      }
    }
    return tally;
  }

  function drawAnts() {
    const ants = view("ants", 3);
    const size = clamp(cell * 0.4, 1.3, 3);
    for (let p = 0; p < ants.length; p += 3) {
      const ant = ANTS[ants[p + 2]] || ANTS[0];
      const w = gridToWorld(ants[p], ants[p + 1]);
      ctx.fillStyle = rgb(ant.color);
      ctx.beginPath();
      ctx.arc(w.x, w.y, size * ant.size, 0, Math.PI * 2);
      ctx.fill();
      if (ant.ring) {
        ctx.strokeStyle = "rgba(255, 250, 240, 0.9)";
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        ctx.arc(w.x, w.y, size * ant.size + 2.5, 0, Math.PI * 2);
        ctx.stroke();
      }
    }
  }

  function drawMarks() {
    for (const m of marks) {
      const w = gridToWorld(m.x, m.y);
      ctx.strokeStyle = rgb(m.color, 0.8 * m.life);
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

  // The one record of the census, by name
  function census() {
    const c = view("census", 12);
    return {
      colony: c[0],
      infected: c[2],
      infections: c[6],
      bitten: c[7],
      fruited: c[8],
      taken: c[9],
      dried: c[10],
    };
  }

  // A word when the garden reaches something worth one, and only the first time
  function tell(what, words) {
    if (told[what]) return false;
    told[what] = true;
    hint.textContent = words;
    return true;
  }

  function tellStory(c, tally) {
    if (paused) return;
    const alive = tally[GROWING] + tally[RIPE];
    if (c.colony === 0) {
      tell("gone", "The colony is gone. No colony lasts without food.");
    } else if (c.infections > 0 && tell("caught", "A forager has caught a spore under a dead ant. She goes on working, and nothing shows yet.")) {
      quiet = false;
    } else if (c.bitten > 0 && tell("bit", "An ant with the fungus left the trail this morning, climbed, and bit into a leaf at noon.")) {
      // Said once
    } else if (c.fruited > 0 && tell("ripe", "A stalk has grown out of a dead ant and is ripe. Its spores fall where the others walk.")) {
      // Said once
    } else if (c.taken > 0 && tell("taken", "Another fungus has grown over a dead ant. She sheds nothing now.")) {
      // Said once
    } else if (c.dried > 0 && tell("dried", "A stalk has dried out before it was ripe. It needs damp air.")) {
      // Said once
    } else if (!wave && alive >= A_WAVE) {
      wave = true;
      hint.textContent = `A wave: ${alive} dead ants hang by the trails with the fungus alive in them.`;
    } else if (wave && alive < A_LULL) {
      wave = false;
      hint.textContent = "The wave has passed. The colony is still there.";
    } else if (!quiet && told.caught && alive === 0 && c.infected === 0) {
      quiet = true;
      wave = false;
      hint.textContent = "The fungus has gone quiet. A spore from elsewhere will bring it back.";
    } else if (quiet && c.infected > 0) {
      quiet = false;
      hint.textContent = "It is back: a forager has caught a spore.";
    }
  }

  function when() {
    const days = engine.cordyceps_days();
    const year = `year ${Math.floor(days / DAYS_IN_YEAR)}`;
    if (SPEEDS[speed].days > 10) return year;
    const day = `${year} · day ${Math.floor(days % DAYS_IN_YEAR) + 1}`;
    if (SPEEDS[speed].days > 1) return day;
    const minutes = Math.floor((days % 1) * 24 * 60);
    return `${day} · ${String(Math.floor(minutes / 60)).padStart(2, "0")}:${String(minutes % 60).padStart(2, "0")}`;
  }

  function updateHud(tally) {
    const c = census();
    for (let k = 0; k < counts.length; k++) counts[k].textContent = String(tally[k]);
    statYear.textContent = when();
    statRain.textContent = `${Math.round(engine.cordyceps_rainy_days())} rainy days a year`;
    statColony.textContent = `${c.colony} ants`;
    statInfected.textContent = `${c.infected} with the fungus`;
    tellStory(c, tally);
  }

  function draw() {
    engine.cordyceps_render();
    drawGround();
    drawFloor();
    drawNest();
    drawFood();
    const tally = drawDead();
    drawAnts();
    drawMarks();
    return tally;
  }

  function tick(now) {
    if (!paused) live(now);
    lastTime = now;
    frame += 1;

    const tally = draw();
    if (frame % 8 === 0) updateHud(tally);
    requestAnimationFrame(tick);
  }

  function canvasPoint(event) {
    const rect = canvas.getBoundingClientRect();
    const t = event.touches ? event.touches[0] : event;
    return { x: t.clientX - rect.left, y: t.clientY - rect.top };
  }

  function onFloor(g) {
    return g.x >= 0 && g.y >= 0 && g.x < GRID && g.y < GRID;
  }

  function hang(g) {
    if (engine.cordyceps_hang(g.x, g.y)) {
      marks.push({ x: g.x, y: g.y, life: 1, color: PICKS[DEAD].color });
      hint.textContent = "A dead ant under a leaf, a hand above the ground, her stalk ripe. Watch who walks under her.";
    } else {
      hint.textContent = onFloor(g) ? "Not over the nest." : "Only over the forest floor.";
    }
  }

  // A tap on food takes it away again
  function feed(g) {
    if (engine.cordyceps_clear(g.x, g.y)) {
      marks.push({ x: g.x, y: g.y, life: 1, color: [243, 234, 215] });
      hint.textContent =
        engine.cordyceps_food_len() > 0
          ? "That food is gone. The trail to it fades in a few days."
          : "No food is left. A colony with nothing to eat starves.";
    } else if (engine.cordyceps_feed(g.x, g.y)) {
      marks.push({ x: g.x, y: g.y, life: 1, color: PICKS[FOOD].color });
      hint.textContent = "Food. The first forager to find it marks her way home, and the others follow.";
    } else if (!onFloor(g)) {
      hint.textContent = "Only on the forest floor.";
    } else {
      hint.textContent = "No room for food there: not on the doorstep of the nest, and only so much of it. Tap food to take it away.";
    }
  }

  function choose(next) {
    pick = next;
    for (const button of picks.children) {
      button.setAttribute("aria-pressed", String(button.dataset.pick === pick));
    }
    hint.textContent =
      pick === DEAD
        ? "A tap now hangs a dead ant with a ripe stalk over that spot."
        : "A tap now puts food there. Tap food to take it away again.";
  }

  function addPick(key) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "pill pick";
    button.dataset.pick = key;
    button.title = PICKS[key].title;
    const dot = document.createElement("i");
    dot.className = "dot";
    dot.style.background = rgb(PICKS[key].color);
    button.append(dot, PICKS[key].label);
    button.addEventListener("click", () => choose(key));
    picks.append(button);
  }

  // What the marks on the floor are, and how many of each there are
  function addKey(key) {
    const pill = document.createElement("span");
    pill.className = "pill key";
    pill.title = key.title;
    const dot = document.createElement("i");
    dot.className = "dot";
    dot.style.background = rgb(key.color);
    const count = document.createElement("b");
    count.textContent = "0";
    pill.append(dot, `${key.name} `, count);
    dead.append(pill);
    counts.push(count);
  }

  function rain(factor) {
    const before = engine.cordyceps_rainy_days();
    engine.cordyceps_set_rainy_days(before * factor);
    const now = engine.cordyceps_rainy_days();
    statRain.textContent = `${Math.round(now)} rainy days a year`;
    if (now === before) {
      hint.textContent = factor > 1 ? "It rains nearly every day as it is." : "Any drier and hardly a stalk would grow.";
    } else if (factor > 1) {
      hint.textContent = "More rainy days. Here a stalk grows in damp air, so more of them get ripe.";
    } else {
      hint.textContent = "Fewer rainy days. More stalks dry out before they are ripe, most of all in the open.";
    }
  }

  function wireControls() {
    KEYS.forEach(addKey);
    for (const key of [DEAD, FOOD]) addPick(key);
    choose(DEAD);

    canvas.addEventListener("pointerdown", (event) => {
      event.preventDefault();
      const p = canvasPoint(event);
      const g = worldToGrid(p.x, p.y);
      if (pick === DEAD) hang(g);
      else feed(g);
    });

    btnWetter.addEventListener("click", () => rain(RAIN_STEP));
    btnDrier.addEventListener("click", () => rain(1 / RAIN_STEP));

    btnSpeed.addEventListener("click", () => {
      speed = (speed + 1) % SPEEDS.length;
      owed = 0;
      btnSpeed.textContent = SPEEDS[speed].name;
      hint.textContent = SPEEDS[speed].hint;
      statYear.textContent = when();
    });

    btnUnder.addEventListener("click", () => {
      layer = (layer + 1) % LAYERS.length;
      btnUnder.textContent = `under: ${LAYERS[layer].name}`;
      hint.textContent = LAYERS[layer].hint;
    });

    btnPause.addEventListener("click", () => {
      paused = !paused;
      btnPause.textContent = paused ? "go" : "pause";
      hint.textContent = paused ? "The forest stands still." : SPEEDS[speed].hint;
    });

    btnReset.addEventListener("click", () => {
      seedWorld();
      updateHud(draw());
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
    btnSpeed.textContent = SPEEDS[speed].name;
    hint.textContent = "A colony at work. A few dead ants hang beside its trails…";
    updateHud(draw());
    requestAnimationFrame((now) => {
      lastTime = now;
      requestAnimationFrame(tick);
    });
  }

  start();
})();
