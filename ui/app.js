const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const KIND_LABEL = {
  release: "Release",
  snapshot: "Snapshot",
  old_beta: "Old beta",
  old_alpha: "Old alpha",
};

const state = { manifest: null, selected: null, running: false };
const $ = (id) => document.getElementById(id);

const saved = (k, d) => { try { return localStorage.getItem(k) ?? d; } catch { return d; } };
const save = (k, v) => { try { localStorage.setItem(k, v); } catch {} };

// ---------- navigation ----------
function showTab(name) {
  document.querySelectorAll(".rail-btn").forEach((b) => {
    const on = b.dataset.tab === name;
    b.classList.toggle("active", on);
    if (on) $("crumb").textContent = b.dataset.title;
  });
  document.querySelectorAll(".tab").forEach((t) => t.classList.toggle("active", t.id === `tab-${name}`));
}

document.querySelectorAll(".rail-btn").forEach((b) => b.addEventListener("click", () => showTab(b.dataset.tab)));
document.querySelectorAll("[data-goto]").forEach((el) =>
  el.addEventListener("click", (e) => {
    e.stopPropagation();
    showTab(el.dataset.goto);
  })
);

// ---------- account / settings ----------
const auth = { account: null };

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
  $("acct-out").classList.toggle("hidden", !!acc);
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
  $("acct-code").classList.add("hidden");
  $("acct-login").classList.remove("hidden");
  refreshUser();
}

$("username").value = saved("username", "Player");
$("memory").value = saved("memory", "4096");
$("username").addEventListener("input", () => { save("username", $("username").value.trim()); refreshUser(); });
$("memory").addEventListener("change", () => save("memory", $("memory").value));
refreshUser();

// ---------- microsoft login ----------
const showError = (msg) => { $("acct-error").textContent = msg || ""; };

async function refreshClientIdUi() {
  const has = await invoke("auth_has_client_id");
  $("acct-setup").classList.toggle("hidden", has);
  $("ms-login").classList.toggle("hidden", !has);
  $("show-setup").textContent = has ? "Azure client ID" : "";
  $("show-setup").classList.toggle("hidden", !has);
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

$("ms-login").addEventListener("click", async () => {
  showError("");
  try {
    const dc = await invoke("auth_begin");
    $("user-code").textContent = dc.user_code;
    $("verify-link").textContent = dc.verification_uri;
    $("verify-link").dataset.url = dc.verification_uri;
    $("acct-login").classList.add("hidden");
    $("acct-code").classList.remove("hidden");
    invoke("open_url", { url: dc.verification_uri }).catch(() => {});
  } catch (e) { showError(String(e)); }
});

$("cancel-login").addEventListener("click", async () => {
  await invoke("auth_cancel");
  $("acct-code").classList.add("hidden");
  $("acct-login").classList.remove("hidden");
});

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
  $("acct-code").classList.add("hidden");
  $("acct-login").classList.remove("hidden");
  showError(payload);
});

refreshClientIdUi();
invoke("auth_restore").then((acc) => acc && setAccount(acc)).catch((e) => showError(String(e)));

// ---------- versions ----------
async function loadManifest() {
  setStatus("Loading versions…");
  $("version-list").innerHTML = "";
  try {
    state.manifest = await invoke("get_manifest");
    setStatus("");
    const { release, snapshot } = state.manifest.latest;
    $("latest").textContent = `Latest release ${release} · latest snapshot ${snapshot}`;
    const last = saved("version", "");
    const known = (id) => state.manifest.versions.some((v) => v.id === id);
    selectVersion(known(last) ? last : release);
  } catch (e) {
    state.manifest = null;
    setStatus(`Failed to load: ${e}`, true);
    $("launch-sub").textContent = "Could not load versions";
  }
}

function setStatus(text, isError = false) {
  const el = $("status");
  el.textContent = text;
  el.classList.toggle("error", isError);
}

function renderList() {
  if (!state.manifest) return;
  const needle = $("search").value.trim().toLowerCase();
  const showSnap = $("f-snapshot").checked;
  const showOld = $("f-old").checked;
  const list = $("version-list");
  list.innerHTML = "";

  for (const v of state.manifest.versions) {
    const visible =
      v.type === "release" ||
      v.id === state.selected ||
      (v.type === "snapshot" && showSnap) ||
      ((v.type === "old_beta" || v.type === "old_alpha") && showOld);
    if (!visible || !v.id.toLowerCase().includes(needle)) continue;

    const li = document.createElement("li");
    li.className = v.id === state.selected ? "selected" : "";
    li.innerHTML = `
      <span class="ver"></span>
      <span class="badge ${v.type}">${KIND_LABEL[v.type] ?? v.type}</span>
      <span class="date">${v.releaseTime.slice(0, 10)}</span>`;
    li.querySelector(".ver").textContent = v.id;
    li.addEventListener("click", () => { selectVersion(v.id); showTab("play"); });
    list.appendChild(li);
  }
}

function selectVersion(id) {
  state.selected = id;
  save("version", id);
  $("launch-sub").textContent = `Solar Client ${id}`;
  $("launch").disabled = state.running;
  renderList();
}

$("search").addEventListener("input", renderList);
$("f-snapshot").addEventListener("change", renderList);
$("f-old").addEventListener("change", renderList);
$("refresh").addEventListener("click", loadManifest);

// ---------- launch ----------
function setRunning(running) {
  state.running = running;
  $("launch").disabled = running || !state.selected;
  $("launch-sub").textContent = running ? "Running…" : `Solar Client ${state.selected ?? ""}`;
}

$("launch").addEventListener("click", async () => {
  const v = state.manifest?.versions.find((x) => x.id === state.selected);
  if (!v) return;

  $("launch-error").textContent = "";
  $("log").textContent = "";
  $("log").classList.remove("hidden");
  $("progress").classList.remove("hidden");
  setRunning(true);
  try {
    await invoke("launch_game", {
      id: v.id,
      url: v.url,
      username: $("username").value.trim(),
      memoryMb: Number($("memory").value),
    });
  } catch (e) {
    $("launch-error").textContent = String(e);
    $("progress").classList.add("hidden");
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
  $("log").textContent += `\n[game exited with code ${code}]\n`;
  setRunning(false);
});

loadManifest();
