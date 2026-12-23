const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (id) => document.getElementById(id);

// Applied before anything else so there is no flash of the wrong theme.
function applyTheme(eclipse) {
  document.documentElement.dataset.theme = eclipse ? "eclipse" : "";
  const logo = eclipse ? "logo-eclipse.svg" : "logo.svg";
  document.querySelectorAll('img[src^="logo"]').forEach((i) => { i.setAttribute("src", logo); });
  const fav = document.querySelector('link[rel="icon"]');
  if (fav) fav.setAttribute("href", logo);
}
const saved = (k, d) => { try { return localStorage.getItem(k) ?? d; } catch { return d; } };
const save = (k, v) => { try { localStorage.setItem(k, v); } catch {} };

applyTheme(saved("eclipse", "0") === "1");
$("s-eclipse").checked = saved("eclipse", "0") === "1";
$("s-eclipse").addEventListener("change", () => {
  save("eclipse", $("s-eclipse").checked ? "1" : "0");
  applyTheme($("s-eclipse").checked);
});
// Logos injected later (empty library, wizard) pick the theme up here.
new MutationObserver(() => {
  if (saved("eclipse", "0") !== "1") return;
  document.querySelectorAll('img[src="logo.svg"]').forEach((i) => i.setAttribute("src", "logo-eclipse.svg"));
}).observe(document.body, { childList: true, subtree: true });

// ---------- navigation ----------
function showTab(name) {
  if (typeof ip !== "undefined" && ip.id) { ip.id = null; clearInterval(ip.logTimer); }
  if (name === "mods") setTimeout(() => modsEnter(), 0);
  $("crumb").textContent = { play: "Launchpad", mods: "Browse content", settings: "Settings", skins: "Skin changer" }[name] || "";
  $("top-settings").classList.toggle("active", name === "settings");
  $("top-skins").classList.toggle("active", name === "skins");
  if (name === "settings") setTimeout(loadTrash, 0);
  if (name === "skins") setTimeout(() => skinsEnter(), 0);
  document.querySelectorAll(".tab").forEach((t) => t.classList.toggle("active", t.id === `tab-${name}`));
}

$("mods-back").addEventListener("click", () => {
  const from = mods.from;
  mods.from = null;
  if (from && inst.list.some((i) => i.id === from)) openInstancePage(from);
  else showTab("play");
});
document.querySelectorAll("[data-goto]").forEach((el) =>
  el.addEventListener("click", (e) => {
    e.stopPropagation();
    showTab(el.dataset.goto);
  })
);

// ---------- account / settings ----------
const auth = { account: null, adding: false, list: [] };

function drawHead(canvas, b64) {
  const ctx = canvas.getContext("2d");
  ctx.clearRect(0, 0, 8, 8);
  if (!b64) return;
  const img = new Image();
  img.onload = () => {
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(img, 8, 8, 8, 8, 0, 0, 8, 8); // face
    ctx.drawImage(img, 40, 8, 8, 8, 0, 0, 8, 8); // hat layer
  };
  img.src = `data:image/png;base64,${b64}`;
}

function refreshUser() {
  const acc = auth.account;
  const offline = $("username").value.trim() || "Player";
  const name = acc ? acc.name : offline;
  $("greeting").textContent = `The Sun Is Up, ${name}`;
  $("account-name").textContent = acc ? acc.name : "Login";

  $("avatar-icon").classList.toggle("hidden", !!acc);
  $("avatar-head").classList.toggle("hidden", !acc);
  $("acct-in").classList.toggle("hidden", !acc);
  $("acct-out").classList.toggle("hidden", !!acc && !auth.adding);
  $("acct-offline").classList.toggle("hidden", !!acc);
  if (acc) {
    drawHead($("avatar-head"), acc.skin_png);
    drawHead($("profile-head"), acc.skin_png);
    $("profile-name").textContent = acc.name;
    $("profile-uuid").textContent = acc.uuid;
  }
}

function setAccount(acc) {
  auth.account = acc;
  auth.adding = false;
  loadAccounts();
  window.dispatchEvent(new Event("solar-account"));
  loginPanel("start");
  refreshUser();
}

$("username").value = saved("username", "Player");
$("username").addEventListener("input", () => { save("username", $("username").value.trim()); refreshUser(); });
refreshUser();

// ---------- microsoft login ----------
const showError = (msg) => { $("acct-error").textContent = msg || ""; };

async function refreshClientIdUi() {
  const has = await invoke("auth_has_client_id");
  $("acct-setup").classList.toggle("hidden", has);
  $("ms-login").classList.toggle("hidden", !has);
  $("ms-code").classList.toggle("hidden", !has);
  const builtin = await invoke("auth_client_builtin");
  $("show-setup").textContent = has ? "Azure client ID" : "";
  $("show-setup").classList.toggle("hidden", !has || builtin);
}

$("show-setup").addEventListener("click", () => $("acct-setup").classList.toggle("hidden"));

$("save-client").addEventListener("click", async () => {
  showError("");
  try {
    await invoke("auth_set_client_id", { id: $("client-id").value });
    $("client-id").value = "";
    await refreshClientIdUi();
  } catch (e) { showError(String(e)); }
});

let loginUrl = "";
function loginPanel(which) {
  $("acct-login").classList.toggle("hidden", which !== "start");
  $("acct-browser").classList.toggle("hidden", which !== "browser");
  $("acct-code").classList.toggle("hidden", which !== "code");
}

async function startBrowserLogin() {
  showError("");
  try {
    loginUrl = await invoke("auth_begin_browser");
    loginPanel("browser");
    invoke("open_url", { url: loginUrl }).catch((e) => showError(String(e)));
    return true;
  } catch (e) { showError(String(e)); toast(String(e), "err"); return false; }
}

async function startCodeLogin() {
  showError("");
  try {
    const dc = await invoke("auth_begin");
    $("user-code").textContent = dc.user_code;
    $("verify-link").textContent = dc.verification_uri;
    $("verify-link").dataset.url = dc.verification_uri;
    loginPanel("code");
    invoke("open_url", { url: dc.verification_uri }).catch(() => {});
    return true;
  } catch (e) { showError(String(e)); toast(String(e), "err"); return false; }
}

async function cancelLogin() {
  await invoke("auth_cancel");
  loginPanel("start");
}

$("ms-login").addEventListener("click", startBrowserLogin);
$("ms-code").addEventListener("click", startCodeLogin);
$("browser-again").addEventListener("click", () => loginUrl && invoke("open_url", { url: loginUrl }).catch(() => {}));
$("cancel-login").addEventListener("click", cancelLogin);
$("cancel-login-b").addEventListener("click", cancelLogin);

$("ms-logout").addEventListener("click", async () => {
  await invoke("auth_logout");
  setAccount(null);
});

document.addEventListener("click", (e) => {
  const link = e.target.closest("[data-url]");
  if (!link) return;
  e.preventDefault();
  invoke("open_url", { url: link.dataset.url }).catch((err) => showError(String(err)));
});

listen("auth-success", ({ payload }) => { showError(""); setAccount(payload); });
listen("auth-error", ({ payload }) => {
  loginPanel("start");
  showError(payload);
  toast(payload, "err", 7000);
});

refreshClientIdUi();
invoke("auth_restore").then((acc) => acc && setAccount(acc)).catch((e) => showError(String(e)));

// ---------- manifest ----------
const KIND_LABEL = { release: "Release", snapshot: "Snapshot", old_beta: "Old beta", old_alpha: "Old alpha" };
const state = { manifest: null, running: false };

async function loadManifest() {
  try {
    state.manifest = await invoke("get_manifest");
  } catch (e) {
    state.manifest = null;
  }
  invoke("net_offline").then((off) => $("offline-banner").classList.toggle("hidden", !off)).catch(() => {});
  return state.manifest;
}

// ---------- instances ----------
const inst = { icons: {}, list: [], selected: null, editing: null, pendingDelete: null };
const ICON_EDIT = '<svg viewBox="0 0 24 24"><path d="M4 20h4l10.5 -10.5a2.828 2.828 0 1 0 -4 -4l-10.5 10.5v4" /> <path d="M13.5 6.5l4 4" /></svg>';
const ICON_TRASH = '<svg viewBox="0 0 24 24"><path d="M4 7l16 0" /> <path d="M10 11l0 6" /> <path d="M14 11l0 6" /> <path d="M5 7l1 12a2 2 0 0 0 2 2h8a2 2 0 0 0 2 -2l1 -12" /> <path d="M9 7v-3a1 1 0 0 1 1 -1h4a1 1 0 0 1 1 1v3" /></svg>';

const current = () => inst.list.find((i) => i.id === inst.selected) ?? null;

const LOADER_NAMES = { fabric: "Fabric", quilt: "Quilt", forge: "Forge", neoforge: "NeoForge", vanilla: "Vanilla" };
const loaderName = (i) => LOADER_NAMES[i.loader] ?? "Vanilla";

function ago(ts) {
  if (!ts) return "Never played";
  const d = Math.floor((Date.now() / 1000 - ts) / 86400);
  return d <= 0 ? "Played today" : d === 1 ? "Played yesterday" : `Played ${d} days ago`;
}

async function loadInstances() {
  try {
    inst.list = await invoke("instances_list");
    inst.icons = await invoke("instances_icons").catch(() => ({}));
  } catch (e) {
    inst.list = [];
    $("launch-error").textContent = String(e);
  }
  if (!inst.list.some((i) => i.id === inst.selected)) {
    const want = saved("instance", "");
    inst.selected = inst.list.some((i) => i.id === want) ? want : (inst.list[0]?.id ?? null);
  }
  inst.loaded = true;
  renderInstances();
  updateLaunch();
}

function selectInstance(id) {
  inst.selected = id;
  save("instance", id);
  renderInstances();
  updateLaunch();
}

// library view state
const lib = {
  search: "",
  sort: saved("lib-sort", "played"),
  group: saved("lib-group", "none"),
  view: saved("lib-view", "grid"),
  filters: [], // {kind: "loader"|"version", value}
};
const SORTS = { played: "Last played", name: "Name", created: "Date created", version: "Version" };
const GROUPS = { none: "No grouping", custom: "My groups", loader: "Loader", version: "Version" };
const ICON_CUBE = '<svg viewBox="0 0 24 24"><path d="M12 3l8 4.5l0 9l-8 4.5l-8 -4.5l0 -9l8 -4.5" /> <path d="M12 12l8 -4.5" /> <path d="M12 12l0 9" /> <path d="M12 12l-8 -4.5" /> <path d="M16 5.25l-8 4.5" /></svg>';
const ICON_DOTS = '<svg viewBox="0 0 24 24"><path d="M12 12m-1 0a1 1 0 1 0 2 0a1 1 0 1 0 -2 0" /><path d="M12 19m-1 0a1 1 0 1 0 2 0a1 1 0 1 0 -2 0" /><path d="M12 5m-1 0a1 1 0 1 0 2 0a1 1 0 1 0 -2 0" /></svg>';
const ICON_SWAP = '<svg viewBox="0 0 24 24"><path d="M7 10h14l-4 -4" /><path d="M17 14h-14l4 4" /></svg>';
const ICON_LOCK = '<svg viewBox="0 0 24 24"><path d="M5 13a2 2 0 0 1 2 -2h10a2 2 0 0 1 2 2v6a2 2 0 0 1 -2 2h-10a2 2 0 0 1 -2 -2v-6z" /><path d="M11 16a1 1 0 1 0 2 0a1 1 0 0 0 -2 0" /><path d="M8 11v-4a4 4 0 1 1 8 0v4" /></svg>';
const ICON_UPDATE = '<svg viewBox="0 0 24 24"><path d="M20 11a8.1 8.1 0 0 0 -15.5 -2m-.5 -4v4h4" /><path d="M4 13a8.1 8.1 0 0 0 15.5 2m.5 4v-4h-4" /><path d="M12 12m-1 0a1 1 0 1 0 2 0a1 1 0 1 0 -2 0" /></svg>';
const ICON_PLAY = '<svg viewBox="0 0 24 24"><path d="M7 4v16l13 -8z" /></svg>';

function hueOf(name) {
  let h = 0;
  for (const c of name) h = (h * 31 + c.charCodeAt(0)) % 360;
  return h;
}
function tint(name) {
  const h = hueOf(name);
  return `linear-gradient(145deg, hsl(${h} 50% 40%), hsl(${(h + 45) % 360} 48% 17%))`;
}

/** A small rounded badge; `loader` colors it by mod loader. */
function badge(text, { loader = "", icon = "" } = {}) {
  const b = document.createElement("span");
  b.className = "badge";
  if (loader) b.dataset.loader = loader;
  if (icon) b.innerHTML = icon;
  b.append(text);
  return b;
}
const I_CLOCK = '<svg viewBox="0 0 24 24"><path d="M3 12a9 9 0 1 0 18 0a9 9 0 0 0 -18 0" /><path d="M12 7v5l3 3" /></svg>';
const I_TAG = '<svg viewBox="0 0 24 24"><path d="M7.5 7.5m-1 0a1 1 0 1 0 2 0a1 1 0 1 0 -2 0" /><path d="M3 6v5.172a2 2 0 0 0 .586 1.414l7.71 7.71a2.41 2.41 0 0 0 3.408 0l5.592 -5.592a2.41 2.41 0 0 0 0 -3.408l-7.71 -7.71a2 2 0 0 0 -1.414 -.586h-5.172a3 3 0 0 0 -3 3z" /></svg>';

const svg = (inner) => `<svg viewBox="0 0 24 24">${inner}</svg>`;
const PRESET_ICONS = {
  cube: ICON_CUBE_INNER(),
  sword: '<path d="M20 4v5l-9 7l-4 4l-3 -3l4 -4l7 -9z" /><path d="M6.5 11.5l6 6" />',
  pick: '<path d="M13 8l-9.383 9.418a2.091 2.091 0 0 0 0 2.967a2.11 2.11 0 0 0 2.976 0l9.407 -9.385" /><path d="M9 3h4.586a1 1 0 0 1 .707 .293l6.414 6.414a1 1 0 0 1 .293 .707v4.586a2 2 0 1 1 -4 0v-3l-5 -5h-3a2 2 0 1 1 0 -4z" />',
  flame: '<path d="M12 10.941c2.333 -3.308 .167 -7.823 -1 -8.941c0 3.395 -2.235 5.299 -3.667 6.706c-1.43 1.408 -2.333 3.621 -2.333 5.588c0 3.704 3.134 6.706 7 6.706s7 -3.002 7 -6.706c0 -1.712 -1.232 -4.403 -2.333 -5.588c-2.084 3.353 -3.257 3.353 -4.667 2.235" />',
  leaf: '<path d="M5 21c.5 -4.5 2.5 -8 7 -10" /><path d="M9 18c6.218 0 10.5 -3.288 11 -12v-2h-4.014c-9 0 -11.986 4 -12 9c0 1 0 3 2 5h3z" />',
  bolt: '<path d="M13 3l0 7l6 0l-8 11l0 -7l-6 0l8 -11" />',
  heart: '<path d="M19.5 12.572l-7.5 7.428l-7.5 -7.428a5 5 0 1 1 7.5 -6.566a5 5 0 1 1 7.5 6.572" />',
  star: '<path d="M12 17.75l-6.172 3.245l1.179 -6.873l-5 -4.867l6.9 -1l3.086 -6.253l3.086 6.253l6.9 1l-5 4.867l1.179 6.873z" />',
  ghost: '<path d="M5 11a7 7 0 0 1 14 0v7a1.78 1.78 0 0 1 -3.1 1.4a1.65 1.65 0 0 0 -2.6 0a1.65 1.65 0 0 1 -2.6 0a1.65 1.65 0 0 0 -2.6 0a1.78 1.78 0 0 1 -3.1 -1.4v-7" /><path d="M10 10l.01 0" /><path d="M14 10l.01 0" /><path d="M10 14a3.5 3.5 0 0 0 4 0" />',
  rocket: '<path d="M4 13a8 8 0 0 1 7 7a6 6 0 0 0 3 -5a9 9 0 0 0 6 -8a3 3 0 0 0 -3 -3a9 9 0 0 0 -8 6a6 6 0 0 0 -5 3" /><path d="M7 14a6 6 0 0 0 -3 6a6 6 0 0 0 6 -3" /><path d="M15 9m-1 0a1 1 0 1 0 2 0a1 1 0 1 0 -2 0" />',
  tree: '<path d="M12 13l-2 -2" /><path d="M12 12l2 -2" /><path d="M12 21v-13" /><path d="M9.824 16a3 3 0 0 1 -2.743 -3.69a3 3 0 0 1 .304 -4.833a3 3 0 0 1 4.615 -3.707a3 3 0 0 1 4.614 3.707a3 3 0 0 1 .305 4.833a3 3 0 0 1 -2.919 3.695h-4z" />',
};
function ICON_CUBE_INNER() { return ICON_CUBE.replace(/^<svg[^>]*>/, "").replace(/<\/svg>$/, ""); }

/** Icon of an instance (or of a draft: {icon, id, name}) as background + glyph markup. */
function iconBg(i) {
  const url = i.icon === "custom" ? inst.icons[i.id] : null;
  return url ? `center / cover no-repeat url("${url}")` : tint(i.name);
}
function iconGlyph(i) {
  if (i.icon === "custom" && inst.icons[i.id]) return "";
  const key = i.icon?.startsWith("preset:") ? i.icon.slice(7) : "cube";
  return svg(PRESET_ICONS[key] ?? PRESET_ICONS.cube);
}

function visibleInstances() {
  const q = lib.search.trim().toLowerCase();
  let list = inst.list.filter((i) =>
    (!q || i.name.toLowerCase().includes(q) || i.version_id.includes(q)) &&
    lib.filters.every((f) => (f.kind === "loader" ? i.loader === f.value : i.version_id === f.value))
  );
  const cmp = {
    played: (a, b) => (b.last_played ?? 0) - (a.last_played ?? 0) || b.created - a.created,
    name: (a, b) => a.name.localeCompare(b.name),
    created: (a, b) => b.created - a.created,
    version: (a, b) => b.version_id.localeCompare(a.version_id, undefined, { numeric: true }),
  }[lib.sort];
  return list.sort(cmp);
}

function instanceCard(i) {
  const card = document.createElement("div");
  card.className = "inst-card" + (i.id === inst.selected ? " selected" : "");
  card.innerHTML = `
    <div class="inst-icon">${iconGlyph(i)}
      <span class="inst-badge"></span>
      <button class="play-btn" data-act="play" title="Play">${ICON_PLAY}</button>
    </div>
    <div class="inst-name"></div>
    <div class="inst-meta"></div>
    <div class="inst-sub"></div>`;
  card.style.animationDelay = `${Math.min(inst.list.indexOf(i), 12) * 35}ms`;
  card.querySelector(".inst-icon").style.background = iconBg(i);
  card.querySelector(".inst-badge").appendChild(badge(loaderName(i), { loader: i.loader }));
  card.querySelector(".inst-name").textContent = i.name;
  card.querySelector(".inst-meta").textContent = `Minecraft ${i.version_id}`;
  card.querySelector(".inst-meta").dataset.loader = loaderName(i);
  card.querySelector(".inst-sub").textContent = i.playtime_secs ? `${fmtDuration(i.playtime_secs)} played` : ago(i.last_played);
  card.title = `${i.name}\n${ago(i.last_played)}`;
  card.addEventListener("click", (e) => {
    const act = e.target.closest("[data-act]")?.dataset.act;
    selectInstance(i.id);
    if (act === "play") return $("launch").click();
    openInstancePage(i.id);
  });
  return card;
}

function renderInstances() {
  const wrap = $("instance-grid");
  wrap.innerHTML = "";
  $("sort-btn").innerHTML = `<svg viewBox="0 0 24 24"><path d="M3 9l4 -4l4 4m-4 -4v14" /> <path d="M21 15l-4 4l-4 -4m4 4v-14" /></svg> ${SORTS[lib.sort]} <span class="chev">▾</span>`;
  $("group-btn").innerHTML = `<svg viewBox="0 0 24 24"><path d="M4 4m0 1a1 1 0 0 1 1 -1h4a1 1 0 0 1 1 1v4a1 1 0 0 1 -1 1h-4a1 1 0 0 1 -1 -1z" /> <path d="M14 4m0 1a1 1 0 0 1 1 -1h4a1 1 0 0 1 1 1v4a1 1 0 0 1 -1 1h-4a1 1 0 0 1 -1 -1z" /> <path d="M4 14m0 1a1 1 0 0 1 1 -1h4a1 1 0 0 1 1 1v4a1 1 0 0 1 -1 1h-4a1 1 0 0 1 -1 -1z" /> <path d="M14 14m0 1a1 1 0 0 1 1 -1h4a1 1 0 0 1 1 1v4a1 1 0 0 1 -1 1h-4a1 1 0 0 1 -1 -1z" /></svg> ${GROUPS[lib.group]} <span class="chev">▾</span>`;
  renderFilterChips();

  if (!inst.loaded) {
    wrap.innerHTML = '<div class="instance-grid">' + '<div class="skeleton"></div>'.repeat(6) + "</div>";
    return;
  }
  if (!inst.list.length) {
    wrap.innerHTML = `<div class="instance-grid"><div class="instance-empty"><img src="logo.svg" alt="" /><h3>Your library is empty</h3>
      <div>Create an instance, or bring in the ones you already have from another launcher.</div>
      <div class="btn-row" style="justify-content:center;margin-top:8px"><button class="btn-green" id="empty-new">Create your first instance</button><button class="ghost" id="empty-import">Import instances</button></div></div></div>`;
    $("empty-new").addEventListener("click", () => openModal(null));
    $("empty-import").addEventListener("click", openImport);
    return;
  }
  const list = visibleInstances();
  if (!list.length) {
    wrap.innerHTML = '<div class="instance-empty">No instances match your search or filters.</div>';
    return;
  }
  const groups = new Map();
  for (const i of list) {
    const key = lib.group === "loader" ? loaderName(i) : lib.group === "version" ? i.version_id : lib.group === "custom" ? (i.group || "Ungrouped") : "";
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(i);
  }
  for (const [key, items] of groups) {
    if (key) {
      const label = document.createElement("div");
      label.className = "group-label";
      label.textContent = `${key} · ${items.length}`;
      wrap.appendChild(label);
    }
    const grid = document.createElement("div");
    grid.className = "instance-grid" + (lib.view === "list" ? " list" : "");
    items.forEach((i) => grid.appendChild(instanceCard(i)));
    wrap.appendChild(grid);
  }
}

function renderFilterChips() {
  const box = $("filter-chips");
  box.innerHTML = "";
  lib.filters.forEach((f, idx) => {
    const b = document.createElement("button");
    b.className = "chip-x";
    b.textContent = `${f.kind === "loader" ? "Loader" : "Version"}: ${f.kind === "loader" ? (LOADER_NAMES[f.value] ?? f.value) : f.value} ✕`;
    b.addEventListener("click", () => { lib.filters.splice(idx, 1); renderInstances(); });
    box.appendChild(b);
  });
}

// small popup menu anchored to a button
let popAnchor = null;
function popMenu(anchor, sections, onPick, opts = {}) {
  const pop = $("pop");
  if (!pop.classList.contains("hidden") && popAnchor === anchor) return closePop();
  pop.innerHTML = "";
  for (const sec of sections) {
    if (sec.title) { const t = document.createElement("div"); t.className = "sect"; t.textContent = sec.title; pop.appendChild(t); }
    for (const it of sec.items) {
      const b = document.createElement("button");
      b.className = it.on ? "on" : "";
      b.textContent = it.label;
      if (it.disabled) b.disabled = true;
      b.addEventListener("click", () => { closePop(); onPick(it); });
      pop.appendChild(b);
    }
  }
  pop.classList.remove("hidden");
  const r = anchor.getBoundingClientRect();
  const w = pop.offsetWidth;
  const left = opts.right ? r.right - w : r.left;
  pop.style.left = `${Math.max(8, Math.min(left, window.innerWidth - w - 8))}px`;
  const below = r.bottom + 6;
  pop.style.top = `${below + pop.offsetHeight > window.innerHeight ? Math.max(8, r.top - 6 - pop.offsetHeight) : below}px`;
  popAnchor = anchor;
}
function closePop() { $("pop").classList.add("hidden"); popAnchor = null; }
document.addEventListener("click", (e) => { if (!e.target.closest("#pop, .pill, .row-actions")) closePop(); });

$("inst-search").addEventListener("input", () => { lib.search = $("inst-search").value; renderInstances(); });
$("sort-btn").addEventListener("click", () =>
  popMenu($("sort-btn"), [{ items: Object.entries(SORTS).map(([k, label]) => ({ k, label, on: k === lib.sort })) }],
    (it) => { lib.sort = it.k; save("lib-sort", it.k); renderInstances(); }));
$("group-btn").addEventListener("click", () =>
  popMenu($("group-btn"), [{ items: Object.entries(GROUPS).map(([k, label]) => ({ k, label, on: k === lib.group })) }],
    (it) => { lib.group = it.k; save("lib-group", it.k); renderInstances(); }));
$("add-filter").addEventListener("click", () => {
  const versions = [...new Set(inst.list.map((i) => i.version_id))];
  popMenu($("add-filter"), [
    { title: "Loader", items: Object.entries(LOADER_NAMES).map(([value, label]) => ({ kind: "loader", value, label })) },
    ...(versions.length ? [{ title: "Version", items: versions.map((v) => ({ kind: "version", value: v, label: v })) }] : []),
  ], (it) => {
    if (!lib.filters.some((f) => f.kind === it.kind && f.value === it.value)) lib.filters.push({ kind: it.kind, value: it.value });
    renderInstances();
  });
});

async function deleteInstance() {
  const target = inst.editing;
  if (!target) return;
  let worlds = 0;
  try { worlds = (await invoke("worlds_info", { instanceId: target.id })).worlds.length; } catch {}
  const r = await confirmDialog({
    title: `Delete "${target.name}"?`,
    body: "The instance moves to the trash. You can restore it from Settings for 14 days, after that it is gone for good.",
    list: [`${worlds} ${worlds === 1 ? "world" : "worlds"}`, target.playtime_secs ? `${fmtDuration(target.playtime_secs)} of playtime` : "Never played"],
    ok: "Move to trash",
    danger: true,
  });
  if (!r.ok) return;
  try {
    await invoke("instances_delete", { id: target.id });
  } catch (e) {
    $("modal-error").textContent = String(e);
    return;
  }
  closeModal();
  if (inst.selected === target.id) inst.selected = null;
  await loadInstances();
  if (ip.id === target.id) leaveInstancePage();
  loadTrash();
}

function updateLaunch() {
  const cur = current();
  if (state.running) {
    $("launch").disabled = true;
    $("launch-title").textContent = "LAUNCH GAME";
    $("launch-sub").textContent = "Running…";
  } else if (!cur) {
    $("launch").disabled = false;
    $("launch-title").textContent = "NEW INSTANCE";
    $("launch-sub").textContent = "Create your first instance";
  } else {
    $("launch").disabled = false;
    $("launch-title").textContent = "LAUNCH GAME";
    $("launch-sub").textContent = `${cur.version_id} · ${loaderName(cur)}`;
  }
  $("launch-caret").classList.toggle("hidden", inst.list.length < 2);
  $("hero-name").textContent = cur ? cur.name : inst.loaded ? "No instance yet" : "Solar Client";
  const hb = $("hero-badges");
  hb.innerHTML = "";
  if (cur) {
    hb.append(badge(loaderName(cur), { loader: cur.loader }), badge(`Minecraft ${cur.version_id}`, { icon: I_TAG }));
    if (cur.playtime_secs) hb.append(badge(`${fmtDuration(cur.playtime_secs)} played`, { icon: I_CLOCK }));
    else hb.append(badge(ago(cur.last_played), { icon: I_CLOCK }));
  }
  $("ip-play").disabled = state.running;
  $("ip-play").querySelector("span").textContent = state.running ? "Running…" : "Play";
  if (ip.id) renderInstanceHeader();
}

function setRunning(running) {
  state.running = running;
  updateLaunch();
}

// instance picker under the launch button
function toggleMenu(force) {
  const menu = $("inst-menu");
  const open = force ?? menu.classList.contains("hidden");
  menu.classList.toggle("hidden", !open);
  if (!open) return;
  menu.innerHTML = "";
  for (const i of inst.list) {
    const b = document.createElement("button");
    b.className = "menu-item" + (i.id === inst.selected ? " active" : "");
    b.textContent = `${i.name} · ${i.version_id} ${loaderName(i)}`;
    b.addEventListener("click", () => { selectInstance(i.id); toggleMenu(false); });
    menu.appendChild(b);
  }
}
document.addEventListener("click", (e) => { if (!e.target.closest(".launch-wrap")) toggleMenu(false); });

// ---------- create / edit modal ----------
function fillVersions(selectedId) {
  const sel = $("inst-version");
  const all = $("inst-snapshots").checked;
  sel.innerHTML = "";
  const versions = state.manifest?.versions ?? [];
  for (const v of versions) {
    if (v.type !== "release" && !all && v.id !== selectedId) continue;
    const o = document.createElement("option");
    o.value = v.id;
    o.textContent = v.type === "release" ? v.id : `${v.id} (${KIND_LABEL[v.type] ?? v.type})`;
    sel.appendChild(o);
  }
  sel.value = selectedId && versions.some((v) => v.id === selectedId) ? selectedId : (versions.some((v) => v.id === DEFAULT_VERSION) ? DEFAULT_VERSION : state.manifest?.latest.release ?? "");
}

const DEFAULT_VERSION = "26.3";

let iconDraft = { kind: "keep" };
function drawIconDraft() {
  const prev = $("inst-icon-prev");
  const base = inst.editing ?? { id: "", name: $("inst-name").value || "New", icon: null };
  let view;
  if (iconDraft.kind === "preset") view = { ...base, icon: `preset:${iconDraft.value}` };
  else if (iconDraft.kind === "default") view = { ...base, icon: null };
  else if (iconDraft.kind === "png") view = { ...base, icon: null };
  else view = base;
  view = { ...view, name: $("inst-name").value || base.name };
  if (iconDraft.kind === "png") { prev.style.background = `center / cover no-repeat url("data:image/png;base64,${iconDraft.value}")`; prev.innerHTML = ""; return; }
  prev.style.background = iconBg(view);
  prev.innerHTML = iconGlyph(view);
}
function fillIconGrid() {
  const grid = $("inst-icon-grid");
  grid.innerHTML = "";
  for (const [k, inner] of Object.entries(PRESET_ICONS)) {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "icon-cell";
    b.title = k;
    b.innerHTML = svg(inner);
    b.addEventListener("click", () => { iconDraft = { kind: "preset", value: k === "cube" ? "" : k }; if (k === "cube") iconDraft = { kind: "default" }; grid.classList.add("hidden"); drawIconDraft(); });
    grid.appendChild(b);
  }
}
const syncDefaultsRow = () => $("inst-defaults-row").classList.toggle("hidden", !!inst.editing || $("inst-loader").value !== "fabric");
$("inst-loader").addEventListener("change", syncDefaultsRow);
$("inst-icon-choose").addEventListener("click", () => { fillIconGrid(); $("inst-icon-grid").classList.toggle("hidden"); });
$("inst-icon-reset").addEventListener("click", () => { iconDraft = { kind: "default" }; $("inst-icon-grid").classList.add("hidden"); drawIconDraft(); });
$("inst-icon-upload").addEventListener("click", () => { $("inst-icon-file").value = ""; $("inst-icon-file").click(); });
$("inst-icon-file").addEventListener("change", async () => {
  const f = $("inst-icon-file").files[0];
  if (!f) return;
  try {
    const bmp = await createImageBitmap(f);
    const c = document.createElement("canvas");
    c.width = c.height = 256;
    const side = Math.min(bmp.width, bmp.height); // centre square crop
    c.getContext("2d").drawImage(bmp, (bmp.width - side) / 2, (bmp.height - side) / 2, side, side, 0, 0, 256, 256);
    iconDraft = { kind: "png", value: c.toDataURL("image/png").split(",")[1] };
    drawIconDraft();
  } catch { $("modal-error").textContent = "That file is not an image the launcher can read."; }
});
$("inst-name").addEventListener("input", () => { if (iconDraft.kind !== "png") drawIconDraft(); });

// The built-in mod exists for Fabric on Minecraft 26.3 only.
function syncSolarRow() {
  const ok = $("inst-loader").value === "fabric" && /^26\.3(\.|$)/.test($("inst-version").value);
  $("inst-solar-row").classList.toggle("hidden", !ok);
}
$("inst-loader").addEventListener("change", syncSolarRow);
$("inst-version").addEventListener("change", syncSolarRow);

async function openModal(instance) {
  inst.editing = instance;
  iconDraft = { kind: instance ? "keep" : "default" };
  $("inst-icon-grid").classList.add("hidden");
  $("modal-error").textContent = "";
  $("modal-title").textContent = instance ? "Edit instance" : "New instance";
  $("modal-save").textContent = instance ? "Save" : "Create";
  $("modal-delete").classList.toggle("hidden", !instance);
  $("modal-tools").classList.toggle("hidden", !instance);
  setTimeout(syncDefaultsRow, 0);
  $("inst-defaults").checked = true;
  $("modal-delete").dataset.armed = "";
  $("modal-delete").textContent = "Delete instance";
  $("inst-name").value = instance?.name ?? "";
  $("inst-memory").value = instance?.memory_mb ? String(instance.memory_mb) : "";
  drawIconDraft();
  $("inst-group").value = instance?.group ?? "";
  $("inst-share").checked = instance ? !!instance.shared_options : true;
  $("inst-solar").checked = instance ? instance.solar_mod !== false : true;
  $("group-list").innerHTML = [...new Set(inst.list.map((i) => i.group).filter(Boolean))].map((g) => `<option value="${g.replace(/"/g, "&quot;")}">`).join("");
  await fillJava(instance?.java_path ?? "");
  $("inst-loader").value = instance?.loader ?? settings?.default_loader ?? "fabric";
  $("inst-snapshots").checked = false;
  $("modal").classList.remove("hidden");
  if (!state.manifest) {
    $("modal-error").textContent = "Loading versions…";
    await loadManifest();
    $("modal-error").textContent = state.manifest ? "" : "Could not load the version list. Check your connection.";
  }
  fillVersions(instance?.version_id);
  syncSolarRow();
  $("inst-name").focus();
}

const closeModal = () => $("modal").classList.add("hidden");

$("inst-snapshots").addEventListener("change", () => { fillVersions($("inst-version").value); syncSolarRow(); });
$("modal-cancel").addEventListener("click", closeModal);
$("modal-delete").addEventListener("click", deleteInstance);
$("modal").addEventListener("click", (e) => { if (e.target === $("modal")) closeModal(); });
document.addEventListener("keydown", (e) => { if (e.key === "Escape") closeModal(); });
$("new-instance").addEventListener("click", () => openModal(null));

$("modal-save").addEventListener("click", async () => {
  const v = state.manifest?.versions.find((x) => x.id === $("inst-version").value);
  if (!v) { $("modal-error").textContent = "Pick a version"; return; }
  const args = {
    name: $("inst-name").value,
    versionId: v.id,
    versionUrl: v.url,
    loader: $("inst-loader").value,
    memoryMb: $("inst-memory").value ? Number($("inst-memory").value) : null,
  };
  $("modal-save").disabled = true;
  $("modal-error").textContent = "Working…";
  let migrate = false;
  try {
    // Changing the version or loader of an existing instance: check mods and offer a world backup.
    const old = inst.editing;
    if (old && (old.version_id !== args.versionId || old.loader !== args.loader)) {
      $("modal-error").textContent = "Checking your mods…";
      let compat = { incompatible: [], untracked: 0 };
      try { compat = await invoke("mods_compat", { instanceId: old.id, version: args.versionId, loader: args.loader }); } catch {}
      const lines = compat.incompatible.map((m) => `${m.title} has no build for this version and will be switched off`);
      if (compat.untracked) lines.push(`${compat.untracked} file${compat.untracked === 1 ? "" : "s"} added by hand can't be checked`);
      const r = await confirmDialog({
        title: `Switch to ${args.versionId} (${LOADER_NAMES[args.loader] ?? args.loader})?`,
        body: "Worlds can break when you change the game version, especially when going to an older one. Mods and packs will be moved to matching builds where they exist.",
        list: lines,
        ok: "Change version",
        option: { label: "Back up my worlds first", checked: true },
      });
      if (!r.ok) { $("modal-error").textContent = ""; return; }
      if (r.option) {
        $("modal-error").textContent = "Backing up worlds…";
        try { await invoke("worlds_backup_all", { instanceId: old.id }); } catch (e) { $("modal-error").textContent = `Backup failed: ${e}`; return; }
      }
      migrate = true;
    }
    $("modal-error").textContent = "Working…";
    const saved_ = inst.editing
      ? await invoke("instances_update", { id: inst.editing.id, ...args })
      : await invoke("instances_create", args);
    if (!inst.editing && args.loader === "fabric" && $("inst-defaults").checked) {
      $("modal-error").textContent = "Installing performance mods…";
      const failed = await invoke("defaults_install", { instanceId: saved_.id });
      if (failed.length) alert(`Some mods could not be installed:\n${failed.join("\n")}`);
    }
    if (iconDraft.kind === "png") await invoke("instances_upload_icon", { id: saved_.id, png: iconDraft.value });
    else if (iconDraft.kind === "preset") await invoke("instances_set_icon", { id: saved_.id, preset: iconDraft.value });
    else if (iconDraft.kind === "default" && inst.editing) await invoke("instances_set_icon", { id: saved_.id, preset: "" });
    await invoke("instances_set_extras", { id: saved_.id, group: $("inst-group").value, javaPath: javaChoice(), sharedOptions: $("inst-share").checked, solarMod: $("inst-solar").checked });
    let note = "";
    if (migrate) {
      $("modal-error").textContent = "Updating mods and packs…";
      try {
        const rep = await invoke("mods_migrate", { instanceId: saved_.id, disable: true });
        note = `Updated ${rep.updated} item${rep.updated === 1 ? "" : "s"}${rep.disabled.length ? `; switched off: ${rep.disabled.join(", ")}` : ""}.`;
      } catch (e) { note = `Mods could not be updated: ${e}`; }
    }
    closeModal();
    if (note) setTimeout(() => { if (ip.id === saved_.id) $("content-status").textContent = note; }, 400);
    inst.selected = saved_.id;
    save("instance", saved_.id);
    await loadInstances();
  } catch (e) {
    $("modal-error").textContent = String(e);
  } finally {
    $("modal-save").disabled = false;
  }
});

// ---------- launch ----------
$("launch").addEventListener("click", async (e) => {
  if (e.target.closest(".caret")) return toggleMenu();
  const cur = current();
  if (!cur) return openModal(null);

  $("launch-error").textContent = "";
  $("ip-error").textContent = "";
  $("log").textContent = "";
  $("log").classList.toggle("hidden", settings?.show_log === false);
  $("progress").classList.remove("hidden");
  setRunning(true);
  try {
    await invoke("launch_game", {
      instanceId: cur.id,
      username: $("username").value.trim(),
    });
  } catch (err) {
    $("launch-error").textContent = String(err);
    $("ip-error").textContent = String(err);
    $("progress").classList.add("hidden");
    $("ip-progress").classList.add("hidden");
    setRunning(false);
  }
});

listen("launch-progress", ({ payload: p }) => {
  const bar = $("bar");
  if (p.stage === "running") {
    $("progress").classList.add("hidden");
    return;
  }
  $("progress").classList.remove("hidden");
  if (p.total > 0) {
    bar.classList.remove("indeterminate");
    bar.style.width = `${Math.round((p.done / p.total) * 100)}%`;
    $("progress-text").textContent = `${p.message} (${p.done}/${p.total})`;
  } else {
    bar.classList.add("indeterminate");
    bar.style.width = "";
    $("progress-text").textContent = p.message;
  }
});

listen("game-log", ({ payload: raw }) => {
  // Modern versions log as log4j XML; show only the message text.
  let line = raw;
  const msg = raw.match(/<!\[CDATA\[(.*?)\]\]>/);
  if (msg) line = msg[1];
  else if (/^\s*<\/?log4j:/.test(raw)) return;
  const log = $("log");
  const atBottom = log.scrollTop + log.clientHeight >= log.scrollHeight - 8;
  log.textContent += line + "\n";
  if (atBottom) log.scrollTop = log.scrollHeight;
});

listen("game-exit", ({ payload: code }) => {
  toast(code === 0 || code == null ? "Game closed" : `Game exited with code ${code}`, code === 0 || code == null ? "info" : "error", 5000);
  $("log").textContent += `\n[game exited with code ${code}]\n`;
  setRunning(false);
  loadInstances(); // refresh "last played"
});

loadManifest();
loadInstances();

// ---------- settings ----------
let settings = null;
let sys = null;
const gb = (mb) => `${(mb / 1024).toFixed(mb % 1024 ? 1 : 0)} GB`;

function renderSettings() {
  if (!settings) return;
  $("s-mem-auto").checked = settings.memory_auto;
  $("s-mem-manual").checked = !settings.memory_auto;
  if (sys) {
    const max = Math.max(2048, Math.floor(sys.total_mb / 512) * 512);
    $("s-mem-range").max = max;
    $("s-mem-info").textContent =
      `Picks ${gb(sys.recommended_mb)} for the game. This machine has ${gb(sys.total_mb)} of RAM (${gb(sys.available_mb)} free) and ${sys.cpus} CPU threads.`;
  }
  $("s-mem-range").value = settings.memory_mb;
  $("s-mem-label").textContent = gb(Number($("s-mem-range").value));
  document.querySelector(".range-row").classList.toggle("off", settings.memory_auto);
  $("s-optimized").checked = settings.optimized_jvm;
  $("s-java").value = settings.java_path;
  $("s-jvmargs").value = settings.jvm_args;
  $("s-fullscreen").checked = settings.fullscreen;
  $("s-width").value = settings.width || "";
  $("s-height").value = settings.height || "";
  $("s-loader").value = settings.default_loader;
  $("s-downloads").value = settings.downloads;
  $("s-showlog").checked = settings.show_log;
  $("s-cfkey").value = settings.curseforge_key;
  $("s-autoupdate").checked = settings.auto_update_content;
  $("s-checkupdates").checked = settings.check_launcher_updates;
  $("s-discord").checked = settings.discord_rpc;
  $("s-tray").checked = settings.close_to_tray;
}

function collectSettings() {
  return {
    ...settings,
    memory_auto: $("s-mem-auto").checked,
    memory_mb: Number($("s-mem-range").value),
    optimized_jvm: $("s-optimized").checked,
    jvm_args: $("s-jvmargs").value,
    java_path: $("s-java").value,
    fullscreen: $("s-fullscreen").checked,
    width: Number($("s-width").value) || 0,
    height: Number($("s-height").value) || 0,
    downloads: Number($("s-downloads").value) || 16,
    default_loader: $("s-loader").value,
    show_log: $("s-showlog").checked,
    curseforge_key: $("s-cfkey").value,
    auto_update_content: $("s-autoupdate").checked,
    check_launcher_updates: $("s-checkupdates").checked,
    discord_rpc: $("s-discord").checked,
    close_to_tray: $("s-tray").checked,
  };
}

let saveTimer;
function scheduleSave() {
  $("s-status").textContent = "";
  $("s-status").style.color = "";
  document.querySelector(".range-row").classList.toggle("off", $("s-mem-auto").checked);
  $("s-mem-label").textContent = gb(Number($("s-mem-range").value));
  clearTimeout(saveTimer);
  saveTimer = setTimeout(async () => {
    try {
      settings = await invoke("settings_set", { settings: collectSettings() });
      $("s-status").textContent = "Saved";
    } catch (e) {
      $("s-status").textContent = String(e);
      $("s-status").style.color = "#ff7a7a";
    }
  }, 400);
}

document.querySelectorAll("#tab-settings [id^=s-]:is(input,select)").forEach((el) => {
  el.addEventListener("input", scheduleSave);
  el.addEventListener("change", scheduleSave);
});

$("s-open-data").addEventListener("click", () => invoke("open_data_dir").catch((e) => ($("s-status").textContent = String(e))));
$("s-reset").addEventListener("click", async () => {
  settings = await invoke("settings_set", {
    settings: { ...settings, memory_auto: true, memory_mb: 4096, optimized_jvm: true, jvm_args: "", java_path: "", fullscreen: false,
                width: 0, height: 0, downloads: 16, default_loader: "fabric", show_log: true,
                curseforge_key: settings?.curseforge_key ?? "", auto_update_content: false, check_launcher_updates: true, discord_rpc: true },
  });
  renderSettings();
  $("s-status").textContent = "Reset";
});

async function loadSettings() {
  try {
    [settings, sys] = await Promise.all([invoke("settings_get"), invoke("system_info")]);
    renderSettings();
    if (!settings.first_run_done) openWelcome();
    if (await invoke("curseforge_builtin")) {
      $("s-cfkey").placeholder = "Built in. Only fill this to use your own key";
      $("s-cf-note").textContent = "CurseForge is built into this version of Solar Client. Your own key, if you enter one, takes priority.";
    }
  } catch (e) {
    $("s-status").textContent = String(e);
  }
}
loadSettings();

// ---------- mods ----------
const mods = { page: 0, kind: "mods", world: "", worlds: [], source: "modrinth", view: "browse", offset: 0, hits: [], total: 0, installed: [], busy: new Set(), timer: null, seq: 0 };
const NOUN = {
  mods: ["mod", "mods"], resourcepacks: ["resource pack", "resource packs"], shaderpacks: ["shader", "shaders"], datapacks: ["data pack", "data packs"],
};
const fmtNum = (n) => (n >= 1e6 ? `${(n / 1e6).toFixed(1)}M` : n >= 1e3 ? `${(n / 1e3).toFixed(1)}K` : String(n));

function modsEnter() {
  const cur = current();
  const blocked = $("mods-blocked");
  $("mods-target").textContent = cur ? `${cur.name} · ${cur.version_id} ${loaderName(cur)}` : "";
  let msg = "";
  if (!cur) msg = "Create an instance first, then come back to add content.";
  else if (mods.kind === "mods" && cur.loader === "vanilla") msg = "This instance has no mod loader. Edit it and choose Fabric, Quilt, Forge or NeoForge to install mods.";
  else if (mods.kind === "shaderpacks") msg = "";
  $("mods-search").placeholder = `Search ${NOUN[mods.kind][1]}…`;
  blocked.textContent = msg;
  blocked.classList.toggle("hidden", !msg);
  $("mods-main").classList.toggle("hidden", !!msg);
  if (!msg) loadWorlds().then(() => refreshInstalled()).then(() => { modsRender(); if (mods.view === "browse") modsSearch(true); });
}

async function loadWorlds() {
  const sel = $("mods-world");
  const cur = current();
  const isData = mods.kind === "datapacks";
  sel.classList.toggle("hidden", !isData || mods.view === "installed");
  if (!isData || !cur) return;
  try { mods.worlds = await invoke("worlds_list", { instanceId: cur.id }); } catch { mods.worlds = []; }
  sel.innerHTML = "";
  for (const w of mods.worlds) { const o = document.createElement("option"); o.value = w; o.textContent = `World: ${w}`; sel.appendChild(o); }
  if (!mods.worlds.includes(mods.world)) mods.world = mods.worlds[0] ?? "";
  sel.value = mods.world;
}

async function refreshInstalled() {
  const cur = current();
  try { mods.installed = cur ? await invoke("mods_installed", { instanceId: cur.id, kind: mods.kind, world: null }) : []; } catch { mods.installed = []; }
}

const isInstalled = (hit) => mods.installed.some((m) => m.source === hit.source && m.project_id === hit.id && (mods.kind !== "datapacks" || m.world === mods.world));

const PAGE_SIZE = 20;
const MAX_PAGES = 400; // the sites stop serving results past a few thousand

async function modsSearch(reset) {
  const cur = current();
  if (!cur || mods.view !== "browse") return;
  if (reset) { mods.page = 0; mods.hits = []; }
  mods.offset = mods.page * PAGE_SIZE;
  const seq = ++mods.seq;
  $("mods-status").textContent = "Searching…";
  try {
    const res = await invoke("mods_search", {
      source: mods.source, instanceId: cur.id, kind: mods.kind, query: $("mods-search").value.trim(), offset: mods.offset, sort: $("mods-sort").value,
    });
    if (seq !== mods.seq) return;
    mods.hits = res.hits;
    mods.total = res.total;
    $("mods-status").textContent = res.hits.length || mods.hits.length ? "" : `No ${NOUN[mods.kind][1]} found for this version.`;
  } catch (e) {
    if (seq !== mods.seq) return;
    mods.hits = [];
    mods.total = 0;
    $("mods-status").textContent = String(e);
  }
  modsRender();
}

function modRow(icon, title, author, desc, side, link) {
  const row = document.createElement("div");
  row.className = "mod-row";
  let img;
  if (icon) {
    img = document.createElement("img");
    img.src = icon;
    img.alt = "";
    img.loading = "lazy";
  } else {
    img = document.createElement("div");
  }
  img.className = "mod-icon";
  const info = document.createElement("div");
  info.className = "mod-info";
  info.innerHTML = '<div class="mod-title"><span class="t"></span><span class="mod-author"></span></div><div class="mod-desc"></div>';
  const t = info.querySelector(".t");
  if (link) { const a = document.createElement("a"); a.href = "#"; a.dataset.url = link; a.textContent = title; t.appendChild(a); }
  else t.textContent = title;
  info.querySelector(".mod-author").textContent = author;
  info.querySelector(".mod-desc").textContent = desc;
  row.append(img, info, side);
  return row;
}

function modsRender() {
  const list = $("mods-list");
  list.innerHTML = "";
  const cur = current();
  if (mods.view === "installed") {
    $("mods-pager").classList.add("hidden");
    $("mods-status").textContent = mods.installed.length ? "" : `No ${NOUN[mods.kind][1]} installed yet.`;
    for (const m of mods.installed) {
      const side = document.createElement("div");
      side.className = "mod-side";
      const rm = document.createElement("button");
      rm.className = "ghost small";
      rm.textContent = "Remove";
      rm.addEventListener("click", async () => {
        if (!(await confirmRemoval(cur.id, mods.kind, m.world, m))) return;
        try { await invoke("mods_remove", { instanceId: cur.id, kind: mods.kind, world: m.world, fileName: m.file_name }); } catch (e) { $("mods-status").textContent = String(e); }
        await offerUnusedCleanup(cur.id, mods.kind);
        await refreshInstalled();
        modsRender();
      });
      side.appendChild(rm);
      const row = modRow(m.icon_url, m.title, m.version, m.file_name, side, null);
      if (m.dependency) { const tg = document.createElement("span"); tg.className = "tag"; tg.textContent = "dependency"; row.querySelector(".t").after(tg); }
      if (m.world) { const tg = document.createElement("span"); tg.className = "tag"; tg.textContent = m.world; row.querySelector(".t").after(tg); }
      if (m.source === "local") { const tg = document.createElement("span"); tg.className = "tag"; tg.textContent = "added by hand"; row.querySelector(".t").after(tg); }
      list.appendChild(row);
    }
    return;
  }
  for (const h of mods.hits) {
    const side = document.createElement("div");
    side.className = "mod-side";
    const btn = document.createElement("button");
    btn.className = "primary-sm small";
    const key = `${h.source}:${h.id}`;
    if (isInstalled(h)) { btn.textContent = "Installed"; btn.disabled = true; }
    else if (mods.busy.has(key)) { btn.textContent = "Installing…"; btn.disabled = true; }
    else {
      btn.textContent = "Install";
      btn.addEventListener("click", async () => {
        if (mods.kind === "datapacks" && !mods.world) { $("mods-status").textContent = "Data packs go inside a world. Create a world in the game first."; return; }
        mods.busy.add(key);
        $("mods-status").textContent = "";
        modsRender();
        try {
          const added = await invoke("mods_install", { source: h.source, instanceId: cur.id, kind: mods.kind, world: mods.kind === "datapacks" ? mods.world : null, projectId: h.id });
          const deps = added.length - 1;
          $("mods-status").textContent = "";
          toast(deps > 0 ? `Installed ${h.title} and ${deps} required ${deps === 1 ? "item" : "items"}` : `Installed ${h.title}`);
        } catch (e) {
          $("mods-status").textContent = String(e);
        }
        mods.busy.delete(key);
        await refreshInstalled();
        modsRender();
      });
    }
    const dl = document.createElement("span");
    dl.className = "mod-dl";
    dl.textContent = `${fmtNum(h.downloads)} downloads`;
    side.append(btn, dl);
    list.appendChild(modRow(h.icon_url, h.title, `by ${h.author}`, h.description, side, h.url));
  }
  renderPager();
}

document.querySelectorAll("#mods-kind button").forEach((b) => b.addEventListener("click", () => {
  document.querySelectorAll("#mods-kind button").forEach((x) => x.classList.toggle("on", x === b));
  mods.kind = b.dataset.kind;
  mods.hits = [];
  modsEnter();
}));
$("mods-world").addEventListener("change", () => { mods.world = $("mods-world").value; modsRender(); });
document.querySelectorAll("#mods-source button").forEach((b) => b.addEventListener("click", () => {
  document.querySelectorAll("#mods-source button").forEach((x) => x.classList.toggle("on", x === b));
  mods.source = b.dataset.source;
  modsSearch(true);
}));
document.querySelectorAll("#mods-view button").forEach((b) => b.addEventListener("click", async () => {
  document.querySelectorAll("#mods-view button").forEach((x) => x.classList.toggle("on", x === b));
  mods.view = b.dataset.view;
  $("mods-search").classList.toggle("hidden", mods.view === "installed");
  $("mods-sort").classList.toggle("hidden", mods.view === "installed");
  $("mods-source").classList.toggle("hidden", mods.view === "installed");
  $("mods-world").classList.toggle("hidden", mods.kind !== "datapacks" || mods.view === "installed");
  if (mods.view === "installed") { await refreshInstalled(); modsRender(); } else { modsRender(); modsSearch(true); }
}));
$("mods-search").addEventListener("input", () => { clearTimeout(mods.timer); mods.timer = setTimeout(() => modsSearch(true), 350); });
$("mods-sort").addEventListener("change", () => modsSearch(true));

function renderPager() {
  const pager = $("mods-pager");
  const pages = Math.min(MAX_PAGES, Math.ceil(mods.total / PAGE_SIZE));
  pager.classList.toggle("hidden", pages <= 1);
  if (pages <= 1) return;
  pager.innerHTML = "";
  const go = (p) => { mods.page = Math.max(0, Math.min(pages - 1, p)); $("mods-list").scrollTop = 0; modsSearch(false); };
  const btn = (label, p, { on = false, off = false, title = "" } = {}) => {
    const b = document.createElement("button");
    b.className = "page-btn" + (on ? " on" : "");
    b.textContent = label;
    b.disabled = off;
    if (title) b.title = title;
    b.addEventListener("click", () => go(p));
    pager.appendChild(b);
  };
  const gap = () => { const s = document.createElement("span"); s.className = "page-gap"; s.textContent = "…"; pager.appendChild(s); };
  btn("‹", mods.page - 1, { off: mods.page === 0, title: "Previous page" });
  const shown = new Set([0, pages - 1]);
  for (let p = mods.page - 2; p <= mods.page + 2; p++) if (p >= 0 && p < pages) shown.add(p);
  let last = -1;
  for (const p of [...shown].sort((a, b) => a - b)) {
    if (p - last > 1) gap();
    btn(String(p + 1), p, { on: p === mods.page });
    last = p;
  }
  btn("›", mods.page + 1, { off: mods.page >= pages - 1, title: "Next page" });
}

// ---------- instance page ----------
const ip = { id: null, tab: "mods", kind: "mods", path: "", logTimer: null, uploadKind: "mods" };
const fmtSize = (b) => (b >= 1048576 ? `${(b / 1048576).toFixed(1)} MB` : b >= 1024 ? `${Math.round(b / 1024)} KB` : `${b} B`);
const ipInst = () => inst.list.find((i) => i.id === ip.id) ?? null;

function openInstancePage(id) {
  ip.id = id;
  ip.path = "";
  ip.sum = null;
  ip.updates = null;
  document.querySelectorAll(".tab").forEach((t) => t.classList.toggle("active", t.id === "tab-instance"));
  renderInstanceHeader();
  ipTab(ip.tab);
}

function leaveInstancePage() {
  ip.id = null;
  clearInterval(ip.logTimer);
  showTab("play");
}

function renderInstanceHeader() {
  const i = ipInst();
  if (!i) return;
  $("ip-name").textContent = i.name;
  const meta = $("ip-meta");
  meta.innerHTML = "";
  meta.append(badge(loaderName(i), { loader: i.loader }), badge(`Minecraft ${i.version_id}`, { icon: I_TAG }), badge(i.playtime_secs ? `${fmtDuration(i.playtime_secs)} played` : ago(i.last_played), { icon: I_CLOCK }));
  document.querySelector("#tab-instance .ip-head").style.setProperty("--h", hueOf(i.name));
  $("ip-icon").style.background = iconBg(i);
  $("ip-icon").innerHTML = iconGlyph(i);
  $("crumb").textContent = `Launchpad / ${i.name}`;
}

function ipTab(name) {
  ip.tab = name;
  clearInterval(ip.logTimer);
  document.querySelectorAll(".ip-tab").forEach((b) => b.classList.toggle("on", b.dataset.ip === name));
  requestAnimationFrame(moveTabIndicator);
  const isContent = name in KIND_TITLES;
  if (isContent) ip.kind = name;
  const pane = isContent ? "content" : name === "shots" ? "shots" : name;
  for (const p of ["content", "worlds", "shots", "settings", "files", "logs"]) $(`ip-pane-${p}`).classList.toggle("hidden", p !== pane);
  if (isContent) { $("ip-upload").classList.toggle("hidden", name === "datapacks"); renderContent(); ipLoadContent(); }
  if (name === "settings") loadInstanceSettings();
  if (name === "worlds") ipLoadWorlds();
  if (name === "shots") ipLoadShots();
  if (name === "files") ipLoadFiles();
  if (name === "logs") { ipLoadLogs(); ip.logTimer = setInterval(() => { if (state.running) ipLoadLogs(); }, 2000); }
}

document.querySelectorAll(".ip-tab").forEach((b) => b.addEventListener("click", () => ipTab(b.dataset.ip)));
$("ip-back").addEventListener("click", leaveInstancePage);
$("ip-gear").addEventListener("click", () => ipInst() && openModal(ipInst()));
$("ip-play").addEventListener("click", () => { selectInstance(ip.id); $("ip-error").textContent = ""; $("launch").click(); });
// progress mirrored from the launch events
listen("launch-progress", ({ payload: p }) => {
  if (p.stage === "running") return $("ip-progress").classList.add("hidden");
  $("ip-progress").classList.remove("hidden");
  const bar = $("ip-bar");
  if (p.total > 0) {
    bar.classList.remove("indeterminate");
    bar.style.width = `${Math.round((p.done / p.total) * 100)}%`;
    $("ip-progress-text").textContent = `${p.message} (${p.done}/${p.total})`;
  } else {
    bar.classList.add("indeterminate");
    bar.style.width = "";
    $("ip-progress-text").textContent = p.message;
  }
});

// content tab
const KIND_TITLES = { mods: "Mods", resourcepacks: "Resource packs", shaderpacks: "Shader packs", datapacks: "Data packs" };

const CONTENT_DIR = (kind, world) => (kind === "datapacks" ? `saves/${world}/datapacks` : kind);
const shortDate = (d) => (d ? d.slice(0, 10) : "");

async function ipLoadContent() {
  const id = ip.id;
  let sum;
  try { sum = await invoke("content_list", { instanceId: id }); } catch (e) { $("content-status").textContent = String(e); return; }
  if (id !== ip.id) return;
  ip.sum = sum;
  renderContent();
  if (!ip.updates) checkUpdates(id);
}

async function checkUpdates(id) {
  ip.updates = {};
  for (const kind of Object.keys(KIND_TITLES)) {
    let ups = [];
    try { ups = await invoke("mods_updates", { instanceId: id, kind }); } catch {}
    if (id !== ip.id) return;
    for (const u of ups) ip.updates[`${kind}|${u.world ?? ""}|${u.file_name}`] = u;
    if (ups.length) renderContent();
  }
}

function renderContent() {
  const sum = ip.sum;
  const id = ip.id;
  if (!sum) return;
  const pending = Object.keys(ip.updates ?? {}).length;
  $("ip-updateall").classList.toggle("hidden", !pending);
  $("ip-updateall").textContent = `Update all (${pending})`;
  const kind = ip.kind;
  const count = sum[kind].length;
  $("content-title").textContent = KIND_TITLES[kind];
  $("content-counts").textContent = `${count} ${NOUN[kind][count === 1 ? 0 : 1]} installed`;
  $("content-empty").classList.toggle("hidden", count > 0);
  $("content-empty").querySelector("h3").textContent = `No ${NOUN[kind][1]} installed`;
  $("content-empty").querySelector("p").textContent = "Click Add content to find some.";

  const list = $("content-list");
  list.innerHTML = "";
  const fail = (e) => { $("content-status").textContent = String(e); };
  const reload = () => { ip.sum = null; return ipLoadContent(); };
  const actBtn = (icon, title, cls = "") => {
    const b = document.createElement("button");
    b.className = `icon-act ${cls}`;
    b.title = title;
    b.innerHTML = icon;
    return b;
  };

  const addSection = (kind, items) => {
    for (const m of items) {
      const world = m.world ?? null;
      const args = { instanceId: id, kind, world, fileName: m.file_name };
      const upd = !m.frozen ? ip.updates?.[`${kind}|${m.world ?? ""}|${m.file_name}`] : null;
      const tracked = m.source !== "local";

      const acts = document.createElement("div");
      acts.className = "row-actions";

      if (tracked) {
        const swap = actBtn(m.frozen ? ICON_LOCK : upd ? ICON_UPDATE : ICON_SWAP,
          m.frozen ? "Version frozen. Click to change version" : upd ? `Update available: ${upd.number}` : "Change version", upd ? "upd" : "");
        swap.addEventListener("click", async (e) => {
          e.stopPropagation();
          if (popAnchor === swap) return closePop();
          popMenu(swap, [{ items: [{ label: "Loading versions…", disabled: true }] }], () => {}, { right: true });
          let vs = [];
          try { vs = await invoke("mods_versions", { instanceId: id, kind, source: m.source, projectId: m.project_id }); }
          catch (err) { closePop(); return fail(err); }
          closePop();
          if (!vs.length) return fail("No other versions for this Minecraft version.");
          popMenu(swap, [{ title: "Change version", items: vs.map((v) => ({
            v, on: v.id === m.file_id, label: `${v.number}${v.kind !== "release" ? ` (${v.kind})` : ""}  ·  ${shortDate(v.date)}`,
          })) }], async (it) => {
            if (it.v.id === m.file_id) return;
            $("content-status").textContent = `Installing ${it.v.number}…`;
            try { await invoke("mods_set_version", { instanceId: id, kind, world, fileName: m.file_name, versionId: it.v.id }); $("content-status").textContent = ""; ip.updates = null; }
            catch (err) { fail(err); }
            reload();
          }, { right: true });
        });
        acts.appendChild(swap);
      }

      const sw = document.createElement("label");
      sw.className = "switch";
      sw.title = m.disabled ? "Disabled. Click to enable" : "Enabled. Click to disable";
      sw.innerHTML = '<input type="checkbox" /><span></span>';
      const box = sw.querySelector("input");
      box.checked = !m.disabled;
      box.addEventListener("change", async () => {
        try { await invoke("mods_set_enabled", { ...args, enabled: box.checked }); } catch (err) { fail(err); }
        reload();
      });
      acts.appendChild(sw);

      const del = actBtn(ICON_TRASH, "Delete", "danger");
      del.addEventListener("click", async () => {
        if (!(await confirmRemoval(id, kind, m.world ?? null, m))) return;
        try { await invoke("content_remove", args); } catch (err) { fail(err); }
        await offerUnusedCleanup(id, kind);
        ip.updates = null;
        reload();
      });
      acts.appendChild(del);

      const dots = actBtn(ICON_DOTS, "More");
      dots.addEventListener("click", (e) => {
        e.stopPropagation();
        popMenu(dots, [{ items: [
          { k: "show", label: "Show file" },
          { k: "link", label: "Copy link", disabled: !m.url },
          ...(tracked ? [{ k: "freeze", label: m.frozen ? "Unfreeze version" : "Freeze version", on: m.frozen }] : []),
          ...(upd ? [{ k: "update", label: `Update to ${upd.number}` }] : []),
        ] }], async (it) => {
          if (it.k === "show") return invoke("instance_open_folder", { instanceId: id, path: CONTENT_DIR(kind, m.world) }).catch(fail);
          if (it.k === "link") return navigator.clipboard.writeText(m.url).then(() => toast("Link copied")).catch(() => fail("Could not copy the link."));
          if (it.k === "freeze") {
            try { await invoke("mods_set_frozen", { ...args, frozen: !m.frozen }); } catch (err) { fail(err); }
            return reload();
          }
          if (it.k === "update") {
            $("content-status").textContent = `Updating ${m.title}…`;
            try { await invoke("mods_set_version", { instanceId: id, kind, world, fileName: m.file_name, versionId: upd.version_id }); $("content-status").textContent = ""; ip.updates = null; }
            catch (err) { fail(err); }
            reload();
          }
        }, { right: true });
      });
      acts.appendChild(dots);

      const row = modRow(m.icon_url, m.title, m.version, m.world ? `World: ${m.world}` : m.file_name, acts, null);
      row.classList.toggle("off", !!m.disabled);
      const tag = (txt) => { const tg = document.createElement("span"); tg.className = "tag"; tg.textContent = txt; row.querySelector(".t").after(tg); };
      if (m.dependency) tag("dependency");
      if (m.disabled) tag("disabled");
      list.appendChild(row);
    }
  };
  addSection(kind, sum[kind], false);
}

$("ip-browse").addEventListener("click", () => {
  selectInstance(ip.id);
  mods.from = ip.id;
  mods.kind = ip.kind;
  document.querySelectorAll("#mods-kind button").forEach((x) => x.classList.toggle("on", x.dataset.kind === mods.kind));
  mods.hits = [];
  showTab("mods");
});
$("ip-upload").addEventListener("click", () => {
  ip.uploadKind = ip.kind;
  $("ip-file").accept = ip.kind === "mods" ? ".jar" : ".zip";
  $("ip-file").value = "";
  $("ip-file").click();
});

$("ip-file").addEventListener("change", async () => {
  const files = [...$("ip-file").files];
  $("content-status").textContent = "";
  for (const f of files) {
    const data = await new Promise((resolve, reject) => {
      const r = new FileReader();
      r.onload = () => resolve(String(r.result).split(",")[1] ?? "");
      r.onerror = () => reject(r.error);
      r.readAsDataURL(f);
    });
    try {
      await invoke("content_add", { instanceId: ip.id, kind: ip.uploadKind, fileName: f.name, data });
    } catch (e) {
      $("content-status").textContent = String(e);
    }
  }
  ipLoadContent();
});

// files tab
async function ipLoadFiles() {
  const id = ip.id;
  const crumbs = $("files-crumbs");
  crumbs.innerHTML = "";
  const parts = ip.path ? ip.path.split("/") : [];
  const mk = (label, path, cur) => {
    const b = document.createElement("button");
    b.textContent = label;
    if (cur) b.className = "cur";
    else b.addEventListener("click", () => { ip.path = path; ipLoadFiles(); });
    return b;
  };
  crumbs.appendChild(mk("game", "", parts.length === 0));
  parts.forEach((p, i) => {
    const sep = document.createElement("span");
    sep.className = "muted";
    sep.textContent = "/";
    crumbs.append(sep, mk(p, parts.slice(0, i + 1).join("/"), i === parts.length - 1));
  });

  const list = $("files-list");
  list.innerHTML = "";
  let rows;
  try { rows = await invoke("files_list", { instanceId: id, path: ip.path }); } catch (e) { list.textContent = String(e); return; }
  if (id !== ip.id) return;
  if (!rows.length) { list.innerHTML = '<div class="file-row"><span class="muted">This folder is empty.</span></div>'; return; }
  for (const f of rows) {
    const row = document.createElement("div");
    row.className = "file-row" + (f.is_dir ? " dir" : "");
    row.innerHTML = (f.is_dir
      ? '<svg viewBox="0 0 24 24"><path d="M5 4h4l3 3h7a2 2 0 0 1 2 2v8a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-11a2 2 0 0 1 2 -2" /></svg>'
      : '<svg viewBox="0 0 24 24"><path d="M14 3v4a1 1 0 0 0 1 1h4" /> <path d="M17 21h-10a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2h7l5 5v11a2 2 0 0 1 -2 2z" /></svg>') +
      '<span class="fname"></span><span class="fmeta"></span><span class="fmeta"></span>';
    const [name, size, when] = row.querySelectorAll("span");
    name.textContent = f.name;
    size.textContent = f.is_dir ? "" : fmtSize(f.size);
    when.textContent = f.modified ? new Date(f.modified * 1000).toLocaleDateString() : "";
    if (f.is_dir) row.addEventListener("click", () => { ip.path = ip.path ? `${ip.path}/${f.name}` : f.name; ipLoadFiles(); });
    list.appendChild(row);
  }
}
$("files-open").addEventListener("click", () => invoke("instance_open_folder", { instanceId: ip.id, path: ip.path }).catch((e) => ($("ip-error").textContent = String(e))));

// logs tab
$("logs-refresh").addEventListener("click", ipLoadLogs);
$("logs-open").addEventListener("click", () => invoke("instance_open_folder", { instanceId: ip.id, path: "logs" }).catch((e) => ($("ip-error").textContent = String(e))));

// =====================================================================================
// formatting
// =====================================================================================
const fmtDuration = (s) => {
  const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60);
  return h ? `${h}h ${m}m` : m ? `${m}m` : `${s}s`;
};
const fmtDate = (sec) => (sec ? new Date(sec * 1000).toLocaleString([], { dateStyle: "medium", timeStyle: "short" }) : "");
const readFileB64 = (file) => new Promise((resolve, reject) => {
  const r = new FileReader();
  r.onload = () => resolve(String(r.result).split(",")[1] ?? "");
  r.onerror = () => reject(r.error);
  r.readAsDataURL(file);
});

// =====================================================================================
// java picker (per instance)
// =====================================================================================
let javaList = null;
async function fillJava(current) {
  if (!javaList) { try { javaList = await invoke("java_detect"); } catch { javaList = []; } }
  const sel = $("inst-java");
  sel.innerHTML = "";
  const add = (v, t) => { const o = document.createElement("option"); o.value = v; o.textContent = t; sel.appendChild(o); };
  add("", "Default (Mojang's bundled Java)");
  for (const j of javaList) add(j.path, `${j.label}  (${j.path})`);
  add("__custom", "Custom path…");
  if (!current) sel.value = "";
  else if (javaList.some((j) => j.path === current)) sel.value = current;
  else { sel.value = "__custom"; $("inst-java-custom").value = current; }
  $("inst-java-custom-row").classList.toggle("hidden", sel.value !== "__custom");
}
const javaChoice = () => ($("inst-java").value === "__custom" ? $("inst-java-custom").value.trim() : $("inst-java").value);
$("inst-java").addEventListener("change", () => $("inst-java-custom-row").classList.toggle("hidden", $("inst-java").value !== "__custom"));

// =====================================================================================
// accounts
// =====================================================================================
async function loadAccounts() {
  try { auth.list = await invoke("auth_accounts"); } catch { auth.list = []; }
  renderAccountRows();
}

function renderAccountRows() {
  $("acct-saved").classList.toggle("hidden", !auth.list.length);
  const rows = $("acct-rows");
  rows.innerHTML = "";
  for (const a of auth.list) {
    const row = document.createElement("div");
    row.className = "acct-row";
    const head = document.createElement("canvas");
    head.className = "head";
    head.width = head.height = 8;
    drawHead(head, a.skin_png);
    const name = document.createElement("div");
    name.className = "acct-name";
    name.textContent = a.name;
    row.append(head, name);
    if (a.active) {
      const tg = document.createElement("span");
      tg.className = "tag";
      tg.textContent = "active";
      row.appendChild(tg);
    } else {
      const sw = document.createElement("button");
      sw.className = "ghost small";
      sw.textContent = "Switch";
      sw.addEventListener("click", () => switchAccount(a.uuid));
      row.appendChild(sw);
    }
    const rm = document.createElement("button");
    rm.className = "icon-act danger";
    rm.title = "Forget this account";
    rm.innerHTML = ICON_TRASH;
    rm.addEventListener("click", async () => {
      const r = await confirmDialog({ title: `Forget ${a.name}?`, body: "You will have to log in with Microsoft again to use this account.", ok: "Forget account", danger: true });
      if (!r.ok) return;
      try { await invoke("auth_remove", { uuid: a.uuid }); } catch (e) { showError(String(e)); }
      if (a.active) setAccount(null); else loadAccounts();
    });
    row.appendChild(rm);
    rows.appendChild(row);
  }
}

async function switchAccount(uuid) {
  showError("");
  try { setAccount(await invoke("auth_switch", { uuid })); } catch (e) { showError(String(e)); }
}

$("acct-add").addEventListener("click", () => { auth.adding = true; refreshUser(); });
$("acct-offline-btn").addEventListener("click", async () => {
  try { await invoke("auth_go_offline"); } catch (e) { showError(String(e)); }
  setAccount(null);
});

$("account-chip").addEventListener("click", async () => {
  if (!auth.account && !auth.list.length) {
    if (!(await invoke("auth_has_client_id").catch(() => false))) { auth.adding = true; refreshUser(); showTab("settings"); return; }
    if (await startBrowserLogin()) toast("Finish signing in in your browser", "ok", 6000);
    return;
  }
  const items = auth.list.map((a) => ({ k: "acct", uuid: a.uuid, label: a.name, on: a.active }));
  popMenu($("account-chip"), [
    ...(items.length ? [{ title: "Accounts", items }] : []),
    { items: [
      { k: "manage", label: "Manage accounts" },
      { k: "add", label: "Add account" },
      ...(auth.account ? [{ k: "offline", label: "Play offline" }] : []),
    ] },
  ], async (it) => {
    if (it.k === "acct") { if (!auth.account || auth.account.uuid !== it.uuid) switchAccount(it.uuid); return; }
    if (it.k === "offline") { try { await invoke("auth_go_offline"); } catch {} return setAccount(null); }
    if (it.k === "add") { auth.adding = true; refreshUser(); showTab("settings"); startBrowserLogin(); return; }
    refreshUser();
    showTab("settings");
  }, { right: true });
});

loadAccounts();

// =====================================================================================
// skin changer
// =====================================================================================
function drawSkin(canvas, b64, variant) {
  const ctx = canvas.getContext("2d");
  ctx.clearRect(0, 0, 16, 32);
  if (!b64) return;
  const img = new Image();
  img.onload = () => {
    ctx.imageSmoothingEnabled = false;
    const modern = img.height >= 64;
    const slim = variant === "slim";
    const aw = slim ? 3 : 4;
    const d = (sx, sy, w, h, dx, dy) => ctx.drawImage(img, sx, sy, w, h, dx, dy, w, h);
    d(8, 8, 8, 8, 4, 0); // head
    d(40, 8, 8, 8, 4, 0); // hat
    d(20, 20, 8, 12, 4, 8); // body
    d(44, 20, aw, 12, 4 - aw, 8); // right arm (viewer's left)
    if (modern) { d(36, 52, aw, 12, 12, 8); d(20, 52, 4, 12, 8, 20); } else { d(44, 20, aw, 12, 12, 8); d(4, 20, 4, 12, 8, 20); }
    d(4, 20, 4, 12, 4, 20); // right leg
  };
  img.src = `data:image/png;base64,${b64}`;
}

function skinsEnter() {
  const acc = auth.account;
  $("skin-login").classList.toggle("hidden", !!acc);
  $("skin-main").classList.toggle("hidden", !acc);
  if (!acc) return;
  drawSkin($("skin-canvas"), acc.skin_png, acc.variant);
  $("skin-name").textContent = acc.name;
  $("skin-variant").value = acc.variant === "slim" ? "slim" : "classic";
}

async function skinAction(fn) {
  $("skin-status").textContent = "Working…";
  try { setAccount(await fn()); $("skin-status").textContent = ""; toast("Skin updated"); skinsEnter(); }
  catch (e) { $("skin-status").textContent = String(e); }
}
$("skin-upload").addEventListener("click", () => { $("skin-file").value = ""; $("skin-file").click(); });
$("skin-file").addEventListener("change", async () => {
  const f = $("skin-file").files[0];
  if (!f) return;
  const png = await readFileB64(f);
  skinAction(() => invoke("skin_upload", { png, variant: $("skin-variant").value }));
});
$("skin-copy").addEventListener("click", () => skinAction(() => invoke("skin_copy", { name: $("skin-copy-name").value })));
$("skin-reset").addEventListener("click", () => skinAction(() => invoke("skin_reset")));

// =====================================================================================
// instance management
// =====================================================================================
$("modal-folder").addEventListener("click", () => {
  if (inst.editing) invoke("instance_open_folder", { instanceId: inst.editing.id, path: "" }).catch((e) => ($("modal-error").textContent = String(e)));
});
$("modal-dup").addEventListener("click", async () => {
  const i = inst.editing;
  if (!i) return;
  try {
    const d = await invoke("instances_duplicate", { id: i.id });
    closeModal();
    await loadInstances();
    toast(`Duplicated as ${d.name}`);
    openInstancePage(d.id);
  } catch (e) { $("modal-error").textContent = String(e); }
});
$("modal-export").addEventListener("click", async () => {
  const i = inst.editing;
  if (!i) return;
  $("modal-error").textContent = "Exporting…";
  try {
    const path = await invoke("instances_export", { id: i.id });
    $("modal-error").textContent = "";
    toast(`Exported to ${path}`, "ok", 6000);
  } catch (e) { $("modal-error").textContent = String(e); }
});

$("import-instance").addEventListener("click", openImport);


// content: refresh + update all
$("ip-refresh").addEventListener("click", () => { ip.updates = null; ip.sum = null; $("content-status").textContent = ""; ipLoadContent(); });
$("ip-updateall").addEventListener("click", async () => {
  $("content-status").textContent = "Updating everything…";
  $("ip-updateall").disabled = true;
  try {
    const n = await invoke("mods_update_all", { instanceId: ip.id });
    $("content-status").textContent = "";
    toast(n ? `Updated ${n} ${n === 1 ? "item" : "items"}` : "Everything is up to date", n ? "ok" : "info");
  } catch (e) { $("content-status").textContent = String(e); }
  $("ip-updateall").disabled = false;
  ip.updates = null; ip.sum = null;
  ipLoadContent();
});

// =====================================================================================
// worlds + backups
// =====================================================================================
async function ipLoadWorlds() {
  const id = ip.id;
  let info;
  try { info = await invoke("worlds_info", { instanceId: id }); } catch (e) { $("worlds-status").textContent = String(e); return; }
  if (id !== ip.id) return;
  const list = $("worlds-list");
  list.innerHTML = "";
  $("worlds-status").textContent = info.worlds.length ? "" : "No worlds yet. Create one in the game and it will show up here.";
  const fail = (e) => { $("worlds-status").textContent = String(e); };
  for (const w of info.worlds) {
    const acts = document.createElement("div");
    acts.className = "row-actions";
    const mk = (label, fn, cls = "ghost small") => { const b = document.createElement("button"); b.className = cls; b.textContent = label; b.addEventListener("click", fn); return b; };
    acts.append(
      mk("Back up", async (e) => {
        e.target.disabled = true;
        $("worlds-status").textContent = `Backing up ${w.name}…`;
        try { await invoke("world_backup", { instanceId: id, world: w.name }); } catch (err) { fail(err); }
        ipLoadWorlds();
      }),
      mk("Open", () => invoke("instance_open_folder", { instanceId: id, path: `saves/${w.name}` }).catch(fail)),
    );
    const del = document.createElement("button");
    del.className = "icon-act danger";
    del.title = "Delete world";
    del.innerHTML = ICON_TRASH;
    del.addEventListener("click", async () => {
      const r = await confirmDialog({
        title: `Delete the world "${w.name}"?`,
        body: "This deletes the world and everything in it for good. It does not go to the trash.",
        list: [`${fmtSize(w.size)} of data`, `Last played ${fmtDate(w.modified)}`],
        ok: "Delete world",
        danger: true,
        option: { label: "Make a backup first", checked: true },
      });
      if (!r.ok) return;
      if (r.option) { try { await invoke("world_backup", { instanceId: id, world: w.name }); } catch (err) { return fail(err); } }
      try { await invoke("world_delete", { instanceId: id, world: w.name }); } catch (err) { fail(err); }
      ipLoadWorlds();
    });
    acts.appendChild(del);
    list.appendChild(modRow(null, w.name, "", `${fmtSize(w.size)} · ${fmtDate(w.modified)}`, acts, null));
  }
  $("backups-title").classList.toggle("hidden", !info.backups.length);
  const bl = $("backups-list");
  bl.innerHTML = "";
  for (const b of info.backups) {
    const acts = document.createElement("div");
    acts.className = "row-actions";
    const restore = document.createElement("button");
    restore.className = "ghost small";
    restore.textContent = "Restore";
    restore.title = "Restores as a new world; your current world is not touched";
    restore.addEventListener("click", async () => {
      try { const n = await invoke("backup_restore", { instanceId: id, file: b.file }); $("worlds-status").textContent = ""; toast(`Restored as "${n}"`); } catch (err) { fail(err); }
      ipLoadWorlds();
    });
    const del = document.createElement("button");
    del.className = "icon-act danger";
    del.title = "Delete backup";
    del.innerHTML = ICON_TRASH;
    del.addEventListener("click", async () => { try { await invoke("backup_delete", { instanceId: id, file: b.file }); } catch (err) { fail(err); } ipLoadWorlds(); });
    acts.append(restore, del);
    bl.appendChild(modRow(null, b.world, "", `${fmtSize(b.size)} · ${fmtDate(b.modified)}`, acts, null));
  }
}

// =====================================================================================
// screenshots
// =====================================================================================
let shotObserver = null;
async function ipLoadShots() {
  const id = ip.id;
  let shots;
  try { shots = await invoke("screenshots_list", { instanceId: id }); } catch (e) { $("shots-status").textContent = String(e); return; }
  if (id !== ip.id) return;
  $("shots-status").textContent = shots.length ? "" : "No screenshots yet. Press F2 in the game to take one.";
  const grid = $("shots-grid");
  grid.innerHTML = "";
  shotObserver?.disconnect();
  shotObserver = new IntersectionObserver((entries) => {
    for (const en of entries) {
      if (!en.isIntersecting) continue;
      const img = en.target;
      shotObserver.unobserve(img);
      invoke("screenshot_data", { instanceId: id, name: img.dataset.name }).then((url) => { img.src = url; }).catch(() => { img.alt = "Could not load"; });
    }
  }, { rootMargin: "200px" });
  for (const s of shots) {
    const tile = document.createElement("div");
    tile.className = "shot";
    const img = document.createElement("img");
    img.dataset.name = s.name;
    img.alt = "";
    img.title = `${s.name}\n${fmtDate(s.modified)}`;
    img.addEventListener("click", () => invoke("screenshot_open", { instanceId: id, name: s.name }).catch((e) => ($("shots-status").textContent = String(e))));
    const del = document.createElement("button");
    del.className = "icon-act danger shot-del";
    del.title = "Delete screenshot";
    del.innerHTML = ICON_TRASH;
    del.addEventListener("click", async () => { try { await invoke("screenshot_delete", { instanceId: id, name: s.name }); } catch (e) { $("shots-status").textContent = String(e); } ipLoadShots(); });
    tile.append(img, del);
    grid.appendChild(tile);
    shotObserver.observe(img);
  }
}

// =====================================================================================
// logs + crash reports
// =====================================================================================
async function ipLoadLogs(keepChoice = true) {
  const id = ip.id;
  let logs = [];
  try { logs = await invoke("logs_list", { instanceId: id }); } catch {}
  if (id !== ip.id) return;
  const sel = $("logs-select");
  const prev = keepChoice ? sel.value : "";
  sel.innerHTML = "";
  for (const l of logs) { const o = document.createElement("option"); o.value = l.path; o.textContent = l.label + (l.crash ? ` (${fmtDate(l.modified)})` : ""); sel.appendChild(o); }
  if (logs.some((l) => l.path === prev)) sel.value = prev;
  const el = $("ip-log");
  if (!logs.length) { el.textContent = "No log yet. Launch the game to create one."; return; }
  let text = "";
  try { text = await invoke("log_read", { instanceId: id, path: sel.value }); } catch (e) { text = String(e); }
  if (id !== ip.id) return;
  const stick = el.scrollTop + el.clientHeight >= el.scrollHeight - 12;
  el.textContent = text;
  if (stick) el.scrollTop = el.scrollHeight;
}
$("logs-select").addEventListener("change", () => { ipLoadLogs(true).then(() => { $("ip-log").scrollTop = 0; }); });
$("logs-share").addEventListener("click", async () => {
  const path = $("logs-select").value;
  if (!path) return;
  const share = await confirmDialog({ title: "Upload this log?", body: "It is sent to mclo.gs, a public paste site for Minecraft logs. Anyone with the link can read it, and logs can contain your username and file paths.", ok: "Upload" });
  if (!share.ok) return;
  $("logs-status").textContent = "Uploading…";
  try {
    const url = await invoke("log_share", { instanceId: ip.id, path });
    navigator.clipboard?.writeText(url).catch(() => {});
    $("logs-status").innerHTML = "";
    const a = document.createElement("a");
    a.href = "#"; a.dataset.url = url; a.textContent = url;
    $("logs-status").append("Link copied: ", a);
  } catch (e) { $("logs-status").textContent = String(e); }
});

// =====================================================================================
// launcher updates, settings extras
// =====================================================================================
async function checkLauncherUpdate(manual) {
  try {
    const rel = await invoke("launcher_update");
    if (rel) {
      $("update-text").textContent = `Solar Client ${rel.version} is available (you have ${rel.current}).`;
      $("update-link").dataset.url = rel.url;
      $("update-now").classList.toggle("hidden", !rel.can_install);
      $("update-banner").classList.remove("hidden");
      if (manual) $("s-status").textContent = `Version ${rel.version} is available.`;
    } else if (manual) { $("s-status").textContent = "You are up to date."; }
  } catch (e) { if (manual) $("s-status").textContent = String(e); }
}
$("update-dismiss").addEventListener("click", () => $("update-banner").classList.add("hidden"));
$("update-now").addEventListener("click", async () => {
  if (state.running) {
    const r = await confirmDialog({ title: "Update while the game is running?", body: "Solar Client will close and restart. The game keeps running, but you won't see its progress or log until the launcher is back.", ok: "Update now" });
    if (!r.ok) return;
  }
  $("update-now").disabled = true;
  $("update-now").textContent = "Downloading…";
  try {
    await invoke("launcher_install_update");
    $("update-text").textContent = "Installing the update. Solar Client will restart.";
  } catch (e) {
    $("update-now").disabled = false;
    $("update-now").textContent = "Update now";
    toast(String(e), "error", 6000);
  }
});
$("s-check-now").addEventListener("click", () => checkLauncherUpdate(true));
invoke("app_version").then((v) => ($("s-version").textContent = `v${v}`)).catch(() => {});
invoke("discord_available").then((ok) => {
  if (ok) return;
  $("s-discord").disabled = true;
  $("s-discord-note").textContent = "(this build has no Discord app ID)";
}).catch(() => {});
invoke("settings_get").then((s) => { if (s.check_launcher_updates) checkLauncherUpdate(false); }).catch(() => {});

// ---------- window controls (the native title bar is off) ----------
(() => {
  const win = window.__TAURI__?.window?.getCurrentWindow?.();
  if (!win) return;
  $("win-min").addEventListener("click", () => win.minimize());
  $("win-max").addEventListener("click", () => win.toggleMaximize());
  $("win-close").addEventListener("click", () => win.close());
})();

// =====================================================================================
// confirmation dialog (used for everything that can lose data)
// =====================================================================================
function confirmDialog({ title, body = "", list = [], ok = "Continue", danger = false, option = null }) {
  return new Promise((resolve) => {
    $("confirm-title").textContent = title;
    $("confirm-body").textContent = body;
    $("confirm-body").classList.toggle("hidden", !body);
    const ul = $("confirm-list");
    ul.innerHTML = "";
    for (const line of list) { const li = document.createElement("li"); li.textContent = line; ul.appendChild(li); }
    ul.classList.toggle("hidden", !list.length);
    $("confirm-opt-row").classList.toggle("hidden", !option);
    if (option) { $("confirm-opt-label").textContent = option.label; $("confirm-opt").checked = !!option.checked; }
    const okBtn = $("confirm-ok");
    okBtn.textContent = ok;
    okBtn.classList.toggle("danger-btn", !!danger);
    $("confirm").classList.remove("hidden");
    okBtn.focus();
    const done = (value) => {
      $("confirm").classList.add("hidden");
      okBtn.removeEventListener("click", onOk);
      $("confirm-cancel").removeEventListener("click", onCancel);
      document.removeEventListener("keydown", onKey, true);
      resolve({ ok: value, option: $("confirm-opt").checked });
    };
    const onOk = () => done(true);
    const onCancel = () => done(false);
    const onKey = (e) => { if (e.key === "Escape") { e.stopPropagation(); done(false); } };
    okBtn.addEventListener("click", onOk);
    $("confirm-cancel").addEventListener("click", onCancel);
    document.addEventListener("keydown", onKey, true);
  });
}

/** Warns before deleting something other installed items still need. */
async function confirmRemoval(id, kind, world, m) {
  let deps = [];
  try { deps = await invoke("mods_dependents", { instanceId: id, kind, world: world ?? null, fileName: m.file_name }); } catch {}
  if (!deps.length) return true;
  const r = await confirmDialog({
    title: `${m.title} is needed by other mods`,
    body: "These installed items depend on it and may stop working or fail to start:",
    list: deps, ok: "Delete anyway", danger: true,
  });
  return r.ok;
}

/** After deleting something: offer to remove libraries that nothing needs any more. */
async function offerUnusedCleanup(id, kind) {
  let unused = [];
  try { unused = await invoke("mods_unused", { instanceId: id, kind }); } catch {}
  if (!unused.length) return;
  const r = await confirmDialog({
    title: "Remove unused libraries?",
    body: "These were installed only for something you removed:",
    list: unused.map((u) => u.title), ok: "Remove them",
  });
  if (!r.ok) return;
  for (const u of unused) { try { await invoke("content_remove", { instanceId: id, kind, world: u.world ?? null, fileName: u.file_name }); } catch {} }
}

// =====================================================================================
// trash (recently deleted instances)
// =====================================================================================
async function loadTrash() {
  let items = [];
  try { items = await invoke("trash_list"); } catch {}
  $("trash-card").classList.toggle("hidden", !items.length);
  const box = $("trash-rows");
  box.innerHTML = "";
  for (const t of items) {
    const row = document.createElement("div");
    row.className = "acct-row";
    const name = document.createElement("div");
    name.className = "acct-name";
    name.textContent = t.name;
    const meta = document.createElement("span");
    meta.className = "muted";
    meta.textContent = `${t.version_id} · deleted ${fmtDate(t.deleted)}`;
    const restore = document.createElement("button");
    restore.className = "ghost small";
    restore.textContent = "Restore";
    restore.addEventListener("click", async () => {
      try { await invoke("trash_restore", { entry: t.entry }); await loadInstances(); } catch (e) { $("s-status").textContent = String(e); }
      loadTrash();
    });
    const del = document.createElement("button");
    del.className = "icon-act danger";
    del.title = "Delete forever";
    del.innerHTML = ICON_TRASH;
    del.addEventListener("click", async () => {
      const r = await confirmDialog({ title: `Delete "${t.name}" forever?`, body: "This cannot be undone.", ok: "Delete forever", danger: true });
      if (!r.ok) return;
      try { await invoke("trash_purge", { entry: t.entry }); } catch (e) { $("s-status").textContent = String(e); }
      loadTrash();
    });
    row.append(name, meta, restore, del);
    box.appendChild(row);
  }
}

// =====================================================================================
// importing from other launchers and modpack files
// =====================================================================================
let importList = [];
const importKey = (f) => (f.launcher === "Minecraft Launcher" ? `${f.path}|${f.name}` : f.path);

async function openImport() {
  $("import-modal").classList.remove("hidden");
  $("import-list").innerHTML = "";
  $("import-all").classList.add("hidden");
  $("import-status").textContent = "Looking for other launchers…";
  try { importList = await invoke("import_detect"); } catch { importList = []; }
  renderImportList();
  $("import-status").textContent = importList.length ? "" : "No other launchers found. You can still import a modpack or a Solar Client export from a file.";
}

function renderImportList() {
  const box = $("import-list");
  box.innerHTML = "";
  $("import-all").classList.toggle("hidden", importList.length < 2);
  let last = "";
  for (const f of importList) {
    if (f.launcher !== last) {
      last = f.launcher;
      const t = document.createElement("div");
      t.className = "sect-title";
      t.textContent = f.launcher;
      box.appendChild(t);
    }
    const side = document.createElement("div");
    side.className = "row-actions";
    const btn = document.createElement("button");
    btn.className = "primary-sm small";
    btn.textContent = "Import";
    btn.addEventListener("click", () => importOne(f, btn));
    side.appendChild(btn);
    f.btn = btn;
    const row = modRow(null, f.name, "", `${f.mc_version} · ${LOADER_NAMES[f.loader] ?? f.loader}${f.note ? ` · ${f.note}` : ""}`, side, null);
    box.appendChild(row);
  }
}

async function importOne(f, btn) {
  btn.disabled = true;
  btn.textContent = "Importing…";
  $("import-status").textContent = `Importing ${f.name}…`;
  try {
    await invoke("import_foreign", { path: importKey(f) });
    btn.textContent = "Imported";
    f.done = true;
    $("import-status").textContent = "";
    toast(`Imported ${f.name}`);
    await loadInstances();
  } catch (e) {
    btn.disabled = false;
    btn.textContent = "Retry";
    $("import-status").textContent = String(e);
    return false;
  }
  return true;
}

$("import-all").addEventListener("click", async () => {
  for (const f of importList) { if (!f.done && f.btn) { if (!(await importOne(f, f.btn))) break; } }
});
$("import-close").addEventListener("click", () => $("import-modal").classList.add("hidden"));
$("import-modal").addEventListener("click", (e) => { if (e.target === $("import-modal")) $("import-modal").classList.add("hidden"); });
$("import-file-btn").addEventListener("click", () => { $("import-file").value = ""; $("import-file").click(); });
$("import-file").addEventListener("change", async () => {
  const f = $("import-file").files[0];
  if (!f) return;
  if (f.size > 800 * 1024 * 1024) { $("import-status").textContent = "That file is too large to import here."; return; }
  $("import-status").textContent = "Importing…";
  try {
    const i = await invoke("instances_import", { data: await readFileB64(f) });
    $("import-modal").classList.add("hidden");
    await loadInstances();
    openInstancePage(i.id);
  } catch (e) { $("import-status").textContent = String(e); }
});
listen("import-progress", ({ payload }) => {
  if (!$("import-modal").classList.contains("hidden")) $("import-status").textContent = String(payload);
  const wz = $("welcome-progress");
  if (wz) wz.textContent = String(payload);
});

// =====================================================================================
// per-instance settings
// =====================================================================================
const triToSel = (v) => (v === true ? "yes" : v === false ? "no" : "");
const selToTri = (s) => (s === "yes" ? true : s === "no" ? false : null);

function loadInstanceSettings() {
  const i = ipInst();
  if (!i) return;
  const s = i.settings ?? {};
  $("is-fullscreen").value = triToSel(s.fullscreen);
  $("is-optimized").value = triToSel(s.optimized_jvm);
  $("is-width").value = s.width ?? "";
  $("is-height").value = s.height ?? "";
  $("is-jvm").value = s.jvm_args ?? "";
  $("is-game").value = s.game_args ?? "";
  $("is-pre").value = s.pre_launch ?? "";
  $("is-post").value = s.post_exit ?? "";
  $("is-status").textContent = "";
}

$("is-save").addEventListener("click", async () => {
  const i = ipInst();
  if (!i) return;
  const text = (id) => $(id).value.trim() || null;
  const num = (id) => Number($(id).value) || null;
  const settingsObj = {
    fullscreen: selToTri($("is-fullscreen").value),
    optimized_jvm: selToTri($("is-optimized").value),
    width: num("is-width"),
    height: num("is-height"),
    jvm_args: text("is-jvm"),
    game_args: text("is-game"),
    pre_launch: text("is-pre"),
    post_exit: text("is-post"),
  };
  if (settingsObj.pre_launch && settingsObj.pre_launch !== (i.settings?.pre_launch ?? null)) {
    const r = await confirmDialog({ title: "Run this command before every launch?", body: settingsObj.pre_launch, ok: "Use this command", danger: true });
    if (!r.ok) return;
  }
  if (settingsObj.post_exit && settingsObj.post_exit !== (i.settings?.post_exit ?? null)) {
    const r = await confirmDialog({ title: "Run this command after the game closes?", body: settingsObj.post_exit, ok: "Use this command", danger: true });
    if (!r.ok) return;
  }
  try {
    await invoke("instances_set_settings", { id: i.id, settings: settingsObj });
    $("is-status").textContent = "";
    toast("Instance settings saved");
    await loadInstances();
  } catch (e) { $("is-status").textContent = String(e); }
});

// =====================================================================================
// first-run setup
// =====================================================================================
const wz = { step: 0, mode: "", pendingLogin: false };
const WZ_STEPS = ["Welcome", "Account", "Performance", "Import", "Instance", "Done"];

async function finishWelcome() {
  $("welcome").classList.add("hidden");
  try { settings = await invoke("settings_set", { settings: { ...settings, first_run_done: true } }); } catch {}
  loadInstances();
}

function openWelcome() {
  wz.step = 0;
  wz.mode = "";
  $("welcome").classList.remove("hidden");
  renderWelcome();
}

function wzNav(back, next, nextLabel = "Continue") {
  return `<div class="welcome-nav">${back ? '<button id="wz-back" class="ghost">Back</button>' : "<span></span>"}<button id="wz-skip" class="link">Skip setup</button><button id="wz-next" class="primary-sm">${nextLabel}</button></div>`;
}

async function renderWelcome() {
  $("welcome-dots").innerHTML = WZ_STEPS.map((s, i) => `<span class="dot${i === wz.step ? " on" : i < wz.step ? " done" : ""}"></span>`).join("");
  const body = $("welcome-body");
  const go = (n) => { wz.step = n; renderWelcome(); };
  const wire = (backTo, nextFn) => {
    $("wz-back")?.addEventListener("click", () => go(backTo));
    $("wz-skip")?.addEventListener("click", finishWelcome);
    $("wz-next")?.addEventListener("click", nextFn);
  };

  if (wz.step === 0) {
    body.innerHTML = `<img class="welcome-logo" src="logo.svg" alt="" /><h2>Welcome to Solar Client</h2>
      <p class="muted">A quick setup gets you playing in a minute: your account, memory, and your first instance. You can change everything later in Settings.</p>
      <div class="welcome-nav"><span></span><button id="wz-skip" class="link">Skip setup</button><button id="wz-next" class="primary-sm">Get started</button></div>`;
    wire(0, () => go(1));
  } else if (wz.step === 1) {
    const logged = auth.account;
    body.innerHTML = `<h2>Who's playing?</h2>
      <p class="muted">Log in to play online with your own skin, or play offline with a name of your choice.</p>
      <div id="wz-account"></div>
      ${wzNav(true, true)}`;
    const box = $("wz-account");
    const drawChoices = () => {
      if (auth.account) { box.innerHTML = `<div class="card wz-ok">Logged in as <b></b></div>`; box.querySelector("b").textContent = auth.account.name; return; }
      box.innerHTML = `<div class="btn-row"><button id="wz-login" class="primary-sm">Log in with Microsoft</button><button id="wz-code" class="ghost">Use a code</button><button id="wz-offline" class="ghost">Play offline</button></div>
        <div id="wz-login-info" class="muted"></div>
        <div id="wz-offline-box" class="${wz.mode === "offline" ? "" : "hidden"}"><label class="field">Offline name<input id="wz-name" type="text" maxlength="16" spellcheck="false" /></label><p class="muted">Works for singleplayer and offline-mode servers.</p></div>`;
      $("wz-name") && ($("wz-name").value = $("username").value || "Player");
      $("wz-offline").addEventListener("click", () => { wz.mode = "offline"; $("wz-offline-box").classList.remove("hidden"); $("wz-name").value = $("username").value || "Player"; $("wz-name").focus(); });
      $("wz-login").addEventListener("click", async () => {
        $("wz-login-info").textContent = "Opening your browser… finish signing in there.";
        try {
          const url = await invoke("auth_begin_browser");
          invoke("open_url", { url }).catch(() => {});
        } catch (e) { $("wz-login-info").textContent = String(e); }
      });
      $("wz-code").addEventListener("click", async () => {
        $("wz-login-info").textContent = "Contacting Microsoft…";
        try {
          const dc = await invoke("auth_begin");
          $("wz-login-info").innerHTML = "";
          const p = document.createElement("div");
          p.append("Open ");
          const a = document.createElement("a"); a.href = "#"; a.dataset.url = dc.verification_uri; a.textContent = dc.verification_uri;
          p.append(a, " and enter this code:");
          const code = document.createElement("div"); code.className = "user-code"; code.textContent = dc.user_code;
          $("wz-login-info").append(p, code);
          invoke("open_url", { url: dc.verification_uri }).catch(() => {});
        } catch (e) { $("wz-login-info").textContent = String(e); }
      });
    };
    drawChoices();
    const onAcct = () => { if (wz.step === 1) drawChoices(); };
    window.addEventListener("solar-account", onAcct, { once: true });
    wire(0, () => {
      if (!auth.account && wz.mode === "offline") {
        const n = $("wz-name").value.trim();
        if (!/^[A-Za-z0-9_]{3,16}$/.test(n)) { $("wz-login-info").textContent = "Names are 3-16 letters, digits or underscores."; return; }
        $("username").value = n; save("username", n); refreshUser();
      }
      go(2);
    });
    void logged;
  } else if (wz.step === 2) {
    const rec = sys ? gb(sys.recommended_mb) : "an automatic amount";
    body.innerHTML = `<h2>Memory</h2>
      <p class="muted">${sys ? `This computer has ${gb(sys.total_mb)} of RAM.` : ""} Automatic picks what is best for the game and leaves the rest for your system.</p>
      <label class="radio"><input type="radio" name="wz-mem" id="wz-mem-auto" ${settings?.memory_auto !== false ? "checked" : ""} /> Automatic <span class="muted">(${rec}, recommended)</span></label>
      <label class="radio"><input type="radio" name="wz-mem" id="wz-mem-manual" ${settings?.memory_auto === false ? "checked" : ""} /> Choose myself
        <select id="wz-mem-gb">${[2, 3, 4, 6, 8, 12, 16].filter((g) => !sys || g * 1024 <= sys.total_mb).map((g) => `<option value="${g * 1024}">${g} GB</option>`).join("")}</select></label>
      ${wzNav(true, true)}`;
    if (settings?.memory_mb) $("wz-mem-gb").value = String(settings.memory_mb);
    wire(1, async () => {
      const auto = $("wz-mem-auto").checked;
      try { settings = await invoke("settings_set", { settings: { ...settings, memory_auto: auto, memory_mb: Number($("wz-mem-gb").value) || settings.memory_mb } }); } catch {}
      go(3);
    });
  } else if (wz.step === 3) {
    body.innerHTML = `<h2>Bring your instances</h2><p class="muted" id="wz-import-text">Looking for other launchers…</p><div id="wz-import-list" class="import-list"></div><p id="welcome-progress" class="muted"></p>
      <div class="btn-row"><button id="wz-import-all" class="primary-sm hidden">Import all</button></div>${wzNav(true, true)}`;
    wire(2, () => go(4));
    let found = [];
    try { found = await invoke("import_detect"); } catch {}
    if (wz.step !== 3) return;
    $("wz-import-text").textContent = found.length ? "These were found on this computer. They are copied, never changed." : "No other launchers found. You can import later from the Launchpad.";
    const box = $("wz-import-list");
    for (const f of found.slice(0, 12)) {
      const side = document.createElement("div");
      const row = modRow(null, f.name, "", `${f.launcher} · ${f.mc_version} · ${LOADER_NAMES[f.loader] ?? f.loader}`, side, null);
      f.row = side;
      box.appendChild(row);
    }
    if (found.length) {
      $("wz-import-all").classList.remove("hidden");
      $("wz-import-all").addEventListener("click", async () => {
        $("wz-import-all").disabled = true;
        for (const f of found) {
          if (f.row) f.row.textContent = "Importing…";
          try { await invoke("import_foreign", { path: importKey(f) }); if (f.row) f.row.textContent = "Imported"; }
          catch (e) { if (f.row) f.row.textContent = "Failed"; $("welcome-progress").textContent = String(e); }
        }
        await loadInstances();
        $("welcome-progress").textContent = "";
      });
    }
  } else if (wz.step === 4) {
    const releases = (state.manifest?.versions ?? []).filter((v) => v.type === "release");
    const def = releases.find((v) => v.id === DEFAULT_VERSION) ?? releases[0];
    body.innerHTML = `<h2>Your first instance</h2>
      <p class="muted">${inst.list.length ? "You already have instances, so this is optional." : "An instance is a separate copy of the game with its own version, mods and worlds."}</p>
      <label class="field">Name<input id="wz-iname" type="text" maxlength="32" value="My Instance" /></label>
      <div class="two"><label class="field">Version<select id="wz-iver">${releases.map((v) => `<option value="${v.id}">${v.id}</option>`).join("")}</select></label>
      <label class="field">Mod loader<select id="wz-iloader"><option value="fabric">Fabric (recommended)</option><option value="quilt">Quilt</option><option value="neoforge">NeoForge</option><option value="forge">Forge</option><option value="vanilla">Vanilla</option></select></label></div>
      <label class="chip" id="wz-idef-row"><input id="wz-idef" type="checkbox" checked /> Install recommended performance mods</label>
      <p id="welcome-progress" class="muted"></p>
      ${wzNav(true, true, inst.list.length ? "Continue" : "Create instance")}`;
    if (def) $("wz-iver").value = def.id;
    $("wz-iloader").addEventListener("change", () => $("wz-idef-row").classList.toggle("hidden", $("wz-iloader").value !== "fabric"));
    wire(3, async () => {
      const v = state.manifest?.versions.find((x) => x.id === $("wz-iver").value);
      if (!v || !$("wz-iname").value.trim()) { if (inst.list.length) return go(5); $("welcome-progress").textContent = "Give it a name and pick a version."; return; }
      $("wz-next").disabled = true;
      try {
        $("welcome-progress").textContent = "Creating…";
        const created = await invoke("instances_create", { name: $("wz-iname").value, versionId: v.id, versionUrl: v.url, loader: $("wz-iloader").value, memoryMb: null });
        if ($("wz-iloader").value === "fabric" && $("wz-idef").checked) {
          $("welcome-progress").textContent = "Installing performance mods…";
          await invoke("defaults_install", { instanceId: created.id });
        }
        inst.selected = created.id;
        save("instance", created.id);
        await loadInstances();
        go(5);
      } catch (e) { $("welcome-progress").textContent = String(e); $("wz-next").disabled = false; }
    });
  } else {
    body.innerHTML = `<img class="welcome-logo" src="logo.svg" alt="" /><h2>You're all set</h2>
      <p class="muted">Press LAUNCH GAME on the Launchpad to play. Settings has more options, and you can run this setup again from there.</p>
      <div class="welcome-nav"><span></span><span></span><button id="wz-next" class="primary-sm">Start playing</button></div>`;
    wire(4, finishWelcome);
  }
}
$("s-rerun-setup").addEventListener("click", () => { showTab("play"); openWelcome(); });

// =====================================================================================
// tray + window edges
// =====================================================================================
listen("tray-launch", () => { if (!state.running && !$("launch").disabled) $("launch").click(); });
invoke("tray_available").then((ok) => {
  if (ok) return;
  $("s-tray").disabled = true;
  $("s-tray-note").textContent = "(needs libayatana-appindicator installed)";
}).catch(() => {});

(() => {
  const win = window.__TAURI__?.window?.getCurrentWindow?.();
  if (!win) return;
  document.querySelectorAll(".rh").forEach((h) =>
    h.addEventListener("mousedown", (e) => { if (e.button === 0) { e.preventDefault(); win.startResizeDragging(h.dataset.dir).catch(() => {}); } })
  );
})();

// =====================================================================================
// polish: tab indicator, library view, toasts, command palette, settings nav
// =====================================================================================
function moveTabIndicator() {
  const on = document.querySelector(".ip-tab.on");
  const ind = $("ip-indicator");
  if (!on || !ind || !on.offsetWidth) return;
  ind.style.left = `${on.offsetLeft}px`;
  ind.style.top = `${on.offsetTop}px`;
  ind.style.width = `${on.offsetWidth}px`;
  ind.style.height = `${on.offsetHeight}px`;
}
window.addEventListener("resize", () => requestAnimationFrame(moveTabIndicator));
document.fonts?.ready?.then(() => requestAnimationFrame(moveTabIndicator));

function syncViewSeg() {
  document.querySelectorAll("#view-seg button").forEach((b) => b.classList.toggle("on", b.dataset.view === lib.view));
}
document.querySelectorAll("#view-seg button").forEach((b) => b.addEventListener("click", () => {
  lib.view = b.dataset.view;
  save("lib-view", lib.view);
  syncViewSeg();
  renderInstances();
}));
syncViewSeg();

const TOAST_ICONS = {
  ok: '<svg viewBox="0 0 24 24"><path d="M5 12l5 5l10 -10" /></svg>',
  error: '<svg viewBox="0 0 24 24"><path d="M12 7v6" /><path d="M12 17h.01" /></svg>',
  info: '<svg viewBox="0 0 24 24"><path d="M12 8h.01" /><path d="M11 12h1v5h1" /></svg>',
};
/** A short message in the corner. kind: "ok" | "error" | "info". */
function toast(msg, kind = "ok", ms = 3600) {
  const t = document.createElement("div");
  t.className = `toast ${kind === "ok" ? "" : kind === "error" ? "err" : kind}`;
  t.innerHTML = `<span class="t-ico">${TOAST_ICONS[kind] ?? TOAST_ICONS.ok}</span><span class="t-msg"></span>`;
  t.querySelector(".t-msg").textContent = msg;
  const box = $("toasts");
  box.appendChild(t);
  while (box.children.length > 4) box.firstChild.remove();
  const close = () => { t.classList.add("out"); setTimeout(() => t.remove(), 260); };
  t.addEventListener("click", close);
  setTimeout(close, ms);
}

// ---------- command palette ----------
const PAL_ICONS = {
  play: ICON_PLAY,
  cube: ICON_CUBE,
  gear: '<svg viewBox="0 0 24 24"><path d="M12 12m-3 0a3 3 0 1 0 6 0a3 3 0 1 0 -6 0" /><path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6l1.4 1.4M17 17l1.4 1.4M5.6 18.4L7 17M17 7l1.4 -1.4" /></svg>',
  shirt: '<svg viewBox="0 0 24 24"><path d="M15 4l6 2v5h-3v8a1 1 0 0 1 -1 1h-10a1 1 0 0 1 -1 -1v-8h-3v-5l6 -2a3 3 0 0 0 6 0" /></svg>',
  plus: '<svg viewBox="0 0 24 24"><path d="M12 5l0 14" /><path d="M5 12l14 0" /></svg>',
  import: '<svg viewBox="0 0 24 24"><path d="M14 3v4a1 1 0 0 0 1 1h4" /><path d="M5 13v-8a2 2 0 0 1 2 -2h7l5 5v11a2 2 0 0 1 -2 2h-5.5m-9.5 -2h7m-3 -3l3 3l-3 3" /></svg>',
  home: '<svg viewBox="0 0 24 24"><path d="M5 12l-2 0l9 -9l9 9l-2 0" /><path d="M5 12v7a2 2 0 0 0 2 2h10a2 2 0 0 0 2 -2v-7" /><path d="M9 21v-6a2 2 0 0 1 2 -2h2a2 2 0 0 1 2 2v6" /></svg>',
  user: '<svg viewBox="0 0 24 24"><path d="M8 7a4 4 0 1 0 8 0a4 4 0 0 0 -8 0" /><path d="M6 21v-2a4 4 0 0 1 4 -4h4a4 4 0 0 1 4 4v2" /></svg>',
  refresh: ICON_UPDATE,
};
const pal = { sel: 0, items: [] };

function paletteItems(q) {
  const cur = current();
  const out = [];
  const add = (group, label, icon, run, hint = "") => out.push({ group, label, icon, run, hint });
  if (cur && !state.running) add("Actions", `Launch ${cur.name}`, "play", () => $("launch").click(), `${cur.version_id} · ${loaderName(cur)}`);
  add("Actions", "New instance", "plus", () => openModal(null));
  add("Actions", "Import instances…", "import", () => openImport());
  if (cur) add("Actions", "Browse content for this instance", "cube", () => { selectInstance(cur.id); mods.from = null; showTab("mods"); });
  add("Go to", "Launchpad", "home", () => showTab("play"));
  add("Go to", "Settings", "gear", () => showTab("settings"));
  add("Go to", "Skin changer", "shirt", () => showTab("skins"));
  add("Actions", "Check for launcher updates", "refresh", () => { showTab("settings"); checkLauncherUpdate(true); });
  add("Actions", "Run setup again", "gear", () => openWelcome());
  for (const i of inst.list) {
    add("Instances", `Open ${i.name}`, "cube", () => { selectInstance(i.id); openInstancePage(i.id); }, `${i.version_id} · ${loaderName(i)}`);
    if (!state.running) add("Instances", `Launch ${i.name}`, "play", () => { selectInstance(i.id); $("launch").click(); });
  }
  for (const a of auth.list) if (!a.active) add("Accounts", `Switch to ${a.name}`, "user", () => switchAccount(a.uuid));
  const s = q.trim().toLowerCase();
  if (!s) return out;
  const words = s.split(/\s+/);
  return out
    .map((it) => ({ it, hay: it.label.toLowerCase() + " " + it.hint.toLowerCase() }))
    .filter((x) => words.every((w) => x.hay.includes(w)))
    .sort((a, b) => Number(b.hay.startsWith(s)) - Number(a.hay.startsWith(s)))
    .map((x) => x.it);
}

function renderPalette() {
  const list = $("palette-list");
  pal.items = paletteItems($("palette-input").value);
  pal.sel = Math.min(pal.sel, Math.max(0, pal.items.length - 1));
  list.innerHTML = "";
  if (!pal.items.length) { list.innerHTML = '<div class="palette-empty">Nothing matches that.</div>'; return; }
  let last = "";
  pal.items.forEach((it, idx) => {
    if (it.group !== last) { last = it.group; const g = document.createElement("div"); g.className = "palette-group"; g.textContent = last; list.appendChild(g); }
    const b = document.createElement("button");
    b.className = "palette-item" + (idx === pal.sel ? " sel" : "");
    b.innerHTML = `<span class="p-ico">${PAL_ICONS[it.icon] ?? ICON_CUBE}</span><span class="p-label"></span><span class="p-hint"></span>`;
    b.querySelector(".p-label").textContent = it.label;
    b.querySelector(".p-hint").textContent = it.hint;
    b.addEventListener("mousemove", () => { if (pal.sel !== idx) { pal.sel = idx; list.querySelectorAll(".palette-item").forEach((x, n) => x.classList.toggle("sel", n === idx)); } });
    b.addEventListener("click", () => runPalette(idx));
    list.appendChild(b);
  });
  list.querySelector(".sel")?.scrollIntoView({ block: "nearest" });
}

function runPalette(idx) {
  const it = pal.items[idx];
  closePalette();
  if (it) setTimeout(() => it.run(), 0);
}
function openPalette() {
  $("palette").classList.remove("hidden");
  $("palette-input").value = "";
  pal.sel = 0;
  renderPalette();
  $("palette-input").focus();
}
function closePalette() { $("palette").classList.add("hidden"); }

$("cmd-open").addEventListener("click", openPalette);
$("palette").addEventListener("mousedown", (e) => { if (e.target === $("palette")) closePalette(); });
$("palette-input").addEventListener("input", () => { pal.sel = 0; renderPalette(); });
$("palette-input").addEventListener("keydown", (e) => {
  if (e.key === "ArrowDown") { e.preventDefault(); pal.sel = (pal.sel + 1) % Math.max(1, pal.items.length); renderPalette(); }
  else if (e.key === "ArrowUp") { e.preventDefault(); pal.sel = (pal.sel - 1 + pal.items.length) % Math.max(1, pal.items.length); renderPalette(); }
  else if (e.key === "Enter") { e.preventDefault(); runPalette(pal.sel); }
});
document.addEventListener("keydown", (e) => {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
    e.preventDefault();
    if (!$("welcome").classList.contains("hidden")) return;
    $("palette").classList.contains("hidden") ? openPalette() : closePalette();
  } else if ((e.ctrlKey || e.metaKey) && e.key === ",") {
    e.preventDefault();
    showTab("settings");
  } else if (e.key === "Escape" && !$("palette").classList.contains("hidden")) {
    closePalette();
  }
});

// ---------- settings: section nav ----------
document.querySelectorAll("#settings-nav button").forEach((b) => b.addEventListener("click", () => {
  $(b.dataset.target)?.scrollIntoView({ behavior: "smooth", block: "start" });
}));
$("tab-settings").addEventListener("scroll", () => {
  const top = $("tab-settings").getBoundingClientRect().top + 80;
  let current = "accounts";
  for (const c of $("tab-settings").querySelectorAll(".card[data-sec]:not(.hidden)")) {
    if (c.getBoundingClientRect().top <= top) current = c.dataset.sec;
  }
  document.querySelectorAll("#settings-nav button").forEach((b) => b.classList.toggle("on", b.dataset.sec === current));
});

// No browser menu on right-click (it shows Reload/Back/Inspect); text fields keep theirs for copy and paste.
document.addEventListener("contextmenu", (e) => {
  if (!e.target.closest("input, textarea, [contenteditable=true]")) e.preventDefault();
});
