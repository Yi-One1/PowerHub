/* 电量中枢 PowerHub —— 主界面与设置页 */

const $ = (selector, root = document) => root.querySelector(selector);
const $$ = (selector, root = document) => Array.from(root.querySelectorAll(selector));

const tauri = window.__TAURI__ || {};
const invoke = tauri.core ? tauri.core.invoke : async () => { throw new Error("Tauri API 不可用"); };
const listen = tauri.event ? tauri.event.listen : async () => () => {};
const appWindow = tauri.window ? tauri.window.getCurrentWindow() : null;

const STYLE_LABELS = [["ring", "环"], ["bar", "条"], ["number", "数字"]];
const SECTION_NAMES = {
  monitor: "监测与提醒",
  display: "显示",
  startup: "启动",
  devices: "设备",
  data: "数据与缓存",
  about: "关于",
};

let state = null;
let currentPage = "devices";
let currentSection = "monitor";
let searchQuery = "";
let pendingSection = null;
let devicesSignature = "";
let errorTimer = 0;

init();

async function init() {
  applyTheme();
  window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", applyTheme);
  bindWindowControls();
  bindNavigation();
  bindStaticSettings();
  bindDeviceList();
  bindModal();
  bindGlobalKeys();
  bindSearch();

  await listen("powerhub:state", (event) => {
    if (event && event.payload) render(event.payload);
  });
  await listen("powerhub:page", (event) => {
    if (event && event.payload) switchPage(event.payload);
  });
  try {
    render(await invoke("get_state"));
  } catch (error) {
    flashError(`读取状态失败：${error}`);
  }
  window.setInterval(updateSyncLine, 5000);
}

/* ---------- 窗口与导航 ---------- */

function bindWindowControls() {
  $("#btn-min").addEventListener("click", () => appWindow && appWindow.minimize());
  $("#btn-max").addEventListener("click", () => appWindow && appWindow.toggleMaximize());
  $("#btn-close").addEventListener("click", () => appWindow && appWindow.close());
}

function bindNavigation() {
  $$(".nav-item[data-page]").forEach((button) => {
    button.addEventListener("click", () => switchPage(button.dataset.page));
  });
  $$("#section-nav .nav-item").forEach((button) => {
    button.addEventListener("click", () => selectSection(button.dataset.section));
  });
  $("#btn-open-settings").addEventListener("click", () => switchPage("settings"));
  $("#btn-back").addEventListener("click", () => switchPage("devices"));
  $("#btn-refresh").addEventListener("click", () => act(() => invoke("refresh_now").then(() => null)));
}

function switchPage(page) {
  if (!page) return;
  currentPage = page;
  $$(".nav-item[data-page]").forEach((button) => {
    button.classList.toggle("active", button.dataset.page === page);
  });
  $("#page-devices").classList.toggle("hidden", page !== "devices");
  $("#page-settings").classList.toggle("hidden", page !== "settings");
  $("#side-devices").classList.toggle("hidden", page !== "devices");
  $("#side-settings").classList.toggle("hidden", page !== "settings");
  clearSearch();
  if (page === "settings") {
    selectSection(currentSection);
  }
}

function selectSection(section) {
  if (!section) return;
  currentSection = section;
  $$("#section-nav .nav-item").forEach((button) => {
    button.classList.toggle("active", button.dataset.section === section);
  });
  $$("#settings-body .settings-section").forEach((item) => {
    item.classList.toggle("hidden", item.dataset.section !== section);
  });
  const content = $("#page-settings").closest(".content");
  if (content) content.scrollTop = 0;
}

/* ---------- 静态设置 ---------- */

function bindStaticSettings() {
  $$("[data-pref]").forEach((element) => {
    const key = element.dataset.pref;
    if (element.classList.contains("toggle")) {
      element.addEventListener("click", () => {
        const next = element.getAttribute("aria-checked") !== "true";
        element.setAttribute("aria-checked", String(next));
        act(() => invoke("update_pref", { key, value: next }));
      });
      return;
    }
    if (element.matches('input[type="range"]')) {
      element.addEventListener("input", () => updateRangeLabel(key, Number(element.value)));
      element.addEventListener("change", () => {
        act(() => invoke("update_pref", { key, value: Number(element.value) }));
      });
      return;
    }
    if (element.classList.contains("seg")) {
      element.addEventListener("click", (event) => {
        const button = event.target.closest("button[data-value]");
        if (!button) return;
        $$("button", element).forEach((item) => item.setAttribute("aria-checked", String(item === button)));
        const raw = button.dataset.value;
        const value = element.dataset.kind === "int" ? Number(raw) : raw;
        act(() => invoke("update_pref", { key, value }));
      });
    }
  });

  $("#autostart-toggle").addEventListener("click", () => {
    const toggle = $("#autostart-toggle");
    const next = toggle.getAttribute("aria-checked") !== "true";
    toggle.setAttribute("aria-checked", String(next));
    act(() => invoke("set_autostart", { enabled: next }));
  });

  $("#btn-open-data").addEventListener("click", () => act(() => invoke("open_data_dir").then(() => null)));
  $("#data-path").addEventListener("click", () => act(() => invoke("open_data_dir").then(() => null)));

  $$("[data-reset]").forEach((button) => {
    button.addEventListener("click", () => openConfirm(button.dataset.reset));
  });
}

function updateRangeLabel(key, value) {
  if (key === "refresh_seconds") $("#refresh-value").textContent = `${value} 秒`;
  if (key === "low_battery_threshold") $("#threshold-value").textContent = `${value}%`;
}

/* ---------- 设备设置列表 ---------- */

function bindDeviceList() {
  const box = $("#device-settings");
  box.addEventListener("click", (event) => {
    const item = event.target.closest(".device-setting");
    if (!item) return;
    const id = item.dataset.id;

    const enable = event.target.closest('[data-role="enable"]');
    if (enable) {
      const next = enable.getAttribute("aria-checked") !== "true";
      enable.setAttribute("aria-checked", String(next));
      act(() => invoke("set_device_enabled", { id, enabled: next }));
      return;
    }
    const tray = event.target.closest('[data-role="tray"]');
    if (tray) {
      const next = tray.getAttribute("aria-checked") !== "true";
      tray.setAttribute("aria-checked", String(next));
      act(() => invoke("set_device_tray_visible", { id, visible: next }));
      return;
    }
    const style = event.target.closest('[data-role="style"] button[data-value]');
    if (style) {
      const group = style.closest(".seg");
      $$("button", group).forEach((item) => item.setAttribute("aria-checked", String(item === style)));
      act(() => invoke("set_device_style", { id, style: style.dataset.value }));
      return;
    }
    if (event.target.closest('[data-role="up"]')) {
      act(() => invoke("move_device", { id, delta: -1 }));
      return;
    }
    if (event.target.closest('[data-role="down"]')) {
      act(() => invoke("move_device", { id, delta: 1 }));
    }
  });

  box.addEventListener("change", (event) => {
    if (!event.target.matches('[data-role="color"]')) return;
    const item = event.target.closest(".device-setting");
    if (!item) return;
    act(() => invoke("set_device_color", { id: item.dataset.id, color: event.target.value }));
  });
}

/* ---------- 搜索 ---------- */

function bindSearch() {
  $("#search").addEventListener("input", (event) => {
    searchQuery = event.target.value;
    applySearch();
  });
}

function clearSearch() {
  searchQuery = "";
  $("#search").value = "";
  applySearch();
}

function applySearch() {
  const query = searchQuery.trim().toLowerCase();
  const sections = $$(".settings-section");
  const matches = [];

  sections.forEach((section) => {
    const title = ($(".page-head h1", section)?.textContent || "").toLowerCase();
    const subtitle = ($(".page-head p", section)?.textContent || "").toLowerCase();
    const sectionHit = !query || title.includes(query) || subtitle.includes(query);
    let sectionVisible = sectionHit;

    $$(".group", section).forEach((group) => {
      const groupTitle = ($("h2", group)?.textContent || "").toLowerCase();
      const groupHit = !query || sectionHit || groupTitle.includes(query);
      const rows = $$(".row, .device-setting, .about-row", group);
      let anyRowHit = false;
      rows.forEach((row) => {
        const rowHit = !query || groupHit || row.textContent.toLowerCase().includes(query);
        row.classList.toggle("hidden", !!query && !rowHit);
        if (rowHit) anyRowHit = true;
      });
      const groupVisible = !query || groupHit || anyRowHit;
      group.classList.toggle("hidden", !groupVisible);
      if (groupVisible) sectionVisible = true;
    });

    if (sectionVisible) matches.push(section.dataset.section);
    const nav = $(`#section-nav .nav-item[data-section="${section.dataset.section}"]`);
    if (nav) nav.classList.toggle("hidden", !!query && !sectionVisible);
  });

  if (query && matches.length && !matches.includes(currentSection)) {
    currentSection = matches[0];
    $$("#section-nav .nav-item").forEach((button) => {
      button.classList.toggle("active", button.dataset.section === currentSection);
    });
  }

  sections.forEach((section) => {
    const visible = !query
      ? section.dataset.section === currentSection
      : matches.includes(section.dataset.section) && section.dataset.section === currentSection;
    section.classList.toggle("hidden", !visible);
  });

  const any = matches.length > 0;
  $("#nav-empty").classList.toggle("hidden", !query || any);
  $("#search-empty").classList.toggle("hidden", !query || any);
  $("#settings-body").classList.toggle("hidden", !!query && !any);
}

/* ---------- 二次确认 ---------- */

function bindModal() {
  $("#modal-cancel").addEventListener("click", closeConfirm);
  $("#modal-ok").addEventListener("click", () => {
    const section = pendingSection;
    closeConfirm();
    if (section) {
      act(() => invoke("reset_section", { section }));
    }
  });
  $("#modal").addEventListener("click", (event) => {
    if (event.target === $("#modal")) closeConfirm();
  });
}

function openConfirm(section) {
  pendingSection = section;
  $("#modal-title").textContent = `恢复「${SECTION_NAMES[section] || section}」的默认设置`;
  $("#modal-text").textContent = "只会重置这一节，设备清单与其它设置不受影响。";
  $("#modal").classList.remove("hidden");
  $("#modal-ok").focus();
}

function closeConfirm() {
  pendingSection = null;
  $("#modal").classList.add("hidden");
}

function bindGlobalKeys() {
  document.addEventListener("keydown", (event) => {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f") {
      event.preventDefault();
      switchPage("settings");
      $("#search").focus();
      $("#search").select();
      return;
    }
    if (event.key !== "Escape") return;
    if (!$("#modal").classList.contains("hidden")) {
      closeConfirm();
      return;
    }
    if (searchQuery) {
      clearSearch();
      return;
    }
    if (appWindow) appWindow.hide();
  });
}

/* ---------- 主题 ---------- */

function applyTheme() {
  const prefs = state?.prefs || {};
  const preference = prefs.theme || "system";
  const systemDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  const theme = preference === "system" ? (systemDark ? "dark" : "light") : preference;
  const accent = theme === "custom"
    ? (prefs.accent && prefs.accent !== "system" ? prefs.accent : "orange")
    : "system";
  document.documentElement.dataset.theme = theme;
  document.documentElement.dataset.accent = accent;
  document.documentElement.dataset.background = prefs.background_mode || "live_glass";
}

/* ---------- 渲染 ---------- */

function render(next) {
  state = next;
  applyTheme();
  $("#tb-version").textContent = `v${state.version}`;
  $("#side-version").textContent = `v${state.version}`;
  $("#about-version").textContent = `v${state.version}`;
  $("#about-product").textContent = state.product;
  $("#data-path").textContent = state.data_dir;
  $("#data-path").title = state.data_dir;

  renderDevices();
  renderPrefs();
  renderDeviceSettings();
  renderCounts();
  updateSyncLine();
  applySearch();
}

function renderDevices() {
  const grid = $("#device-grid");
  const devices = state.devices.filter((device) => device.enabled && !device.hidden);
  grid.innerHTML = devices.map((device, index) => deviceCard(device, index)).join("");
  const empty = $("#devices-empty");
  empty.classList.toggle("hidden", devices.length > 0);
  if (!devices.length) {
    const hidden = state.counts && state.counts.hidden ? state.counts.hidden : 0;
    empty.innerHTML = hidden
      ? `<strong>${hidden} 台设备均已收起</strong><span>插回设备或调整「断连多久后收起」后会自动回来。</span>`
      : `<strong>没有启用的设备</strong><span>在「设置 → 设备」里启用至少一台外设。</span>`;
  }
}

function deviceCard(device, index) {
  const snap = device.snapshot;
  const level = snap && snap.level !== null ? Number(snap.level) : null;
  const charging = !!(snap && snap.charging);
  const online = snap ? !!snap.online : false;
  const sleeping = !!(snap && snap.sleeping);
  const low = level !== null && level <= state.prefs.low_battery_threshold && !charging;
  const color = level !== null && low ? "var(--danger)" : device.color;
  const offline = !snap || !online;
  const status = snap ? snap.status : "等待首次扫描";
  const chipClass = charging ? "charging" : low ? "low" : sleeping ? "sleeping" : "";
  const detail = snap && snap.detail ? snap.detail : device.subtitle || device.type_label;

  let gauge;
  if (device.style === "bar") {
    const width = level === null ? 0 : Math.max(3, Math.min(100, level));
    gauge = `
      <div class="gauge bar-wrap">
        <div class="gauge-value" style="color:${color}">${level === null ? "—" : level}<small>${level === null ? "" : "%"}</small></div>
        <div class="bar-track"><div class="bar-fill" style="width:${width}%;background:${charging ? "var(--ok)" : color}"></div></div>
      </div>`;
  } else if (device.style === "number") {
    gauge = `
      <div class="gauge number-only">
        <div class="gauge-center"><div class="gauge-value" style="color:${color}">${level === null ? "—" : level}<small>${level === null ? "" : "%"}</small></div></div>
      </div>`;
  } else {
    const circumference = 2 * Math.PI * 34;
    const ratio = level === null ? 0 : Math.max(0, Math.min(100, level)) / 100;
    gauge = `
      <div class="gauge">
        <svg class="ring" viewBox="0 0 84 84" aria-hidden="true">
          <circle class="ring-track" cx="42" cy="42" r="34"></circle>
          <circle class="ring-fill" cx="42" cy="42" r="34"
            style="stroke:${charging ? "var(--ok)" : color};stroke-dasharray:${(circumference * ratio).toFixed(1)} ${circumference.toFixed(1)}"></circle>
        </svg>
        <div class="gauge-center">
          ${level === null
            ? `<svg class="gauge-bolt"><use href="#ico-bolt"/></svg>`
            : `<div class="gauge-value">${level}<small>%</small></div>`}
        </div>
      </div>`;
  }

  return `
    <article class="device-card ${offline ? "offline" : ""}" style="--i:${index}">
      ${gauge}
      <div class="device-main">
        <div class="device-title">
          <span class="device-name" title="${escapeHtml(device.display_name)}">${escapeHtml(device.display_name)}</span>
        </div>
        <div class="device-sub">${escapeHtml(device.subtitle || device.type_label)}</div>
        <div class="device-line">
          <span class="status-chip ${chipClass}">${escapeHtml(status)}</span>
          ${charging ? `<svg class="gauge-bolt" style="width:14px;height:14px"><use href="#ico-bolt"/></svg>` : ""}
          ${snap && snap.link ? `<span class="link-tag"><i class="dot"></i>${escapeHtml(snap.link)}</span>` : ""}
        </div>
        ${sparkline(snap, color)}
        <div class="device-detail" title="${escapeHtml(detail)}">${escapeHtml(detail)}</div>
      </div>
    </article>`;
}

function sparkline(snap, color) {
  if (!snap || !Array.isArray(snap.history) || snap.history.length < 2) return "";
  const points = snap.history.map((value, index) => {
    const x = snap.history.length === 1 ? 50 : (index / (snap.history.length - 1)) * 100;
    const y = 25 - (Math.max(0, Math.min(100, value)) / 100) * 22;
    return `${x.toFixed(1)},${y.toFixed(1)}`;
  });
  return `
    <svg class="sparkline" viewBox="0 0 100 28" preserveAspectRatio="none" aria-hidden="true" style="color:${color}">
      <polyline points="${points.join(" ")}"></polyline>
    </svg>`;
}

function renderPrefs() {
  $$("[data-pref]").forEach((element) => {
    const key = element.dataset.pref;
    const value = state.prefs[key];
    if (element.classList.contains("toggle")) {
      element.setAttribute("aria-checked", String(!!value));
      return;
    }
    if (element.matches('input[type="range"]')) {
      if (document.activeElement !== element) {
        element.value = value;
      }
      updateRangeLabel(key, Number(element.value));
      return;
    }
    if (element.classList.contains("seg")) {
      $$("button", element).forEach((button) => {
        button.setAttribute("aria-checked", String(button.dataset.value === String(value)));
      });
    }
  });
  $("#autostart-toggle").setAttribute("aria-checked", String(!!state.autostart));

  disableResetButtons();
}

function disableResetButtons() {
  const defaults = {
    monitor: state.prefs.refresh_seconds === 60 && state.prefs.low_battery_threshold === 20
      && state.prefs.notifications && state.prefs.mute_in_fullscreen
      && state.prefs.auto_hide_offline && state.prefs.offline_hide_seconds === 600,
    display: !state.prefs.tray_show_percent && state.prefs.background_mode === "live_glass",
    startup: state.prefs.start_minimized,
  };
  $$("[data-reset]").forEach((button) => {
    const key = button.dataset.reset;
    button.disabled = !!defaults[key];
  });
}

function renderDeviceSettings() {
  const signature = JSON.stringify(
    state.devices.map((device) => [
      device.id,
      device.display_name,
      device.enabled,
      device.color,
      device.style,
      device.tray_visible,
    ]),
  );
  if (signature === devicesSignature) return;
  devicesSignature = signature;

  const box = $("#device-settings");
  box.innerHTML = state.devices.map((device) => `
    <div class="device-setting" data-id="${escapeHtml(device.id)}">
      <div class="ds-top">
        <div>
          <div class="ds-name">${escapeHtml(device.display_name)}</div>
          <div class="ds-meta">${escapeHtml(device.type_label)} · ${device.tray_visible ? "托盘显示" : "托盘隐藏"}</div>
        </div>
        <button class="toggle" role="switch" data-role="enable" aria-checked="${device.enabled}" aria-label="启用 ${escapeHtml(device.display_name)}"></button>
      </div>
      <div class="ds-bottom">
        <input type="color" data-role="color" value="${escapeHtml(device.color)}" aria-label="颜色">
        <div class="seg" data-role="style">
          ${STYLE_LABELS.map(([value, label]) => `<button data-value="${value}" aria-checked="${device.style === value}">${label}</button>`).join("")}
        </div>
        <button class="toggle" role="switch" data-role="tray" aria-checked="${device.tray_visible}" aria-label="在托盘显示"></button>
        <div class="move-group">
          <button class="icon-btn" data-role="up" aria-label="上移"><svg><use href="#ico-up"/></svg></button>
          <button class="icon-btn" data-role="down" aria-label="下移"><svg><use href="#ico-down"/></svg></button>
        </div>
      </div>
    </div>`).join("");
}

function renderCounts() {
  const counts = state.counts || {};
  const subtitle = counts.total === 0
    ? "没有启用的设备"
    : `${counts.total} 台设备 · ${counts.online} 台在线 · ${counts.readable} 台可读电量${counts.hidden ? ` · ${counts.hidden} 台已收起` : ""}`;
  $("#device-subtitle").textContent = `${subtitle}。`;

  const chip = $("#chip");
  chip.classList.remove("ok", "warn");
  if (!counts.total) {
    chip.textContent = "没有启用的设备";
  } else if (counts.readable < counts.total) {
    chip.textContent = `${counts.total - counts.readable} 台暂无电量`;
    chip.classList.add("warn");
  } else {
    chip.textContent = "全部已连接";
    chip.classList.add("ok");
  }
}

function updateSyncLine() {
  if (!state) return;
  const line = $("#sync-line");
  if (!state.last_sync) {
    line.textContent = "等待首次同步…";
    return;
  }
  const elapsed = Math.max(0, Math.floor(Date.now() / 1000 - state.last_sync));
  const age = elapsed < 10 ? "刚刚" : elapsed < 60 ? `${elapsed} 秒前` : `${Math.floor(elapsed / 60)} 分钟前`;
  line.textContent = `最后同步 ${age} · 每 ${state.prefs.refresh_seconds} 秒刷新`;
}

/* ---------- 杂项 ---------- */

async function act(run) {
  try {
    const next = await run();
    if (next) render(next);
    clearFlash();
  } catch (error) {
    flashError(String(error));
    // 失败时回读一次，把乐观改动的开关拨回真实值。
    try {
      render(await invoke("get_state"));
    } catch (ignored) {
      /* 读不到就保持错误提示 */
    }
  }
}

function flashError(message) {
  const line = $("#sync-line");
  line.textContent = message;
  line.style.color = "var(--danger)";
  window.clearTimeout(errorTimer);
  errorTimer = window.setTimeout(() => {
    line.style.color = "";
    updateSyncLine();
  }, 5000);
}

function clearFlash() {
  const line = $("#sync-line");
  line.style.color = "";
  window.clearTimeout(errorTimer);
}

function escapeHtml(value) {
  return String(value ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}
