const SAMPLE_PIN = "482913";

function winIcon(code) {
  return `<span class="win-icon" aria-hidden="true">&#x${code};</span>`;
}

function escapeHtml(value) {
  return String(value)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

function createInitialState() {
  return {
    role: "client",
    clientTab: "hosts",
    hostTab: "clients",
    hostsState: "loading",
    scanToken: 0,
    hosts: [
      {
        id: "desktop-r2p",
        name: "DESKTOP-R2P",
        os: "Windows 11",
        ip: "192.168.1.8",
        status: "paired",
        rtt: "3.4 ms",
      },
      {
        id: "note-r2p",
        name: "NOTE-R2P",
        os: "Windows 11",
        ip: "192.168.1.21",
        status: "waiting",
        rtt: null,
      },
    ],
    sessionConnected: true,
    sessionHostId: "desktop-r2p",
    deviceName: "Pixel 9",
    gamepadLayout: "Default",
    lastInput: "—",
    pointer: null,
    trackpadOpen: false,
    clients: [
      {
        id: "john",
        name: "John",
        device: "Pixel 9",
        mode: "Gamepad P1",
        perms: { g: true, m: false, k: false },
        muted: false,
      },
      {
        id: "ana",
        name: "Ana",
        device: "Tablet",
        mode: "Desktop",
        perms: { g: false, m: true, k: false },
        muted: false,
      },
    ],
    pendingRequest: {
      name: "Sam",
      device: "Pixel 9",
      pin: SAMPLE_PIN,
    },
    inputsPaused: false,
    slots: { P1: "john", P2: "ana", P3: null, P4: null },
    telemetry: {
      rtt: "3.4 ms",
      bitrate: "8.1 Mbps",
      decode: "18.7 ms",
      fps: "59.5",
      loss: "2%",
    },
    networkWarning: true,
    pairingHostId: null,
    confirmHandler: null,
  };
}

let state = createInitialState();
let hostCounter = 0;

function $(id) {
  return document.getElementById(id);
}

function sessionHost() {
  return state.hosts.find((host) => host.id === state.sessionHostId) ?? state.hosts[0];
}

function showToast(message, tone = "success") {
  const region = $("toast-region");
  const toast = document.createElement("div");
  toast.className = `toast toast-${tone}`;
  toast.textContent = message;
  region.append(toast);
  window.setTimeout(() => toast.remove(), 3200);
}

function openDialog(dialog) {
  if (dialog && !dialog.open) dialog.showModal();
}

function closeDialog(dialog) {
  if (dialog && dialog.open) dialog.close();
}

function clearFieldError(input, error) {
  input.removeAttribute("aria-invalid");
  error.hidden = true;
  error.textContent = "";
}

function setFieldError(input, error, message) {
  input.setAttribute("aria-invalid", "true");
  error.hidden = false;
  error.textContent = message;
  input.focus();
}

function openConfirm({ title, message, actionLabel, danger = false, onConfirm }) {
  $("confirm-title").textContent = title;
  $("confirm-message").textContent = message;
  const action = $("confirm-action");
  action.textContent = actionLabel;
  action.className = `btn ${danger ? "btn-destructive" : "btn-primary"}`;
  state.confirmHandler = onConfirm;
  openDialog($("dialog-confirm"));
  action.focus();
}

function syncMockSelects() {
  const value = state.hostsState;
  for (const id of ["hosts-state-select", "host-discovery-select"]) {
    const select = $(id);
    if (select && [...select.options].some((option) => option.value === value)) {
      select.value = value;
    }
  }
}

function beginScan() {
  state.scanToken += 1;
  const token = state.scanToken;
  state.hostsState = "loading";
  syncMockSelects();
  renderHosts();
  window.setTimeout(() => {
    if (state.scanToken !== token || state.hostsState !== "loading") return;
    state.hostsState = "ready";
    syncMockSelects();
    renderHosts();
    showToast("Local network scan complete");
  }, 800);
}

function renderAll() {
  const isClient = state.role === "client";
  $("client-view").classList.toggle("is-hidden", !isClient);
  $("host-view").classList.toggle("is-hidden", isClient);
  const immersive =
    isClient &&
    state.sessionConnected &&
    (state.clientTab === "session" || state.clientTab === "gamepad");
  document.body.classList.toggle("is-immersive", immersive);

  document.querySelectorAll(".role-btn").forEach((button) => {
    const active = button.dataset.role === state.role;
    button.classList.toggle("is-active", active);
    button.setAttribute("aria-selected", String(active));
  });

  renderClientTabs();
  renderHostTabs();

  $("client-identity-label").textContent = `John · ${state.deviceName}`;
  const deviceInput = $("device-name-input");
  if (document.activeElement !== deviceInput) {
    deviceInput.value = state.deviceName;
  }

  renderHosts();
  renderSession();
  renderGamepad();
  renderHostClients();
  renderHostPending();
  renderHostSlots();
  renderHostTelemetry();
  renderHostControls();
  syncMockSelects();
}

function renderClientTabs() {
  document.querySelectorAll("[data-client-tab]").forEach((button) => {
    const active = button.dataset.clientTab === state.clientTab;
    button.classList.toggle("is-active", active);
    if (active) {
      button.setAttribute("aria-current", "page");
    } else {
      button.removeAttribute("aria-current");
    }
  });
  for (const tab of ["hosts", "session", "gamepad", "settings"]) {
    const view = $(`client-${tab}`);
    if (view) view.classList.toggle("is-active", tab === state.clientTab);
  }
}

function renderHostTabs() {
  const ids = {
    clients: "host-clients",
    slots: "host-slots",
    telemetry: "host-telemetry",
    "host-settings": "host-settings",
  };
  document.querySelectorAll("[data-host-tab]").forEach((button) => {
    const active = button.dataset.hostTab === state.hostTab;
    button.classList.toggle("is-active", active);
    button.setAttribute("aria-selected", String(active));
  });
  for (const [tab, id] of Object.entries(ids)) {
    const view = $(id);
    if (view) view.classList.toggle("is-active", tab === state.hostTab);
  }
}

function renderHosts() {
  const container = $("hosts-state");
  container.setAttribute("aria-busy", String(state.hostsState === "loading"));

  if (state.hostsState === "loading") {
    container.innerHTML = `
      <div class="state-panel" role="status">
        <span class="spinner" aria-hidden="true"></span>
        <strong>Scanning local network…</strong>
        <p class="helper">Looking for paired and unpaired hosts on Wi-Fi.</p>
      </div>`;
    return;
  }

  if (state.hostsState === "empty") {
    container.innerHTML = `
      <div class="state-panel">
        ${winIcon("E7F4").replace('class="win-icon"', 'class="win-icon big"')}
        <strong>No hosts found</strong>
        <p class="helper">Check the local network or add one by IP.</p>
        <div class="inline-actions">
          <button type="button" class="btn btn-primary" id="empty-add-host">${winIcon("E710")}Add by IP</button>
          <button type="button" class="btn btn-secondary" id="empty-scan">Scan again</button>
        </div>
      </div>`;
    return;
  }

  if (state.hostsState === "error") {
    container.innerHTML = `
      <div class="state-panel error" role="alert">
        ${winIcon("E7BA").replace('class="win-icon"', 'class="win-icon big"')}
        <strong>Could not scan the local network</strong>
        <p class="helper">Check Wi-Fi and the Android 17 local network permission.</p>
        <div class="inline-actions">
          <button type="button" class="btn btn-primary" id="error-retry">Try again</button>
        </div>
      </div>`;
    return;
  }

  const rows = state.hosts
    .map((host) => {
      const paired = host.status === "paired";
      const selected = paired && state.sessionConnected && host.id === state.sessionHostId;
      const badge = paired
        ? `<span class="badge badge-success">Paired</span>`
        : `<span class="badge badge-warning">Waiting</span>`;
      const meta = paired
        ? `<span class="mobile-host-meta mono">RTT ${escapeHtml(host.rtt ?? "3.4 ms")}</span>`
        : `<span class="mobile-host-meta mono">Pairing required</span>`;
      return `
        <button type="button" class="mobile-host${selected ? " is-selected" : ""}" data-host-id="${escapeHtml(host.id)}">
          <span class="mobile-host-icon">${winIcon("E7F4")}</span>
          <span class="mobile-host-main">
            <strong>${escapeHtml(host.name)}</strong>
            <span>${escapeHtml(host.os)} · ${escapeHtml(host.ip)}</span>
          </span>
          ${badge}
          ${meta}
        </button>`;
    })
    .join("");

  container.innerHTML = `
    <div class="mobile-host-list">
      ${rows}
      <button type="button" class="mobile-host add-host" id="list-add-host">
        <span class="mobile-host-icon">${winIcon("E710")}</span>
        <span class="mobile-host-main">
          <strong>Add by IP</strong>
          <span>Manual IP or mDNS discovery</span>
        </span>
      </button>
    </div>`;
}

function renderSession() {
  const container = $("session-state");
  $("session-slot-badge").textContent = state.sessionConnected ? "1080p60" : "Offline";

  if (!state.sessionConnected) {
    container.innerHTML = `
      <div class="state-panel">
        ${winIcon("E72E").replace('class="win-icon"', 'class="win-icon big"')}
        <strong>Not connected</strong>
        <p class="helper">Connect to a paired host from the Hosts tab.</p>
        <div class="inline-actions">
          <button type="button" class="btn btn-primary" id="session-go-hosts">Open Hosts</button>
        </div>
      </div>`;
    return;
  }

  const host = sessionHost();
  const pointer = state.pointer
    ? `<span class="trackpad-pointer" id="trackpad-pointer" style="left:${state.pointer.x}%;top:${state.pointer.y}%"></span>`
    : `<span class="trackpad-pointer" id="trackpad-pointer" hidden></span>`;
  const hint = state.pointer
    ? `Pointer ${state.pointer.x}%, ${state.pointer.y}%`
    : "Trackpad · click or drag to move";
  const paused = state.inputsPaused
    ? `<div class="alert alert-warning compact stream-paused" role="status">${winIcon("E769")}<span>Inputs paused by the host.</span></div>`
    : "";
  const trackpadSheet = state.trackpadOpen
    ? `<div class="trackpad-sheet">
        <div class="trackpad-zone" id="trackpad-zone" role="button" tabindex="0" aria-label="Trackpad. Click or press Enter to move the sample pointer.">
          <span class="trackpad-hint" id="trackpad-hint">${escapeHtml(hint)}</span>
          <div class="trackpad-dots" aria-hidden="true"></div>
          ${pointer}
        </div>
        <div class="stream-control-row two">
          <button type="button" class="stream-key" data-session-action="left">Left click</button>
          <button type="button" class="stream-key" data-session-action="right">Right click</button>
        </div>
      </div>`
    : "";

  container.innerHTML = `
    <div class="stream-screen immersive-stream">
      <div class="stream-surface">
        <img class="stream-desktop" src="assets/windows-desktop.svg" alt="Sample Windows desktop streamed from ${escapeHtml(host.name)}">
        <div class="stream-grid" aria-hidden="true"></div>
      </div>
      <div class="stream-topbar compact">
        <button type="button" class="overlay-btn" id="session-menu" aria-label="Quick menu">${winIcon("E700")}</button>
        <span class="stream-pill mono">RTT ${escapeHtml(state.telemetry.rtt)} · 1080p60</span>
      </div>
      ${paused}
      <div class="stream-bottom">
        ${trackpadSheet}
        <div class="stream-dock" role="group" aria-label="Session controls">
          <button type="button" class="dock-btn${state.trackpadOpen ? " is-active" : ""}" id="toggle-trackpad" aria-pressed="${state.trackpadOpen}">${winIcon("E962")}<span>Mouse</span></button>
          <button type="button" class="dock-btn" data-session-action="keyboard">${winIcon("E765")}<span>Keyboard</span></button>
          <button type="button" class="dock-btn primary" data-session-action="game">${winIcon("E7FC")}<span>Game</span></button>
        </div>
      </div>
    </div>`;
}

function renderGamepad() {
  const container = $("gamepad-state");
  if (!state.sessionConnected) {
    container.innerHTML = `
      <div class="state-panel">
        ${winIcon("E7FC").replace('class="win-icon"', 'class="win-icon big"')}
        <strong>Not connected</strong>
        <p class="helper">Connect to a host to use game mode.</p>
        <div class="inline-actions">
          <button type="button" class="btn btn-primary" id="gamepad-connect">Connect to DESKTOP-R2P</button>
          <button type="button" class="btn btn-secondary" id="gamepad-go-hosts">Open Hosts</button>
        </div>
      </div>`;
    return;
  }

  const host = sessionHost();
  container.innerHTML = `
    <div class="stream-screen gamepad-screen immersive-stream">
      <div class="stream-surface gamepad-bg">
        <img class="stream-desktop" src="assets/windows-desktop.svg" alt="Sample Windows desktop streamed from ${escapeHtml(host?.name ?? "the PC")}">
        <div class="stream-grid" aria-hidden="true"></div>
      </div>
      <div class="gamepad-top compact">
        <button type="button" class="overlay-btn" id="gamepad-menu" aria-label="Quick menu">${winIcon("E700")}</button>
        <span class="badge badge-success">P1 · John</span>
        <button type="button" class="overlay-btn" id="gamepad-layout" aria-label="Gamepad layout">${winIcon("E713")}</button>
      </div>
      <div class="gamepad-layer" aria-label="Gamepad controls">
        <div class="pad-triggers">
          <button type="button" class="pad-trigger pad-button" data-pad="L2">L2</button>
          <button type="button" class="pad-trigger pad-button" data-pad="R2">R2</button>
        </div>
        <div class="pad-left">
          <button type="button" class="pad-stick pad-button" data-pad="Left stick" aria-label="Left stick"><span></span></button>
          <button type="button" class="pad-dpad pad-button" data-pad="D-pad" aria-label="D-pad"></button>
        </div>
        <div class="pad-center">
          <button type="button" class="pad-mini pad-button" data-pad="Select">SELECT</button>
          <button type="button" class="pad-mini pad-button" data-pad="Start">START</button>
        </div>
        <div class="pad-right">
          <div class="pad-face" aria-label="ABXY buttons">
            <button type="button" class="face y pad-button" data-pad="Y">Y</button>
            <button type="button" class="face x pad-button" data-pad="X">X</button>
            <button type="button" class="face b pad-button" data-pad="B">B</button>
            <button type="button" class="face a pad-button" data-pad="A">A</button>
          </div>
          <button type="button" class="pad-stick pad-button" data-pad="Right stick" aria-label="Right stick"><span></span></button>
        </div>
      </div>
      <div class="gamepad-last" id="gamepad-last-input">Last input: ${escapeHtml(state.lastInput)}</div>
    </div>`;
}

function initials(name) {
  return name
    .split(/\s+/)
    .map((part) => part[0])
    .join("")
    .slice(0, 2)
    .toUpperCase();
}

function renderHostClients() {
  const count = state.clients.length;
  $("host-clients-count").textContent = `${count} ${count === 1 ? "client" : "clients"}`;
  const container = $("host-clients-list");

  if (!count) {
    container.innerHTML = `
      <div class="state-panel compact">
        ${winIcon("E8EA").replace('class="win-icon"', 'class="win-icon big"')}
        <strong>No clients connected</strong>
        <p class="helper">Approve a pairing request or connect from the client app.</p>
      </div>`;
    return;
  }

  const permMeta = {
    g: ["E7FC", "G", "Gamepad"],
    m: ["E962", "M", "Mouse"],
    k: ["E765", "K", "Keyboard"],
  };

  const rows = state.clients
    .map((client) => {
      const toggles = ["g", "m", "k"]
        .map((key) => {
          const [glyph, letter, label] = permMeta[key];
          const on = client.perms[key];
          const title = state.inputsPaused
            ? `${label}: inputs paused`
            : `${label} ${on ? "allowed" : "blocked"}`;
          return `<button type="button" class="perm-toggle${on ? " is-on" : ""}" data-client-id="${escapeHtml(client.id)}" data-perm="${key}" aria-pressed="${on}" title="${title}"${state.inputsPaused ? " disabled" : ""}>${winIcon(glyph)}${letter}</button>`;
        })
        .join("");
      const mutedBadge = client.muted ? `<span class="badge badge-warning">Muted</span>` : "";
      return `
        <li class="host-client${client.muted ? " is-muted" : ""}">
          <span class="avatar" aria-hidden="true">${initials(client.name)}</span>
          <span class="client-meta">
            <strong>${escapeHtml(client.name)} ${mutedBadge}</strong>
            <span>${escapeHtml(client.device)} · ${escapeHtml(client.mode)}</span>
          </span>
          <span class="perm-toggle-group" aria-label="Permissions for ${escapeHtml(client.name)}">${toggles}</span>
          <button type="button" class="btn btn-ghost small" data-mute-client="${escapeHtml(client.id)}">${client.muted ? "Unmute" : "Mute"}</button>
          <button type="button" class="btn btn-ghost small" data-disconnect-client="${escapeHtml(client.id)}">Disconnect</button>
        </li>`;
    })
    .join("");

  container.innerHTML = `
    <ul class="host-client-list">${rows}</ul>
    <p class="helper">G gamepad · M mouse · K keyboard. Green means allowed; gray means blocked. One mouse/keyboard owner at a time.</p>`;
}

function renderHostPending() {
  const badge = $("host-pending-badge");
  const container = $("host-pending-state");
  const request = state.pendingRequest;

  if (request) {
    badge.textContent = "Waiting for PIN";
    badge.className = "badge badge-warning";
    const pin = `${request.pin.slice(0, 3)} ${request.pin.slice(3)}`;
    container.innerHTML = `
      <div class="pair-request">
        <div class="pair-request-head">
          <span class="avatar" aria-hidden="true">${initials(request.name)}</span>
          <span class="client-meta">
            <strong>${escapeHtml(request.name)}</strong>
            <span>${escapeHtml(request.device)} · Sample request</span>
          </span>
        </div>
        <div class="pin-box">
          <span class="pin-label">Pairing PIN</span>
          <strong class="pin-display">${pin}</strong>
        </div>
        <p class="helper">Ask the user to type the PIN on the client. The PIN expires in 2 minutes.</p>
        <div class="inline-actions">
          <button type="button" class="btn btn-primary" id="approve-request">${winIcon("E73E")}Approve device</button>
          <button type="button" class="btn btn-ghost" id="reject-request">Reject</button>
        </div>
      </div>`;
    return;
  }

  badge.textContent = "Idle";
  badge.className = "badge badge-neutral";
  container.innerHTML = `
    <div class="state-panel compact">
      <strong>No pending requests</strong>
      <p class="helper">New devices appear here for approval.</p>
      <button type="button" class="btn btn-secondary small" id="simulate-request">Simulate request</button>
    </div>`;
}

function renderHostSlots() {
  const container = $("host-slots-grid");
  const slots = ["P1", "P2", "P3", "P4"];
  container.innerHTML = slots
    .map((slot) => {
      const assignedId = state.slots[slot];
      const assigned = state.clients.find((client) => client.id === assignedId);
      const options = [
        `<option value="">Free</option>`,
        ...state.clients.map(
          (client) =>
            `<option value="${escapeHtml(client.id)}"${client.id === assignedId ? " selected" : ""}>${escapeHtml(client.name)}</option>`,
        ),
      ].join("");
      return `
        <div class="slot-card${assigned ? " is-assigned" : ""}">
          <label for="slot-${slot}">${slot}</label>
          <select id="slot-${slot}" class="select" data-slot="${slot}" aria-label="Slot ${slot} assignment">${options}</select>
          <span class="helper">${assigned ? escapeHtml(assigned.name) : "Free"}</span>
        </div>`;
    })
    .join("");
}

function renderHostTelemetry() {
  const metrics = [
    ["RTT", state.telemetry.rtt],
    ["Bitrate", state.telemetry.bitrate],
    ["Decode", state.telemetry.decode],
    ["FPS", state.telemetry.fps],
    ["Packet loss", state.telemetry.loss],
  ];
  $("host-telemetry-grid").innerHTML = metrics
    .map(
      ([label, value]) =>
        `<div class="metric"><span>${escapeHtml(label)}</span><strong>${escapeHtml(value)}</strong></div>`,
    )
    .join("");
  $("host-network-warning").hidden = !state.networkWarning;
}

function renderHostControls() {
  const paused = state.inputsPaused;
  const badge = $("host-inputs-badge");
  badge.textContent = paused ? "Inputs paused" : "Inputs active";
  badge.className = `badge ${paused ? "badge-warning" : "badge-success"}`;
  $("host-paused-alert").hidden = !paused;
  $("pause-inputs-label").textContent = paused ? "Resume inputs" : "Pause inputs";
  $("pause-inputs").querySelector(".win-icon").textContent = String.fromCodePoint(paused ? 0xe768 : 0xe769);
}

function renderHostsAndSessionIfNeeded() {
  renderHosts();
  renderSession();
  renderGamepad();
}

function openAddHostDialog() {
  const form = $("add-host-form");
  form.reset();
  clearFieldError($("add-host-ip"), $("add-host-error"));
  openDialog($("dialog-add-host"));
  $("add-host-ip").focus();
}

function openPairDialog(hostId) {
  const host = state.hosts.find((item) => item.id === hostId);
  if (!host) return;
  state.pairingHostId = hostId;
  $("pair-form").reset();
  clearFieldError($("pair-pin-input"), $("pair-pin-error"));
  $("pair-host-label").textContent = `Pair with ${host.name} (${host.ip}).`;
  openDialog($("dialog-pair"));
  $("pair-pin-input").focus();
}

function openKeyboardDialog() {
  $("keyboard-form").reset();
  clearFieldError($("keyboard-text-input"), $("keyboard-text-error"));
  openDialog($("dialog-keyboard"));
  $("keyboard-text-input").focus();
}

function openLayoutDialog() {
  $("layout-select").value = state.gamepadLayout;
  openDialog($("dialog-layout"));
  $("layout-select").focus();
}

function connectToHost(hostId) {
  const host = state.hosts.find((item) => item.id === hostId);
  if (!host) return;
  if (host.status !== "paired") {
    openPairDialog(hostId);
    return;
  }

  state.sessionConnected = true;
  state.sessionHostId = host.id;
  state.trackpadOpen = false;
  let john = state.clients.find((client) => client.id === "john");
  if (!john) {
    john = {
      id: "john",
      name: "John",
      device: state.deviceName,
      mode: "Gamepad P1",
      perms: { g: true, m: false, k: false },
      muted: false,
    };
    state.clients.unshift(john);
  } else {
    john.device = state.deviceName;
  }
  if (!state.slots.P1) state.slots.P1 = "john";
  state.clientTab = "session";
  renderAll();
  showToast(`Connected to ${host.name}`);
}

function disconnectClientSession() {
  const host = sessionHost();
  state.sessionConnected = false;
  state.trackpadOpen = false;
  state.clients = state.clients.filter((client) => client.id !== "john");
  for (const slot of ["P1", "P2", "P3", "P4"]) {
    if (state.slots[slot] === "john") state.slots[slot] = null;
  }
  renderAll();
  showToast(`Disconnected from ${host?.name ?? "host"}`);
}

function disconnectHostClient(clientId) {
  const client = state.clients.find((item) => item.id === clientId);
  if (!client) return;
  state.clients = state.clients.filter((item) => item.id !== clientId);
  for (const slot of ["P1", "P2", "P3", "P4"]) {
    if (state.slots[slot] === clientId) state.slots[slot] = null;
  }
  if (clientId === "john") state.sessionConnected = false;
  renderAll();
  showToast(`${client.name} disconnected`);
}

function approveRequest() {
  const request = state.pendingRequest;
  if (!request) return;
  if (!state.clients.some((client) => client.id === "sam")) {
    state.clients.push({
      id: "sam",
      name: request.name,
      device: request.device,
      mode: "Desktop",
      perms: { g: false, m: false, k: false },
      muted: false,
    });
  }
  state.pendingRequest = null;
  renderAll();
  showToast(`${request.name} connected`);
}

function rejectRequest() {
  state.pendingRequest = null;
  renderAll();
  showToast("Request rejected", "error");
}

function simulateRequest() {
  state.pendingRequest = { name: "Sam", device: "Pixel 9", pin: SAMPLE_PIN };
  renderAll();
  showToast("Sample pairing request created");
}

function togglePause() {
  state.inputsPaused = !state.inputsPaused;
  renderAll();
  showToast(`Remote inputs ${state.inputsPaused ? "paused" : "resumed"}`);
}

function refreshMetrics() {
  const randomBetween = (min, max, decimals = 1) =>
    (min + Math.random() * (max - min)).toFixed(decimals);
  state.telemetry = {
    rtt: `${randomBetween(2.8, 4.4)} ms`,
    bitrate: `${randomBetween(6.5, 8.5)} Mbps`,
    decode: `${randomBetween(16.5, 21.5)} ms`,
    fps: randomBetween(58, 60, 1),
    loss: `${randomBetween(0, 2.4)}%`,
  };
  renderHostTelemetry();
  showToast("Sample metrics refreshed");
}

function resetDemo() {
  state = createInitialState();
  hostCounter = 0;
  $("device-form").reset();
  clearFieldError($("device-name-input"), $("device-name-error"));
  renderAll();
  beginScan();
  showToast("Sample data reset");
}

function openResetConfirm() {
  openConfirm({
    title: "Reset sample data",
    message: "Restore the original sample hosts, clients, slots and settings?",
    actionLabel: "Reset sample data",
    danger: true,
    onConfirm: resetDemo,
  });
}

function bindEvents() {
  document.querySelectorAll(".role-btn").forEach((button) => {
    button.addEventListener("click", () => {
      state.role = button.dataset.role;
      renderAll();
    });
  });

  document.querySelectorAll("[data-client-tab]").forEach((button) => {
    button.addEventListener("click", () => {
      state.clientTab = button.dataset.clientTab;
      renderAll();
    });
  });

  document.querySelectorAll("[data-host-tab]").forEach((button) => {
    button.addEventListener("click", () => {
      state.hostTab = button.dataset.hostTab;
      renderAll();
    });
  });

  $("open-add-host").addEventListener("click", openAddHostDialog);
  $("scan-hosts").addEventListener("click", beginScan);
  $("open-layout").addEventListener("click", openLayoutDialog);
  $("pause-inputs").addEventListener("click", togglePause);
  $("refresh-metrics").addEventListener("click", refreshMetrics);
  $("reset-demo").addEventListener("click", openResetConfirm);
  $("host-reset-demo").addEventListener("click", openResetConfirm);

  $("quick-hosts").addEventListener("click", () => {
    closeDialog($("dialog-quick-menu"));
    state.clientTab = "hosts";
    state.trackpadOpen = false;
    renderAll();
  });

  $("quick-settings").addEventListener("click", () => {
    closeDialog($("dialog-quick-menu"));
    state.clientTab = "settings";
    state.trackpadOpen = false;
    renderAll();
  });

  $("quick-layout").addEventListener("click", () => {
    closeDialog($("dialog-quick-menu"));
    openLayoutDialog();
  });

  $("quick-disconnect").addEventListener("click", () => {
    closeDialog($("dialog-quick-menu"));
    const host = sessionHost();
    openConfirm({
      title: "Disconnect session",
      message: `Disconnect from ${host?.name ?? "the host"}? All held inputs will be released.`,
      actionLabel: "Disconnect",
      danger: true,
      onConfirm: disconnectClientSession,
    });
  });

  $("quick-host-panel").addEventListener("click", () => {
    closeDialog($("dialog-quick-menu"));
    state.role = "host";
    renderAll();
  });

  $("quick-reset").addEventListener("click", () => {
    closeDialog($("dialog-quick-menu"));
    openResetConfirm();
  });

  $("start-game-mode").addEventListener("click", () => {
    state.hostTab = "slots";
    renderAll();
    showToast("Game mode started · HIDMaestro helper ready");
  });

  $("hosts-state").addEventListener("click", (event) => {
    const hostButton = event.target.closest("[data-host-id]");
    if (hostButton) {
      const host = state.hosts.find((item) => item.id === hostButton.dataset.hostId);
      if (!host) return;
      if (host.status === "paired") {
        connectToHost(host.id);
      } else {
        openPairDialog(host.id);
      }
      return;
    }
    if (event.target.closest("#empty-add-host, #list-add-host")) openAddHostDialog();
    if (event.target.closest("#empty-scan, #error-retry")) beginScan();
  });

  $("session-state").addEventListener("click", (event) => {
    if (event.target.closest("#session-menu")) {
      openDialog($("dialog-quick-menu"));
      return;
    }
    if (event.target.closest("#toggle-trackpad")) {
      state.trackpadOpen = !state.trackpadOpen;
      renderSession();
      const toggle = $("toggle-trackpad");
      if (toggle) toggle.focus();
      return;
    }
    if (event.target.closest("#session-go-hosts")) {
      state.clientTab = "hosts";
      renderAll();
      return;
    }
    const action = event.target.closest("[data-session-action]");
    if (action) {
      const host = sessionHost();
      const kind = action.dataset.sessionAction;
      if (kind === "left" || kind === "right") {
        showToast(`${kind === "left" ? "Left" : "Right"} click sent to ${host?.name ?? "host"}`);
      } else if (kind === "keyboard") {
        openKeyboardDialog();
      } else if (kind === "game") {
        state.clientTab = "gamepad";
        renderAll();
      }
      return;
    }
    const trackpad = event.target.closest("#trackpad-zone");
    if (trackpad) {
      const rect = trackpad.getBoundingClientRect();
      const x = Math.round(((event.clientX - rect.left) / rect.width) * 100);
      const y = Math.round(((event.clientY - rect.top) / rect.height) * 100);
      const clampedX = Math.max(0, Math.min(100, x));
      const clampedY = Math.max(0, Math.min(100, y));
      state.pointer = { x: clampedX, y: clampedY };
      renderSession();
      const zone = $("trackpad-zone");
      if (zone) zone.focus();
    }
  });

  $("session-state").addEventListener("keydown", (event) => {
    const trackpad = event.target.closest("#trackpad-zone");
    if (trackpad && (event.key === "Enter" || event.key === " ")) {
      event.preventDefault();
      state.pointer = { x: 50, y: 50 };
      renderSession();
      const zone = $("trackpad-zone");
      if (zone) zone.focus();
    }
  });

  $("gamepad-state").addEventListener("click", (event) => {
    if (event.target.closest("#gamepad-menu")) {
      openDialog($("dialog-quick-menu"));
      return;
    }
    if (event.target.closest("#gamepad-layout")) {
      openLayoutDialog();
      return;
    }
    const pad = event.target.closest("[data-pad]");
    if (pad) {
      const label = pad.dataset.pad;
      state.lastInput = label;
      const last = $("gamepad-last-input");
      if (last) last.textContent = `Last input: ${label}`;
      pad.classList.add("is-pressed");
      window.setTimeout(() => pad.classList.remove("is-pressed"), 160);
      return;
    }
    if (event.target.closest("#gamepad-connect")) {
      connectToHost("desktop-r2p");
      return;
    }
    if (event.target.closest("#gamepad-go-hosts")) {
      state.clientTab = "hosts";
      renderAll();
    }
  });

  $("host-clients-list").addEventListener("click", (event) => {
    const permButton = event.target.closest("[data-perm]");
    if (permButton) {
      if (state.inputsPaused) return;
      const clientId = permButton.dataset.clientId;
      const key = permButton.dataset.perm;
      const client = state.clients.find((item) => item.id === clientId);
      if (!client) return;
      const next = !client.perms[key];
      if (next && (key === "m" || key === "k")) {
        for (const other of state.clients) {
          if (other.id !== clientId) other.perms[key] = false;
        }
      }
      client.perms[key] = next;
      renderHostClients();
      const label = key === "g" ? "Gamepad" : key === "m" ? "Mouse" : "Keyboard";
      showToast(`${client.name}: ${label} ${next ? "allowed" : "blocked"}`);
      const refocused = document.querySelector(
        `[data-client-id="${clientId}"][data-perm="${key}"]`,
      );
      if (refocused) refocused.focus();
      return;
    }

    const muteButton = event.target.closest("[data-mute-client]");
    if (muteButton) {
      const client = state.clients.find((item) => item.id === muteButton.dataset.muteClient);
      if (!client) return;
      client.muted = !client.muted;
      renderHostClients();
      showToast(`${client.name} ${client.muted ? "muted" : "unmuted"}`);
      const refocused = document.querySelector(`[data-mute-client="${client.id}"]`);
      if (refocused) refocused.focus();
      return;
    }

    const disconnectButton = event.target.closest("[data-disconnect-client]");
    if (disconnectButton) {
      const client = state.clients.find(
        (item) => item.id === disconnectButton.dataset.disconnectClient,
      );
      if (!client) return;
      openConfirm({
        title: "Disconnect client",
        message: `Disconnect ${client.name} (${client.device}) from DESKTOP-R2P? All held inputs will be released.`,
        actionLabel: "Disconnect",
        danger: true,
        onConfirm: () => disconnectHostClient(client.id),
      });
    }
  });

  $("host-pending-state").addEventListener("click", (event) => {
    if (event.target.closest("#approve-request")) approveRequest();
    if (event.target.closest("#reject-request")) rejectRequest();
    if (event.target.closest("#simulate-request")) simulateRequest();
  });

  $("host-slots-grid").addEventListener("change", (event) => {
    const select = event.target.closest("select[data-slot]");
    if (!select) return;
    const slot = select.dataset.slot;
    const clientId = select.value || null;
    if (clientId) {
      for (const key of ["P1", "P2", "P3", "P4"]) {
        if (state.slots[key] === clientId) state.slots[key] = null;
      }
    }
    state.slots[slot] = clientId;
    const client = state.clients.find((item) => item.id === clientId);
    renderHostSlots();
    showToast(clientId ? `Slot ${slot} assigned to ${client?.name ?? clientId}` : `Slot ${slot} cleared`);
    const refocused = document.querySelector(`select[data-slot="${slot}"]`);
    if (refocused) refocused.focus();
  });

  for (const id of ["hosts-state-select", "host-discovery-select"]) {
    $(id).addEventListener("change", (event) => {
      state.scanToken += 1;
      state.hostsState = event.target.value;
      syncMockSelects();
      renderHosts();
    });
  }

  $("device-name-input").addEventListener("input", () => {
    clearFieldError($("device-name-input"), $("device-name-error"));
  });

  const bindFormAction = (formId, buttonId, handler) => {
    const form = $(formId);
    $(buttonId).addEventListener("click", handler);
    form.addEventListener("keydown", (event) => {
      if (event.key === "Enter" && event.target.matches("input, select")) {
        event.preventDefault();
        handler();
      }
    });
  };

  const saveDeviceName = () => {
    const input = $("device-name-input");
    const error = $("device-name-error");
    const value = input.value.trim();
    if (!value) {
      setFieldError(input, error, "Enter a device name.");
      return;
    }
    if (value.length > 24) {
      setFieldError(input, error, "Use 24 characters or fewer.");
      return;
    }
    state.deviceName = value;
    const john = state.clients.find((client) => client.id === "john");
    if (john) john.device = value;
    clearFieldError(input, error);
    renderAll();
    showToast("Device name saved");
  };

  bindFormAction("device-form", "device-save", saveDeviceName);

  $("add-host-ip").addEventListener("input", () => {
    clearFieldError($("add-host-ip"), $("add-host-error"));
  });

  const submitAddHost = () => {
    const input = $("add-host-ip");
    const error = $("add-host-error");
    const ip = input.value.trim();
    const ipv4 =
      /^(?:(?:25[0-5]|2[0-4]\d|1?\d?\d)\.){3}(?:25[0-5]|2[0-4]\d|1?\d?\d)$/;
    if (!ipv4.test(ip)) {
      setFieldError(input, error, "Enter a valid IPv4 address, for example 192.168.1.42.");
      return;
    }
    if (state.hosts.some((host) => host.ip === ip)) {
      setFieldError(input, error, "This host is already in the list.");
      return;
    }
    hostCounter += 1;
    const suffix = ip.split(".").pop();
    state.hosts.push({
      id: `manual-${hostCounter}`,
      name: `HOST-${suffix}`,
      os: "Manual",
      ip,
      status: "waiting",
      rtt: null,
    });
    closeDialog($("dialog-add-host"));
    state.hostsState = "ready";
    syncMockSelects();
    renderAll();
    showToast(`Host added: ${ip}. Pairing required.`);
  };

  bindFormAction("add-host-form", "add-host-submit", submitAddHost);

  $("pair-pin-input").addEventListener("input", () => {
    clearFieldError($("pair-pin-input"), $("pair-pin-error"));
  });

  const submitPairing = () => {
    const input = $("pair-pin-input");
    const error = $("pair-pin-error");
    const pin = input.value.replace(/\s+/g, "").trim();
    if (!/^\d{6}$/.test(pin)) {
      setFieldError(input, error, "Enter the six-digit PIN shown on the host.");
      return;
    }
    if (pin === "000000") {
      setFieldError(input, error, "PIN expired. Generate a new PIN on the host.");
      return;
    }
    if (pin !== SAMPLE_PIN) {
      setFieldError(input, error, "Incorrect PIN. Try again.");
      return;
    }
    const host = state.hosts.find((item) => item.id === state.pairingHostId);
    if (!host) return;
    host.status = "paired";
    host.rtt = host.rtt ?? "4.1 ms";
    closeDialog($("dialog-pair"));
    renderAll();
    showToast(`Trusted device saved: ${host.name}`);
  };

  bindFormAction("pair-form", "pair-submit", submitPairing);

  $("keyboard-text-input").addEventListener("input", () => {
    clearFieldError($("keyboard-text-input"), $("keyboard-text-error"));
  });

  const submitKeyboard = () => {
    const input = $("keyboard-text-input");
    const error = $("keyboard-text-error");
    const text = input.value.trim();
    if (!text) {
      setFieldError(input, error, "Type something to send.");
      return;
    }
    const host = sessionHost();
    closeDialog($("dialog-keyboard"));
    showToast(`Text sent to ${host?.name ?? "host"}`);
  };

  bindFormAction("keyboard-form", "keyboard-submit", submitKeyboard);

  const submitLayout = () => {
    state.gamepadLayout = $("layout-select").value;
    closeDialog($("dialog-layout"));
    renderGamepad();
    showToast(`Gamepad layout saved: ${state.gamepadLayout}`);
  };

  bindFormAction("layout-form", "layout-save", submitLayout);

  $("confirm-action").addEventListener("click", () => {
    const handler = state.confirmHandler;
    state.confirmHandler = null;
    closeDialog($("dialog-confirm"));
    if (typeof handler === "function") handler();
  });

  document.querySelectorAll("[data-close-dialog]").forEach((button) => {
    button.addEventListener("click", () => closeDialog(button.closest("dialog")));
  });

  document.querySelectorAll("dialog").forEach((dialog) => {
    dialog.addEventListener("click", (event) => {
      if (event.target === dialog) dialog.close();
    });
  });
}

document.addEventListener("DOMContentLoaded", () => {
  bindEvents();
  renderAll();
  beginScan();
});
