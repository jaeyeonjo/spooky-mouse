// The idle-time slider. The app owns the list of allowed times and the
// current value; this page only moves between them.
const { invoke } = window.__TAURI__.core;

const slider = document.getElementById("idle");
const value = document.getElementById("value");
const ticks = document.getElementById("ticks");

// Stops that get a label under the slider.
const TICK_SECS = [5, 60, 300, 900, 3600];

let stops = [];

function label(secs) {
  if (secs % 3600 === 0) return plural(secs / 3600, "hour");
  if (secs % 60 === 0) return plural(secs / 60, "minute");
  return plural(secs, "second");
}

function plural(count, unit) {
  return `${count} ${unit}${count === 1 ? "" : "s"}`;
}

function shortLabel(secs) {
  if (secs % 3600 === 0) return `${secs / 3600} hour`;
  if (secs % 60 === 0) return `${secs / 60} min`;
  return `${secs} sec`;
}

function showValue() {
  value.textContent = label(stops[Number(slider.value)]);
}

function drawTicks() {
  ticks.replaceChildren();
  const last = stops.length - 1;
  for (const secs of TICK_SECS) {
    const index = stops.indexOf(secs);
    if (index < 0) continue;
    const tick = document.createElement("span");
    tick.textContent = shortLabel(secs);
    tick.style.left = `${(index / last) * 100}%`;
    ticks.append(tick);
  }
}

async function load() {
  const settings = await invoke("idle_settings");
  const firstLoad = stops.length === 0;
  stops = settings.stops;
  slider.max = String(stops.length - 1);
  const index = stops.indexOf(settings.current);
  slider.value = String(index < 0 ? 0 : index);
  showValue();
  if (firstLoad) drawTicks();
}

async function save() {
  try {
    await invoke("set_idle_secs", { secs: stops[Number(slider.value)] });
  } catch (error) {
    console.error(error);
    await load();
  }
}

slider.addEventListener("input", showValue);
// Saved once the slider is let go, not on every step of a drag.
slider.addEventListener("change", save);
// The menu may have changed the value while this window was in the back.
window.addEventListener("focus", load);
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") window.close();
});

load();
