const NORTE = {
  name: "Norte",
  signature: "Blue accent, soft cards, mobile bottom navigation and a visible focus ring.",
  concept:
    "Direct clarity: neutral surfaces, subtle depth and a calm hierarchy for controlling the PC without visual noise.",
  risk:
    "May feel too quiet in game mode; gamepad overlays need a little more energy to compete with the stream.",
  palette:
    "Base #0F1115 · Surface #171A1F · Text #F3F5F8 · Accent #479EF5 · Danger #F26E6E",
  typography:
    "Segoe UI Variable / Segoe UI / system-ui · 12/14/16/20/28/40 · 400/600/700 · mono for metrics",
  shape:
    "Radii 4/6/10 · 1px border · subtle shadows · blue focus ring",
  motion:
    "120–160 ms · cubic-bezier(.2,0,0,1) · short, restrained transitions",
  tokens: [
    ["--color-bg", "#0F1115", "Page background"],
    ["--color-surface", "#171A1F", "Cards and panels"],
    ["--color-surface-raised", "#20242B", "Raised surface"],
    ["--color-border", "#2E333B", "Default borders"],
    ["--color-text", "#F3F5F8", "Primary text"],
    ["--color-text-muted", "#A5ADB8", "Secondary text"],
    ["--color-accent", "#479EF5", "Actions and focus"],
    ["--color-danger", "#F26E6E", "Destructive and error"],
    ["--color-success", "#62D98B", "Online and permission"],
    ["--color-warning", "#F2C94C", "Warning and pending"],
    ["--color-info", "#7AB8FF", "Information"],
  ],
  extra: [
    ["--radius-md", "6px"],
    ["--border-width", "1px"],
    ["--motion-fast", "120ms"],
  ],
};

function renderSystem() {
  document.getElementById("meta-name").textContent = NORTE.name;
  document.getElementById("meta-signature").textContent = NORTE.signature;
  document.getElementById("meta-concept").textContent = NORTE.concept;
  document.getElementById("meta-palette").textContent = NORTE.palette;
  document.getElementById("meta-type").textContent = NORTE.typography;
  document.getElementById("meta-shape").textContent = NORTE.shape;
  document.getElementById("meta-motion").textContent = NORTE.motion;
  document.getElementById("meta-risk").textContent = NORTE.risk;

  renderSwatches();
  renderTokenCode();
}

function renderSwatches() {
  const container = document.getElementById("color-swatches");
  container.replaceChildren();

  NORTE.tokens.forEach(([token, value, role]) => {
    const item = document.createElement("div");
    item.className = "swatch";

    const chip = document.createElement("span");
    chip.className = "swatch-chip";
    chip.style.background = value;
    chip.setAttribute("aria-hidden", "true");

    const meta = document.createElement("div");
    meta.className = "swatch-meta";

    const code = document.createElement("code");
    code.textContent = `${token}: ${value}`;

    const label = document.createElement("span");
    label.textContent = role;

    meta.append(code, label);
    item.append(chip, meta);
    container.append(item);
  });
}

function renderTokenCode() {
  const lines = [":root {"];
  NORTE.tokens.forEach(([token, value]) => {
    lines.push(`  ${token}: ${value};`);
  });
  NORTE.extra.forEach(([token, value]) => {
    lines.push(`  ${token}: ${value};`);
  });
  lines.push("}");
  document.getElementById("token-code").textContent = lines.join("\n");
}

async function copyTokens() {
  const text = document.getElementById("token-code").textContent;
  const status = document.getElementById("copy-status");
  try {
    await navigator.clipboard.writeText(text);
    status.textContent = "Copied";
  } catch {
    const selection = window.getSelection();
    const range = document.createRange();
    range.selectNodeContents(document.getElementById("token-code"));
    selection.removeAllRanges();
    selection.addRange(range);
    status.textContent = "Selected";
  }
  window.setTimeout(() => {
    status.textContent = "";
  }, 1800);
}

document.addEventListener("DOMContentLoaded", () => {
  document.getElementById("copy-tokens").addEventListener("click", copyTokens);
  renderSystem();
});
