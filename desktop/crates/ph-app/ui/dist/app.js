/* 电量中枢PowerHub —— 主界面与设置页 */


const $ = (selector, root = document) => root.querySelector(selector);
const $$ = (selector, root = document) => Array.from(root.querySelectorAll(selector));

const tauri = window.__TAURI__ || {};
const invoke = tauri.core ? tauri.core.invoke : async () => { throw new Error("Tauri API 不可用"); };
const listen = tauri.event ? tauri.event.listen : async () => () => {};
const appWindow = tauri.window ? tauri.window.getCurrentWindow() : null;

/* 设备状态浮层：同一个页面，靠初始化脚本切成只显示一张卡片。 */
const PEEK_MODE = Boolean(window.__POWERHUB_PEEK__);

const SECTION_NAMES = {
  monitor: "监测与提醒",
  display: "外观",
  startup: "启动与关闭",
  devices: "设备",
  data: "数据与缓存",
  about: "关于",
};

/* 设置页每节的小图标：16 格、1.5 描边，随文字颜色走。
   节 id 由后端固定给出，这里缺键就等于没有图标，所以下面的契约测试会逐个核对。 */
const SECTION_ICONS = {
  monitor: "ico-activity",
  display: "ico-palette",
  startup: "ico-power",
  data: "ico-database",
  about: "ico-info",
};

let state = null;
let currentPage = "devices";
let currentSection = "monitor";
let searchQuery = "";
let pendingSection = null;
let pendingChoice = null;
let pendingDevice = null;
let modalMode = "reset";
let deviceModalId = null;
let deviceModalRows = [];
let deviceModalElements = new Map();
let deviceModalTrigger = null;
let settingsSignature = "";
let settingsRowElements = new Map();
let colorTimers = new Map();
let errorTimer = 0;
let nativeDark = null;
/* 已经同步给窗口的皮肤（主题/主题色）：没有变化就不必再发一次 IPC。 */
let appliedSkin = null;
/* 卡片底色 / 墨色的探针缓存：theme + accent 变了才重建。 */
let cardPaint = null;
/* 刷新按钮的目标扫描序号：看到 state.scan_seq 追平就停转（null = 没在转）。 */
let refreshTarget = null;
const COLOR_DEBOUNCE_MS = 350;
/* 设备名上限，与后端 ph-core 的 MAX_DISPLAY_NAME_CHARS 保持一致。 */
const MAX_DEVICE_NAME = 24;
/* 图形元素（电量条、曲线、大数字）在卡片底色上的最低对比度，WCAG 非文本 3:1。 */
const CARD_CONTRAST_MIN = 3;

init();

async function init() {
  if (PEEK_MODE) {
    await initPeek();
    return;
  }
  const startupPage = window.__POWERHUB_START_PAGE__;
  applyTheme();
  /* 首帧就落到启动页：等 get_state 回来再切，会先闪一下首页。 */
  switchPage(startupPage === "settings" ? "settings" : "devices");
  window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", applyTheme);
  bindWindowControls();
  bindTitlebarUpdate();
  bindNavigation();
  bindSettings();
  bindDeviceGrid();
  bindDeviceModal();
  bindModal();
  bindGlobalKeys();
  bindSearch();

  await listen("powerhub:state", (event) => {
    if (event && event.payload) render(event.payload);
  });
  await listen("powerhub:page", (event) => {
    if (event && event.payload) switchPage(event.payload);
  });
  await listen("powerhub:close-exit", () => openQuitConfirm());
  try {
    render(await invoke("get_state"));
  } catch (error) {
    flashError(`读取状态失败：${error}`);
  }
  /* 页面已经画好，通知主进程可以把窗口露出来了：先显示会露出一块白底。
     只写 DOM 还不够——浏览器这时还没把这一帧交给系统，窗口会先空一两帧
     （背后是什么就透出什么，看着很像闪白）。等两帧再回执，显示时已经有内容。 */
  afterPaint(() => invoke("ui_ready").catch(() => {}));
}

/* 浏览器画完这一帧之后再执行：两次 rAF 的第二次回调排在下一帧绘制之后。 */
function afterPaint(callback) {
  requestAnimationFrame(() => requestAnimationFrame(callback));
}

/* ---------- 设备状态浮层 ---------- */

async function initPeek() {
  /* html 也要打上 peek：页面底色是挂在 html 上的，只清 body 会剩一层壳。 */
  document.documentElement.classList.add("peek");
  document.body.classList.add("peek");
  applyTheme();
  window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", applyTheme);
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && appWindow) appWindow.hide();
  });
  /* 先画内容再挂监听：监听建不起来时宁可停在这一帧，也不能交白板。 */
  await refreshPeek();
  /* 窗口每次被叫到前台都会重新读一次状态，事件丢了也不会停在旧卡片上。 */
  window.addEventListener("focus", () => {
    void refreshPeek();
  });
  await listen("powerhub:state", (event) => {
    if (event && event.payload) renderPeek(event.payload);
  });
  await listen("powerhub:peek", () => {
    void showPeekCard();
  });
  /* 页面就绪：主进程可以放心发「要弹哪台」了，早发会丢。 */
  invoke("peek_loaded").catch(() => {});
}

/* 卡片要「先换内容再出现」：先显示会露出上一台的状态，或者一块白底。 */
async function showPeekCard() {
  await refreshPeek();
  afterPaint(() => invoke("peek_ready").catch(() => {}));
}

async function refreshPeek() {
  try {
    renderPeek(await invoke("peek_state"));
  } catch (error) {
    // 读不到就保持上次的内容：浮层宁可旧一点，也不要空白。
  }
}

function renderPeek(snapshot) {
  state = snapshot;
  applyTheme();
  const device = (snapshot.devices || []).find((item) => item.id === snapshot.peek_id);
  const grid = $("#device-grid");
  if (grid) grid.innerHTML = device ? deviceCard(device) : "";
  const empty = $("#devices-empty");
  if (empty) empty.classList.toggle("hidden", Boolean(device));
}

/* ---------- 窗口与导航 ---------- */

function bindWindowControls() {
  $("#btn-min").addEventListener("click", () => appWindow && appWindow.minimize());
  $("#btn-max").addEventListener("click", async () => {
    if (!appWindow) return;
    await appWindow.toggleMaximize();
    await syncMaxButton();
  });
  if (appWindow && typeof appWindow.onResized === "function") {
    appWindow.onResized(() => { void syncMaxButton(); }).catch(() => {});
  }
  void syncMaxButton();
  $("#btn-close").addEventListener("click", requestClose);
}

function setMaxButton(maximized) {
  const button = $("#btn-max");
  if (!button) return;
  const label = maximized ? "还原" : "最大化";
  button.setAttribute("aria-label", label);
  button.title = label;
  const use = button.querySelector("use");
  if (use) use.setAttribute("href", maximized ? "#ico-win-restore" : "#ico-win-max");
}

async function syncMaxButton() {
  if (!appWindow || typeof appWindow.isMaximized !== "function") return;
  try {
    setMaxButton(await appWindow.isMaximized());
  } catch {
    // 状态读取失败时保留当前图标，不影响窗口操作。
  }
}

function closeBehavior() {
  return state?.prefs?.close_behavior === "exit" ? "exit" : "hide";
}

/* 关闭按钮、Esc 与 Alt+F4 都走这里：隐藏还是退出由设置决定。 */
function requestClose() {
  if (closeBehavior() === "exit") {
    openQuitConfirm();
    return;
  }
  if (appWindow) appWindow.close();
}

function bindTitlebarUpdate() {
  const pill = $("#tb-update-pill");
  const button = $("#tb-update-button");
  const openPage = () => {
    const url = state && state.update && state.update.pageUrl;
    if (url) invoke("open_update_page", { url }).catch((error) => flashError(String(error)));
  };
  pill.addEventListener("click", openPage);
  pill.addEventListener("keydown", (event) => {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      openPage();
    }
  });
  button.addEventListener("click", runUpdateAction);

  // 标题栏整体是拖动区；更新胶囊与按钮必须先拦下鼠标事件。
  const titlebar = $(".titlebar");
  ["mousedown", "dblclick"].forEach((type) => {
    titlebar.addEventListener(type, (event) => {
      if (event.target.closest(".titlebar-update")) event.stopPropagation();
    }, true);
  });
}

async function runUpdateAction() {
  const update = state && state.update;
  if (!update) return;
  if (update.state === "available") {
    state.update = { ...update, state: "downloading", note: "正在下载安装包…" };
    syncUpdateUI();
    try {
      const result = await invoke("apply_update");
      if (result === "started") {
        flashInfo("正在安装更新，程序会自动重启。");
      } else {
        state.update = { ...state.update, state: "available", note: "已打开更新发布页。" };
        syncUpdateUI();
        flashInfo("已打开更新发布页。");
      }
    } catch (error) {
      state.update = { ...update, state: "error", note: String(error) };
      syncUpdateUI();
      flashError(String(error));
    }
    return;
  }
  await checkUpdates(true);
}

async function checkUpdates(force) {
  if (!state) return;
  const previous = state.update || {};
  state.update = { ...previous, state: "checking", note: "正在检查更新…" };
  syncUpdateUI();
  try {
    const info = await invoke("check_update", { force });
    state.update = info;
    syncUpdateUI();
    if (info.state === "error") {
      flashError(info.note || "检查更新失败");
    } else if (info.state === "available") {
      flashInfo(`发现新版本 v${info.latest}`);
    } else {
      flashInfo("已是最新版本。");
    }
  } catch (error) {
    state.update = { ...previous, state: "error", note: String(error) };
    syncUpdateUI();
    flashError(String(error));
  }
}

function syncUpdateUI() {
  const update = (state && state.update) || {};
  const latest = update.latest ? `v${update.latest}` : "";
  const available = update.state === "available" && !!latest;
  const block = $("#titlebar-update");
  if (block) block.classList.toggle("hidden", !available);
  if (available) {
    const pill = $("#tb-update-pill");
    const button = $("#tb-update-button");
    if (pill) pill.textContent = `新版本 ${latest}`;
    if (button) button.textContent = update.canInstall ? "更新" : "手动更新";
  }

  const status = $("#about-update-status");
  if (!status) return;
  const action = $("#about-update-action");
  let text = "尚未检查更新";
  let label = "检查更新";
  let active = false;
  let disabled = false;
  switch (update.state) {
    case "checking":
      text = "正在检查更新…";
      label = "检查中…";
      disabled = true;
      break;
    case "up-to-date":
      text = "已是最新版本";
      break;
    case "available":
      text = `发现新版本 ${latest}`;
      active = true;
      label = update.canInstall ? "更新" : "手动更新";
      break;
    case "downloading":
      text = "正在下载安装包…";
      label = "正在更新…";
      disabled = true;
      break;
    case "error":
      text = update.note || "检查更新失败";
      label = "重试";
      break;
    default:
      break;
  }
  status.textContent = text;
  status.classList.toggle("active", active);
  if (action) {
    action.textContent = label;
    action.disabled = disabled;
    action.classList.toggle("primary", active);
  }

  const notes = $("#about-update-notes");
  const notesText = $("#about-update-notes-text");
  if (notes && notesText) {
    notes.classList.toggle("hidden", !available);
    if (available) {
      const body = update.notes && update.notes.trim();
      notesText.textContent = body || "未能获取更新内容，请到发布页查看。";
    }
  }
}

function bindNavigation() {
  $$(".nav-item[data-page]").forEach((button) => {
    button.addEventListener("click", () => switchPage(button.dataset.page));
  });
  $("#section-nav").addEventListener("click", (event) => {
    const button = event.target.closest("[data-section]");
    if (button) selectSection(button.dataset.section);
  });
  $("#btn-open-settings").addEventListener("click", () => switchPage("settings"));
  $("#btn-back").addEventListener("click", () => switchPage("devices"));
  $("#btn-reset-devices").addEventListener("click", () => openConfirm("devices"));
  $("#btn-refresh").addEventListener("click", () => { void startRefresh(); });
}

/* 刷新：点一下图标立刻转起来，主进程扫完一轮（scan_seq 前进）才停。 */
async function startRefresh() {
  const button = $("#btn-refresh");
  refreshTarget = Number(state?.scan_seq ?? 0) + 1;
  if (button) button.classList.add("spinning");
  try {
    await invoke("refresh_now");
  } catch (error) {
    stopRefreshSpin();
    flashError(String(error));
    return;
  }
  checkRefreshDone(state);
}

function checkRefreshDone(next) {
  if (refreshTarget === null) return;
  if (Number(next?.scan_seq ?? 0) >= refreshTarget) stopRefreshSpin();
}

function stopRefreshSpin() {
  refreshTarget = null;
  const button = $("#btn-refresh");
  if (button) button.classList.remove("spinning");
}

function switchPage(page) {
  if (!page) return;
  currentPage = page;  $$(".nav-item[data-page]").forEach((button) => {
    const active = button.dataset.page === page;
    button.classList.toggle("active", active);
    if (active) button.setAttribute("aria-current", "page");
    else button.removeAttribute("aria-current");
  });
  $("#page-devices").classList.toggle("hidden", page !== "devices");
  $("#page-settings").classList.toggle("hidden", page !== "settings");
  $("#side-devices").classList.toggle("hidden", page !== "devices");
  $("#side-settings").classList.toggle("hidden", page !== "settings");
  const content = $("#page-devices").closest(".content");
  if (content) content.scrollTop = 0;
  clearSearch();
  if (page === "settings") {
    if (!currentSection) currentSection = state?.settings?.sections?.[0]?.id || "monitor";
    selectSection(currentSection);
  } else {
    currentSection = "";
  }
  /* 上报给主进程：界面进程关窗就整个退出，下次拉起时得知道回到哪一页。 */
  invoke("report_page", { page }).catch(() => {});
}

function selectSection(section) {
  if (!section) return;
  currentSection = section;
  $$("#section-nav .nav-item").forEach((button) => {
    const active = button.dataset.section === section;
    button.classList.toggle("active", active);
    if (active) button.setAttribute("aria-current", "page");
    else button.removeAttribute("aria-current");
  });
  $$("#settings-body .settings-section").forEach((item) => {
    item.classList.toggle("hidden", item.dataset.section !== section);
  });
  const content = $("#page-settings").closest(".content");
  if (content) content.scrollTop = 0;
}

/* ---------- 动态设置 ---------- */

function bindSettings() {
  bindRowControls($("#settings-body"));
}

/* 设置行与设备弹窗行共用同一套委托事件。 */
function bindRowControls(body) {
  body.addEventListener("click", (event) => {
    const update = event.target.closest("[data-update-action]");
    if (update) {
      runUpdateAction();
      return;
    }

    const reset = event.target.closest("[data-reset-section]");
    if (reset) {
      openConfirm(reset.dataset.resetSection);
      return;
    }

    const toggle = event.target.closest(".toggle");
    if (toggle && !toggle.disabled) {
      const action = readAction(toggle);
      const next = toggle.getAttribute("aria-checked") !== "true";
      toggle.setAttribute("aria-checked", String(next));
      toggle.dataset.busy = "1";
      toggle.classList.add("busy");
      toggle.setAttribute("aria-busy", "true");
      toggle.disabled = true;
      act(() => invokeAction(action, next)).finally(() => {
        delete toggle.dataset.busy;
        toggle.classList.remove("busy");
        toggle.removeAttribute("aria-busy");
        const row = toggle.closest(".row");
        toggle.disabled = !!(row && row.classList.contains("disabled"));
      });
      // 停用设备后弹窗自关；卡片留在首页变灰，随时可以点开重新启用。
      if (action.command === "set_device_enabled" && !next && deviceModalId === action.id) {
        closeDeviceModal();
      }
      return;
    }

    const choice = event.target.closest('button[role="radio"][data-value]');
    if (choice && !choice.disabled) {
      const group = choice.closest(".seg, .tiles, .swatches");
      applySegmentChoice(group, choice, false);
      return;
    }

    const dataAction = event.target.closest("button.btn[data-action]");
    if (dataAction && !dataAction.disabled) {
      const action = readAction(dataAction);
      if (["choose_data_dir", "reset_data_dir", "clear_cache", "copy_data_dir"].includes(action.command)) {
        runDataAction(action.command);
        return;
      }
      if (["open_repo", "open_issues"].includes(action.command)) {
        act(() => invokeAction(action, null));
        return;
      }
    }

    const path = event.target.closest(".path");
    if (path && !path.disabled) {
      act(() => invokeAction(readAction(path), null));
    }
  });

  body.addEventListener("keydown", (event) => {
    if (event.key === "Enter" && event.target.matches('input[type="text"]')) {
      event.preventDefault();
      event.target.blur();
      return;
    }
    const radio = event.target.closest('button[role="radio"]');
    if (!radio || radio.disabled) return;
    const keys = ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End"];
    if (!keys.includes(event.key)) return;
    const seg = radio.closest(".seg, .tiles, .swatches");
    if (!seg) return;
    event.preventDefault();
    const buttons = $$('button[role="radio"]:not(:disabled)', seg);
    if (!buttons.length) return;
    let index = buttons.indexOf(radio);
    if (event.key === "Home") index = 0;
    else if (event.key === "End") index = buttons.length - 1;
    else {
      const delta = event.key === "ArrowLeft" || event.key === "ArrowUp" ? -1 : 1;
      index = (index + delta + buttons.length) % buttons.length;
    }
    applySegmentChoice(seg, buttons[index], true);
  });

  body.addEventListener("input", (event) => {
    if (event.target.matches('input[type="range"]')) {
      const row = event.target.closest("[data-row-key]");
      updateRangeLabel(row, Number(event.target.value));
      return;
    }
    if (event.target.matches('input[type="color"]')) {
      queueColor(event.target);
    }
  });

  body.addEventListener("change", (event) => {
    const control = event.target.closest("[data-control-key]");
    if (!control) return;
    if (event.target.matches("select")) {
      const numeric = event.target.dataset.numeric === "true";
      const value = numeric ? Number(event.target.value) : event.target.value;
      act(() => invokeAction(readAction(control), value));
      return;
    }
    if (event.target.matches('input[type="range"]')) {
      act(() => invokeAction(readAction(control), Number(event.target.value)));
      return;
    }
    if (event.target.matches('input[type="text"]')) {
      commitDeviceName(event.target);
      return;
    }
    if (event.target.matches('input[type="color"]')) {
      if (event.target.dataset.dirty !== "1") {
        queueColor(event.target);
      }
    }
  });

  body.addEventListener("focusout", (event) => {
    if (event.target.matches('input[type="color"]')) flushColor(event.target);
  });
}

function applySegmentChoice(seg, choice, focus, skipConfirm = false) {
  const numeric = seg.dataset.numeric === "true";
  const value = numeric ? Number(choice.dataset.value) : choice.dataset.value;
  if (!skipConfirm && seg.dataset.controlKey === "close_behavior" && value === "exit" && closeBehavior() !== "exit") {
    openCloseBehaviorConfirm(seg, choice);
    return;
  }
  $$("button", seg).forEach((item) => {
    const active = item === choice;
    item.setAttribute("aria-checked", String(active));
    item.tabIndex = active ? 0 : -1;
  });
  if (focus) choice.focus();
  act(() => invokeAction(readAction(seg), value));
}

function queueColor(input) {
  if (input.dataset.dirty !== "1" && input.value === input.dataset.sent) return;
  const key = input.dataset.controlKey;
  input.dataset.dirty = "1";
  const timer = colorTimers.get(key);
  if (timer) window.clearTimeout(timer);
  colorTimers.set(key, window.setTimeout(() => flushColor(input), COLOR_DEBOUNCE_MS));
}

function flushColor(input) {
  const key = input.dataset.controlKey;
  const timer = colorTimers.get(key);
  if (timer) window.clearTimeout(timer);
  colorTimers.delete(key);
  if (input.dataset.dirty !== "1") return;
  input.dataset.dirty = "0";
  input.dataset.sent = input.value;
  act(() => invokeAction(readAction(input), input.value));
}

function readAction(element) {
  try {
    return JSON.parse(element.dataset.action || "null");
  } catch {
    return null;
  }
}

async function invokeAction(action, value) {
  if (!action || !action.command) throw new Error("设置动作缺失");
  switch (action.command) {
    case "update_pref":
      return invoke("update_pref", { key: action.key, value });
    case "set_device_enabled":
      return invoke("set_device_enabled", { id: action.id, enabled: value });
    case "set_device_tray_visible":
      return invoke("set_device_tray_visible", { id: action.id, visible: value });
    case "set_device_style":
      return invoke("set_device_style", { id: action.id, style: value });
    case "set_device_color":
      return invoke("set_device_color", { id: action.id, color: value });
    case "set_device_order":
      return invoke("set_device_order", { order: value });
    case "reset_device":
      return invoke("reset_device", { id: action.id });
    case "set_autostart":
      return invoke("set_autostart", { enabled: value });
    case "open_data_dir":
      return invoke("open_data_dir").then(() => null);
    case "open_repo":
      return invoke("open_about_page", { page: "repo" }).then(() => null);
    case "open_issues":
      return invoke("open_about_page", { page: "issues" }).then(() => null);
    default:
      throw new Error(`未知设置动作：${action.command}`);
  }
}

/* 数据页的动作需要单独提示“重启生效/已复制”，不走普通设置动作。 */
async function runDataAction(command) {
  try {
    if (command === "copy_data_dir") {
      const path = state && state.data_dir;
      if (!path) return;
      await copyText(path);
      flashInfo("数据目录路径已复制。");
      return;
    }
    if (command === "choose_data_dir") {
      const path = await invoke("choose_data_dir");
      if (!path) return;
      render(await invoke("get_state"));
      flashInfo("已选择新的数据目录，重启后生效。");
      return;
    }
    if (command === "reset_data_dir") {
      const next = await invoke("reset_data_dir");
      if (next) render(next);
      flashInfo("已恢复默认数据目录，重启后生效。");
      return;
    }
    if (command === "clear_cache") {
      const next = await invoke("clear_cache");
      if (next) render(next);
      flashInfo("缓存已清空。");
    }
  } catch (error) {
    flashError(String(error));
    try {
      render(await invoke("get_state"));
    } catch (ignored) {
      /* 保持错误提示 */
    }
  }
}

async function copyText(text) {
  if (navigator.clipboard && navigator.clipboard.writeText) {
    await navigator.clipboard.writeText(text);
    return;
  }
  const area = document.createElement("textarea");
  area.value = text;
  area.style.position = "fixed";
  area.style.opacity = "0";
  document.body.appendChild(area);
  area.select();
  if (!document.execCommand("copy")) {
    area.remove();
    throw new Error("剪贴板不可用");
  }
  area.remove();
}

function renderSettings() {
  if (!state || !state.settings || !Array.isArray(state.settings.sections)) return;
  const sections = state.settings.sections;
  if (!sections.length) return;

  const signature = settingsSignatureOf(sections);
  if (signature !== settingsSignature || !$("#settings-body").children.length) {
    settingsSignature = signature;
    $("#section-nav").innerHTML = sections.map((section) => `
      <button class="nav-item" data-section="${escapeHtml(section.id)}">
        <svg><use href="#${SECTION_ICONS[section.id]}"/></svg>
        <span>${escapeHtml(section.title)}</span>
      </button>
    `).join("");
    $("#settings-body").innerHTML = sections.map(renderSection).join("");
    settingsRowElements = new Map(
      $$("#settings-body [data-row-key]").map((row) => [row.dataset.rowKey, row]),
    );
    if (!sections.some((section) => section.id === currentSection)) {
      currentSection = sections[0].id;
    }
    selectSection(currentSection);
  }

  syncSettings(sections);
  applySearch();
}

function settingsSignatureOf(sections) {
  return JSON.stringify(sections.map((section) => [
    section.id,
    section.title,
    section.subtitle,
    section.resettable,
    section.groups.map((group) => [
      group.id,
      group.title,
      group.rows.map((row) => [
        row.id,
        row.label,
        row.description,
        row.hideLabel,
        row.control.kind,
        row.control.enabled,
        (row.control.extras || []).map((extra) => [extra.key, extra.enabled, extra.text]),
        (row.control.choices || []).map((choice) => choice.value),
        row.control.action && row.control.action.command,
      ]),
    ]),
  ]));
}

function renderSection(section) {
  const reset = section.resettable
    ? `<button class="btn" data-reset-section="${escapeHtml(section.id)}">恢复默认设置</button>`
    : "";
  return `
    <section class="settings-section hidden" data-section="${escapeHtml(section.id)}">
      <div class="page-head">
        <div><h1>${escapeHtml(section.title)}</h1><p>${escapeHtml(section.subtitle)}</p></div>
        ${reset}
      </div>
      ${section.groups.map(renderGroup).join("")}
    </section>`;
}

function renderGroup(group) {
  return `
    <section class="group" data-group="${escapeHtml(group.id)}">
      <div class="group-head"><h2>${escapeHtml(group.title)}</h2></div>
      <div class="card">${group.rows.map(renderRow).join("")}${group.id === "about-update" ? `
        <div class="update-notes hidden" id="about-update-notes">
          <h3>更新内容</h3>
          <pre id="about-update-notes-text"></pre>
        </div>` : ""}</div>
    </section>`;
}

function renderRow(row) {
  const visible = !row.visibleWhen || conditionMatches(row.visibleWhen);
  const enabled = (!row.enabledWhen || conditionMatches(row.enabledWhen))
    && (!row.choiceWhen || conditionMatches(row.choiceWhen));
  const classes = ["row"];
  if (row.control.kind === "path") classes.push("path-row");
  if (row.control.kind === "tiles") classes.push("tiles-row");
  if (row.control.kind === "swatches") classes.push("swatches-row");
  if (row.control.kind === "value" && !row.control.key.startsWith("data.")) classes.push("info-row");
  if (row.control.kind === "update") classes.push("update-row");
  if (!enabled) classes.push("disabled");
  if (!visible) classes.push("hidden");
  return `
    <div class="${classes.join(" ")}" data-row-key="${escapeHtml(row.control.key)}">
      <div class="row-label">
        <span class="${row.hideLabel ? "sr-only" : ""}">${escapeHtml(row.label)}</span>
        ${row.description ? `<small>${escapeHtml(row.description)}</small>` : ""}
      </div>
      <div class="row-control">${renderControl(row.control, enabled, row.label)}</div>
    </div>`;
}

function renderControl(control, enabled, label) {
  const action = control.action ? escapeHtml(JSON.stringify(control.action)) : "";
  const key = escapeHtml(control.key);
  const disabled = enabled && control.enabled !== false ? "" : " disabled";
  const extras = (control.extras || [])
    .map((extra) => renderControl(extra, enabled && control.enabled !== false, label))
    .join("");
  switch (control.kind) {
    case "toggle":
      return `<button class="toggle" role="switch" aria-checked="${!!control.value}" data-control-key="${key}" data-action="${action}" aria-label="${escapeHtml(label)}"${disabled}></button>`;
    case "range":
      return `<span class="range-ctl"><input type="range" min="${control.min}" max="${control.max}" step="${control.step}" value="${escapeHtml(control.value)}" data-control-key="${key}" data-action="${action}" aria-label="${escapeHtml(label)}"${disabled}><span class="value">${escapeHtml(formatControlValue(control))}</span></span>`;
    case "segment": {
      const choices = control.choices || [];
      if (choices.length === 1) {
        return `<span class="value">${escapeHtml(choices[0].label)}</span>`;
      }
      return `<div class="seg" role="radiogroup" aria-label="${escapeHtml(label)}" data-control-key="${key}" data-action="${action}" data-numeric="${typeof control.value === "number"}">
        ${choices.map((choice, index) => {
          const active = String(control.value) === String(choice.value);
          return `<button type="button" role="radio" data-value="${escapeHtml(choice.value)}" aria-checked="${active}" tabindex="${active || (!control.value && index === 0) ? 0 : -1}"${disabled}>${escapeHtml(choice.label)}</button>`;
        }).join("")}
      </div>`;
    }
    case "select": {
      // 选项太多，分段控件放不下：用下拉，外观与分段同高。
      return `<span class="select-wrap"><select class="select" data-control-key="${key}" data-action="${action}" data-numeric="${typeof control.value === "number"}" aria-label="${escapeHtml(label)}"${disabled}>
        ${(control.choices || []).map((choice) => {
          const active = String(control.value) === String(choice.value);
          return `<option value="${escapeHtml(choice.value)}"${active ? " selected" : ""}>${escapeHtml(choice.label)}</option>`;
        }).join("")}
      </select></span>`;
    }
    case "color":
      // 色块本身就是取值：整块着色，不再在右侧重复一遍 HEX。
      return `<input type="color" value="${escapeHtml(control.value)}" data-control-key="${key}" data-action="${action}" aria-label="${escapeHtml(label)}"${disabled}>`;
    case "text":
      // 失焦或回车时提交；空值与超长由提交逻辑回退并提示。
      return `<input type="text" class="text-input" value="${escapeHtml(control.value)}" maxlength="${MAX_DEVICE_NAME}" spellcheck="false" data-control-key="${key}" data-action="${action}" aria-label="${escapeHtml(label)}"${disabled}>`;
    case "tiles": {
      const choices = control.choices || [];
      return `<div class="tiles" role="radiogroup" aria-label="${escapeHtml(label)}" data-control-key="${key}" data-action="${action}">
        ${choices.map((choice, index) => {
          const active = String(control.value) === String(choice.value);
          return `<button type="button" class="theme-tile" role="radio" data-value="${escapeHtml(choice.value)}" aria-checked="${active}" tabindex="${active || (!control.value && index === 0) ? 0 : -1}"${disabled}>
            <span class="tile-preview" data-preview="${escapeHtml(choice.value)}"><span class="tile-card"></span><span class="tile-dot"></span></span>
            <span class="tile-label">${escapeHtml(choice.label)}</span>
          </button>`;
        }).join("")}
      </div>`;
    }
    case "swatches": {
      const choices = control.choices || [];
      return `<div class="swatches" role="radiogroup" aria-label="${escapeHtml(label)}" aria-disabled="${!enabled}" data-control-key="${key}" data-action="${action}">
        ${choices.map((choice, index) => {
          const active = String(control.value) === String(choice.value);
          return `<button type="button" class="accent-swatch" role="radio" data-value="${escapeHtml(choice.value)}" data-accent-value="${escapeHtml(choice.value)}" aria-label="${escapeHtml(choice.label)}" aria-checked="${active}" tabindex="${active || (!control.value && index === 0) ? 0 : -1}"${disabled}></button>`;
        }).join("")}
      </div>`;
    }
    case "path":
      return `<button class="path" data-control-key="${key}" data-action="${action}" title="${escapeHtml(control.value)}"${disabled}>${escapeHtml(control.value)}</button>${extras}`;
    case "button":
      return `<button type="button" class="btn compact" data-control-key="${key}" data-action="${action}"${control.enabled === false ? ' data-enabled="false"' : ""}${disabled}>${escapeHtml(control.text || "执行")}</button>`;
    case "value":
      return `${renderInfoValue(control)}${extras}`;
    case "update":
      return `<div class="update-line" data-update-row="about">
        <span class="update-status" id="about-update-status">尚未检查更新</span>
        <button class="btn compact" id="about-update-action" data-update-action="about">检查更新</button>
      </div>`;
    default:
      console.warn(`未知控件类型：${control.kind}`);
      return "";
  }
}

function renderInfoValue(control) {
  const value = String(control.value ?? "");
  const match = value.match(/^(.*?)(（.*）)$/);
  const main = match ? match[1] : value;
  const suffix = match ? match[2] : "";
  const mono = control.mono ? " mono" : "";
  const icon = control.icon === "app"
    ? `<img class="info-icon" src="app-icon.png" alt="">`
    : control.icon
      ? `<svg class="info-icon" aria-hidden="true"><use href="#ico-${escapeHtml(control.icon)}"/></svg>`
      : "";
  return `<span class="info-value${mono}">${icon}<span class="info-main">${escapeHtml(main)}</span>${suffix ? `<span class="info-suffix">${escapeHtml(suffix)}</span>` : ""}</span>`;
}

function formatControlValue(control) {
  if (control.unit === "%") return `${control.value}%`;
  if (control.unit) return `${control.value} ${control.unit}`;
  return control.value;
}

function updateRangeLabel(row, value) {
  const control = row && row.querySelector(".value");
  if (control) {
    const unit = control.textContent.includes("%") ? "%" : " 秒";
    control.textContent = unit === "%" ? `${value}%` : `${value} 秒`;
  }
}

function conditionMatches(condition) {
  if (!condition) return true;
  return readPath(condition.path) === condition.equals;
}

function readPath(path) {
  return String(path || "").split(".").reduce((value, key) => {
    if (value === null || value === undefined) return undefined;
    if (Array.isArray(value)) return value.find((item) => item && item.id === key);
    return value[key];
  }, state);
}

function collectSettingsRows(sections) {
  const rows = [];
  sections.forEach((section) => {
    section.groups.forEach((group) => {
      group.rows.forEach((row) => rows.push({ section, group, row, control: row.control }));
    });
  });
  return rows;
}

function syncSettings(sections) {
  collectSettingsRows(sections).forEach(({ row, control }) => {
    const element = settingsRowElements.get(control.key);
    if (!element) return;
    const enabled = (!row.enabledWhen || conditionMatches(row.enabledWhen))
      && (!row.choiceWhen || conditionMatches(row.choiceWhen));
    const visible = !row.visibleWhen || conditionMatches(row.visibleWhen);
    element.classList.toggle("hidden", !visible);
    syncRowControl(element, control, enabled);
  });

  // 设备节已移入卡片弹窗：首页「恢复默认设置」直接看 prefs 里三个设备覆盖键是否为空。
  const deviceReset = $("#btn-reset-devices");
  if (deviceReset) deviceReset.disabled = !hasDeviceOverrides();
  $$("[data-reset-section]").forEach((button) => {
    const section = sections.find((item) => item.id === button.dataset.resetSection);
    button.disabled = !section || section.atDefaults;
  });
}

function hasDeviceOverrides() {
  const prefs = (state && state.prefs) || {};
  return (prefs.tray_hidden_devices || []).length > 0
    || Object.keys(prefs.device_styles || {}).length > 0
    || Object.keys(prefs.device_colors || {}).length > 0;
}

/* 单行控件的值 / 可用态同步：设置页与设备弹窗共用。 */
function syncRowControl(element, control, enabled) {
  element.classList.toggle("disabled", !enabled);
  const toggle = element.querySelector(".toggle");
  if (toggle) {
    toggle.setAttribute("aria-checked", String(!!control.value));
    toggle.disabled = !enabled || toggle.dataset.busy === "1";
  }
  const range = element.querySelector('input[type="range"]');
  if (range) {
    if (document.activeElement !== range) range.value = control.value;
    range.disabled = !enabled;
    const value = element.querySelector(".value");
    if (value) value.textContent = formatControlValue(control);
  }
  $$(".seg, .tiles, .swatches", element).forEach((group) => {
    $$('button[role="radio"]', group).forEach((button) => {
      const active = String(control.value) === String(button.dataset.value);
      button.setAttribute("aria-checked", String(active));
      button.tabIndex = active ? 0 : -1;
      button.disabled = !enabled;
    });
  });
  const color = element.querySelector('input[type="color"]');
  if (color) {
    if (document.activeElement !== color && color.dataset.dirty !== "1") {
      color.value = control.value;
    }
    color.disabled = !enabled;
  }
  const select = element.querySelector("select");
  if (select) {
    if (document.activeElement !== select) select.value = String(control.value);
    select.disabled = !enabled;
  }
  const text = element.querySelector('input[type="text"]');
  if (text) {
    if (document.activeElement !== text) text.value = control.value;
    text.disabled = !enabled;
  }
  const path = element.querySelector(".path");
  if (path) {
    path.disabled = !enabled;
    path.textContent = control.value;
    path.title = control.value;
  }
  $$("button.btn[data-action]", element).forEach((button) => {
    button.disabled = !enabled || button.dataset.enabled === "false";
  });
  const info = element.querySelector(".info-value");
  if (info && control.kind === "value") info.outerHTML = renderInfoValue(control);
  const value = element.querySelector("b.mono");
  if (value && control.kind === "value") value.textContent = control.value;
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
      const rows = $$(".row", group);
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
      const active = button.dataset.section === currentSection;
      button.classList.toggle("active", active);
      if (active) button.setAttribute("aria-current", "page");
      else button.removeAttribute("aria-current");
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
    const mode = modalMode;
    const section = pendingSection;
    const choice = pendingChoice;
    const device = pendingDevice;
    closeConfirm();
    if (mode === "quit") {
      act(() => invoke("quit_app").then(() => null));
      return;
    }
    if (mode === "close-exit" && choice) {
      applySegmentChoice(choice.seg, choice.choice, false, true);
      return;
    }
    if (mode === "reset-device" && device) {
      act(() => invoke("reset_device", { id: device }));
      return;
    }
    if (section) {
      act(() => invoke("reset_section", { section }));
    }
  });
  $("#modal").addEventListener("click", (event) => {
    if (event.target === $("#modal")) closeConfirm();
  });
}

function openConfirm(section) {
  modalMode = "reset";
  pendingSection = section;
  pendingChoice = null;
  $("#modal-title").textContent = `恢复「${SECTION_NAMES[section] || section}」的默认设置`;
  $("#modal-text").textContent = resetCopy(section);
  $("#modal-ok").className = "btn primary";
  $("#modal-ok").textContent = "恢复默认";
  $("#modal").classList.remove("hidden");
  $("#modal-ok").focus();
}

function resetCopy(section) {
  if (section === "devices") {
    return "会清除设备颜色、样式与托盘显示设置；设备排序与设备清单不受影响。";
  }
  if (section === "data") {
    return "会删除外部数据目录覆盖，重启后回到程序同级 data；缓存不会被清空。";
  }
  return "只会重置这一节，设备清单与其它设置不受影响。";
}

function openCloseBehaviorConfirm(seg, choice) {
  if (!$("#modal").classList.contains("hidden")) return;
  modalMode = "close-exit";
  pendingSection = null;
  pendingChoice = { seg, choice };
  $("#modal-title").textContent = "把关闭按钮改为退出程序？";
  $("#modal-text").textContent = "之后点关闭按钮会先二次确认，确认后才退出。";
  $("#modal-ok").className = "btn danger";
  $("#modal-ok").textContent = "改为退出";
  $("#modal").classList.remove("hidden");
  $("#modal-cancel").focus();
}

function openQuitConfirm() {
  if (!$("#modal").classList.contains("hidden")) return;
  modalMode = "quit";
  pendingSection = null;
  pendingChoice = null;
  $("#modal-title").textContent = "退出 电量中枢PowerHub？";
  $("#modal-text").textContent = "窗口将关闭并结束电量监测，下次启动后才会恢复。";
  $("#modal-ok").className = "btn danger";
  $("#modal-ok").textContent = "退出";
  $("#modal").classList.remove("hidden");
  $("#modal-cancel").focus();
}

function closeConfirm() {
  pendingSection = null;
  pendingChoice = null;
  pendingDevice = null;
  modalMode = "reset";
  $("#modal").classList.add("hidden");
}

/* ---------- 设备弹窗（首页卡片点开） ---------- */

/* 拖动排序：只有按住左上角六点手柄才进入拖动，卡片本体的点击仍然打开弹窗。
   顺序口径是阅读顺序（左上 → 右上 → 左下 → 右下）。拖动时原卡让位隐藏，一张浮起副本
   跟手，格子里留一个虚线预览框指示松手后的落点：落到第 i 格 = 这张卡插到第 i 位，
   其余卡依次后移（不是两张卡互换）。格位矩形按按下那一刻缓存，判定不受拖动中重排影响。 */
const dragState = {
  id: null, pointerId: null, startX: 0, startY: 0,
  grabX: 0, grabY: 0, moved: false, suppressClick: false,
  ghost: null, slots: [], ids: [], order: [], target: -1, slotBox: null,
};

function bindDeviceGrid() {
  const grid = $("#device-grid");
  grid.addEventListener("click", (event) => {
    if (event.target.closest(".drag-handle")) return;
    if (dragState.suppressClick) {
      dragState.suppressClick = false;
      return;
    }
    const card = event.target.closest(".device-card[data-device-id]");
    if (card) openDeviceModal(card.dataset.deviceId, card);
  });
  grid.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" && event.key !== " ") return;
    const card = event.target.closest(".device-card[data-device-id]");
    if (!card) return;
    event.preventDefault();
    openDeviceModal(card.dataset.deviceId, card);
  });

  grid.addEventListener("pointerdown", (event) => {
    const handle = event.target.closest(".drag-handle");
    if (!handle || event.button !== 0 || !event.isPrimary) return;
    const card = handle.closest(".device-card[data-device-id]");
    if (!card) return;
    event.preventDefault();
    const rect = card.getBoundingClientRect();
    dragState.id = card.dataset.deviceId;
    dragState.pointerId = event.pointerId;
    dragState.startX = event.clientX;
    dragState.startY = event.clientY;
    dragState.grabX = event.clientX - rect.left;
    dragState.grabY = event.clientY - rect.top;
    dragState.moved = false;
    cacheSlots(grid);
  });

  // 挂在 window 上：指针跑到网格外也照样跟手（不依赖 pointer capture 的命中测试）。
  window.addEventListener("pointermove", (event) => {
    if (!dragState.id || event.pointerId !== dragState.pointerId) return;
    const card = grid.querySelector(`.device-card[data-device-id="${dragState.id}"]`);
    if (!card) return;
    if (!dragState.moved) {
      const far = Math.abs(event.clientY - dragState.startY) > 4 || Math.abs(event.clientX - dragState.startX) > 4;
      if (!far) return;
      dragState.moved = true;
      const rect = card.getBoundingClientRect();
      startSlotBox(grid, card, rect);
      card.classList.add("drag-origin");
      startGhost(card, rect, event.clientX, event.clientY);
    }
    placeGhost(event.clientX, event.clientY);
    const target = nearestSlot(event.clientX, event.clientY);
    if (target !== dragState.target) applyDropPreview(grid, target);
  });

  const endDrag = (event) => {
    if (!dragState.id || event.pointerId !== dragState.pointerId) return;
    const card = grid.querySelector(`.device-card[data-device-id="${dragState.id}"]`);
    const moved = dragState.moved;
    const order = dragState.order;
    dragState.id = null;
    dragState.pointerId = null;
    dragState.moved = false;
    dragState.target = -1;
    dragState.slots = [];
    dragState.ids = [];
    dragState.order = [];
    stopGhost();
    if (card) {
      card.classList.remove("drag-origin");
      card.style.display = "";
    }
    if (!moved || !card) return;
    dragState.suppressClick = true;
    setTimeout(() => { dragState.suppressClick = false; }, 0);
    order.forEach((id) => {
      const item = grid.querySelector(`.device-card[data-device-id="${id}"]`);
      if (item) grid.appendChild(item);
    });
    const finalOrder = $$(".device-card[data-device-id]", grid).map((item) => item.dataset.deviceId);
    act(() => invokeAction({ command: "set_device_order" }, finalOrder));
  };
  window.addEventListener("pointerup", endDrag);
  window.addEventListener("pointercancel", endDrag);
}

/* 按下手柄时把每格的矩形和顺序（阅读顺序）缓存一份：拖动过程中预览框会让卡片重排、
   窗口也可能冒出滚动条，落点判定仍按“按下那一刻的格子”算，不会中途变形。 */
function cacheSlots(grid) {
  const ids = [];
  dragState.slots = $$(".device-card[data-device-id]", grid).map((item) => {
    ids.push(item.dataset.deviceId);
    return item.getBoundingClientRect();
  });
  dragState.ids = ids;
}

/* 落点格 = 离指针最近的格位。落在格内距离为 0；正好压在两格的缝上时，
   先按距离打平，再比谁的中心更近，避免上下两行之间来回抖。 */
function nearestSlot(x, y) {
  const measured = dragState.slots.map((rect) => {
    const dx = x < rect.left ? rect.left - x : x > rect.right ? x - rect.right : 0;
    const dy = y < rect.top ? rect.top - y : y > rect.bottom ? y - rect.bottom : 0;
    return {
      dist: Math.hypot(dx, dy),
      tie: Math.abs(y - (rect.top + rect.height / 2)) + Math.abs(x - (rect.left + rect.width / 2)) * 0.2,
    };
  });
  const nearest = Math.min(...measured.map((item) => item.dist));
  let best = -1;
  let bestTie = Infinity;
  measured.forEach((item, index) => {
    if (item.dist > nearest + 1) return;
    if (item.tie < bestTie) {
      bestTie = item.tie;
      best = index;
    }
  });
  return best;
}

/* 落点预览框：原卡让位后由这个虚线框占住格子，随指针落点跳到对应的格位。 */
function startSlotBox(grid, card, rect) {
  const box = document.createElement("div");
  box.className = "drop-slot";
  box.setAttribute("aria-hidden", "true");
  box.style.height = `${rect.height}px`;
  grid.insertBefore(box, card);
  dragState.slotBox = box;
}

/* 预览 = 把拖动的卡插到第 target 位、其余卡依次后移；卡片本身不动，
   只把预览框插到 target 那一格前面，视觉上就是“松手之后的顺序”。 */
function applyDropPreview(grid, target) {
  dragState.target = target;
  if (target < 0) return;
  const others = dragState.ids.filter((id) => id !== dragState.id);
  const order = others.slice();
  order.splice(target, 0, dragState.id);
  dragState.order = order;
  const box = dragState.slotBox;
  if (!box) return;
  const follower = others[target];
  const anchor = follower ? grid.querySelector(`.device-card[data-device-id="${follower}"]`) : null;
  if (anchor) grid.insertBefore(box, anchor);
  else grid.appendChild(box);
}

function startGhost(card, rect, x, y) {
  let layer = document.getElementById("drag-layer");
  if (!layer) {
    layer = document.createElement("div");
    layer.id = "drag-layer";
    layer.setAttribute("aria-hidden", "true");
    document.body.appendChild(layer);
  }
  const ghost = card.cloneNode(true);
  ghost.classList.add("drag-ghost");
  ghost.classList.remove("drag-origin");
  ghost.removeAttribute("data-device-id");
  ghost.style.width = `${rect.width}px`;
  ghost.style.height = `${rect.height}px`;
  dragState.ghost = ghost;
  layer.appendChild(ghost);
  placeGhost(x, y);
}

function placeGhost(x, y) {
  if (!dragState.ghost) return;
  dragState.ghost.style.transform = `translate(${x - dragState.grabX}px, ${y - dragState.grabY}px)`;
}
function placeGhost2(x, y) {
  if (!dragState.ghost) return;
  dragState.ghost.style.transform = `translate(${x - dragState.grabX}px, ${y - dragState.grabY}px)`;
}

function stopGhost() {
  if (dragState.slotBox) {
    dragState.slotBox.remove();
    dragState.slotBox = null;
  }
  if (dragState.ghost) {
    dragState.ghost.remove();
    dragState.ghost = null;
  }
  const layer = document.getElementById("drag-layer");
  if (layer) layer.remove();
}

function bindDeviceModal() {
  bindRowControls($("#device-modal-rows"));
  $("#device-modal-close").addEventListener("click", closeDeviceModal);
  $("#device-modal-done").addEventListener("click", closeDeviceModal);
  $("#device-modal-reset").addEventListener("click", openDeviceResetConfirm);
  $("#device-modal").addEventListener("click", (event) => {
    if (event.target === $("#device-modal")) closeDeviceModal();
  });
  // 焦点圈禁：Tab 只在弹窗内循环（radix dialog 同款行为）。
  $("#device-modal").addEventListener("keydown", (event) => {
    if (event.key !== "Tab") return;
    const focusables = $$("button:not([disabled]), input:not([disabled])", $("#device-modal .device-modal"))
      .filter((element) => element.offsetParent !== null);
    if (!focusables.length) return;
    const first = focusables[0];
    const last = focusables[focusables.length - 1];
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  });
}

/* 弹窗四行沿用设置页的行模型：enabledWhen 走 state.devices 数组按 id 解析。
   排序已移到首页卡片的手柄拖动，这里不再有排序行。 */
function deviceDialogRows(device) {
  const id = device.id;
  const enabledWhen = { path: `devices.${id}.enabled`, equals: true };
  const row = (key, label, control, needsEnabled) => ({
    id: key,
    label,
    description: "",
    hideLabel: false,
    atDefaults: false,
    enabledWhen: needsEnabled ? enabledWhen : null,
    choiceWhen: null,
    visibleWhen: null,
    control,
  });
  const action = (command) => ({ command, id });
  return [
    row("name", "设备名称", { kind: "text", value: device.display_name, key: `devices.${id}.display_name`, action: action("rename_device"), choices: [], extras: [] }, false),
    row("enabled", "启用设备", { kind: "toggle", value: device.enabled, key: `devices.${id}.enabled`, action: action("set_device_enabled"), choices: [], extras: [] }, false),
    row("tray_visible", "显示托盘图标", { kind: "toggle", value: device.tray_visible, key: `devices.${id}.tray_visible`, action: action("set_device_tray_visible"), choices: [], extras: [] }, true),
    row("style", "托盘样式", { kind: "segment", value: device.style, key: `devices.${id}.style`, action: action("set_device_style"), choices: [{ value: "number", label: "数字" }, { value: "ring", label: "环" }, { value: "bar", label: "条" }], extras: [] }, true),
    row("color", "设备颜色", { kind: "color", value: device.color, key: `devices.${id}.color`, action: action("set_device_color"), choices: [], extras: [] }, true),
  ];
}

function openDeviceModal(id, trigger) {
  const device = state && state.devices.find((item) => item.id === id);
  if (!device) return;
  deviceModalId = id;
  deviceModalTrigger = trigger || null;
  deviceModalRows = deviceDialogRows(device);
  $("#device-modal-rows").innerHTML = deviceModalRows.map(renderRow).join("");
  deviceModalElements = new Map(
    $$("#device-modal-rows [data-row-key]").map((row) => [row.dataset.rowKey, row]),
  );
  syncDeviceModal();
  $("#device-modal").classList.remove("hidden");
  const first = $("#device-modal-rows .toggle");
  (first || $("#device-modal-done")).focus();
}

function syncDeviceModal() {
  if (!deviceModalId || !state) return;
  const device = state.devices.find((item) => item.id === deviceModalId);
  if (!device) {
    closeDeviceModal();
    return;
  }
  $("#device-modal-title").textContent = device.display_name;
  $("#device-modal-sub").textContent = [device.subtitle, device.type_label, device.snapshot && device.snapshot.link]
    .filter(Boolean).join(" · ");
  $("#device-modal-icon").setAttribute("href", `#${typeIconFor(device.device_type)}`);
  deviceModalRows = deviceDialogRows(device);
  deviceModalRows.forEach((row) => {
    const element = deviceModalElements.get(row.control.key);
    if (!element) return;
    const enabled = !row.enabledWhen || conditionMatches(row.enabledWhen);
    syncRowControl(element, row.control, enabled);
  });
  const prefs = state.prefs || {};
  const overridden = !device.enabled
    || (prefs.device_colors || {})[device.id]
    || (prefs.device_styles || {})[device.id]
    || (prefs.tray_hidden_devices || []).includes(device.id);
  $("#device-modal-reset").disabled = !overridden;
}

function closeDeviceModal() {
  if ($("#device-modal").classList.contains("hidden")) return;
  $("#device-modal").classList.add("hidden");
  const id = deviceModalId;
  const trigger = deviceModalTrigger;
  deviceModalId = null;
  deviceModalRows = [];
  deviceModalElements = new Map();
  deviceModalTrigger = null;
  const card = trigger && trigger.isConnected
    ? trigger
    : $(`#device-grid .device-card[data-device-id="${id}"]`);
  if (card) card.focus();
}

function openDeviceResetConfirm() {
  const device = state && state.devices.find((item) => item.id === deviceModalId);
  if (!device || !$("#modal").classList.contains("hidden")) return;
  modalMode = "reset-device";
  pendingSection = null;
  pendingChoice = null;
  pendingDevice = device.id;
  $("#modal-title").textContent = `恢复「${device.display_name}」的默认设置`;
  $("#modal-text").textContent = "会清除这台设备的颜色、样式与托盘显示，并重新启用它；首页的排列顺序不变。";
  $("#modal-ok").className = "btn primary";
  $("#modal-ok").textContent = "恢复默认";
  $("#modal").classList.remove("hidden");
  $("#modal-ok").focus();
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
    if (!$("#device-modal").classList.contains("hidden")) {
      closeDeviceModal();
      return;
    }
    if (searchQuery) {
      clearSearch();
      return;
    }
    requestClose();
  });
}

/* ---------- 主题 ---------- */

function applyTheme() {
  const prefs = state?.prefs || {};
  const preference = prefs.theme || "system";
  const systemDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  const theme = preference === "system" ? (systemDark ? "dark" : "light") : preference;
  const storedAccent = prefs.accent && prefs.accent !== "system" ? prefs.accent : "orange";
  const accent = theme === "custom" ? storedAccent : "system";
  document.documentElement.dataset.theme = theme;
  document.documentElement.dataset.accent = accent;
  document.documentElement.dataset.accentDot = storedAccent;
  // 换主题或换主题色都会换掉卡片底色，探针缓存跟着失效。
  if (cardPaint && cardPaint.signature !== `${theme}/${accent}`) cardPaint = null;
  const isDark = theme === "dark";
  const skin = `${theme}/${accent}`;
  if (skin === appliedSkin && isDark === nativeDark) return;
  appliedSkin = skin;
  nativeDark = isDark;
  /* 窗口底色跟着页面走：系统默认是白底，换主题重绘的那一瞬会闪白。
     透明浮层没有底色，传 null。 */
  const background = PEEK_MODE
    ? null
    : getComputedStyle(document.documentElement).getPropertyValue("--bg").trim();
  invoke("set_window_theme", { dark: isDark, background }).catch(() => {
    appliedSkin = null;
    nativeDark = null;
  });
}

/* ---------- 渲染 ---------- */

function render(next) {
  state = next;
  checkRefreshDone(next);
  applyTheme();
  $("#tb-version").textContent = `v${state.version}`;
  $("#side-version").textContent = `v${state.version}`;

  renderDevices();
  renderSettings();
  syncDeviceModal();
  syncUpdateUI();
  syncCloseBehavior();
}

function syncCloseBehavior() {
  const button = $("#btn-close");
  if (!button) return;
  const label = closeBehavior() === "exit" ? "关闭程序" : "关闭到托盘";
  button.setAttribute("aria-label", label);
  button.title = label;
}

function renderDevices() {
  if (dragState.id) return;
  const grid = $("#device-grid");
  // 首页卡片始终保留（含已断开、已停用）；断连只收起托盘图标，不隐藏卡片。
  const devices = state.devices || [];
  grid.innerHTML = devices.map((device) => deviceCard(device)).join("");
  const empty = $("#devices-empty");
  empty.classList.toggle("hidden", devices.length > 0);
  if (!devices.length) {
    empty.innerHTML = `<strong>没有设备</strong><span>设备清单为空，请检查数据目录里的 devices.json。</span>`;
  }
}

/* ---------- 设备色可读性 ---------- */

/* 卡片底色与墨色的实际值：用探针读计算值，避免在脚本里复制 theme.css 的令牌。 */
function cardPaintOf() {
  if (cardPaint) return cardPaint;
  const layers = ["background:var(--card)", "color:var(--ink)"].map((style) => {
    const probe = document.createElement("span");
    probe.setAttribute("aria-hidden", "true");
    probe.style.cssText = `position:fixed;left:-10px;top:-10px;width:1px;height:1px;${style}`;
    return probe;
  });
  document.body.append(...layers);
  const [cardProbe, inkProbe] = layers;
  cardPaint = {
    signature: `${document.documentElement.dataset.theme}/${document.documentElement.dataset.accent}`,
    card: rgbOf(getComputedStyle(cardProbe).backgroundColor),
    ink: rgbOf(getComputedStyle(inkProbe).color),
  };
  layers.forEach((probe) => probe.remove());
  return cardPaint;
}

function rgbOf(value) {
  const text = String(value).trim();
  if (text.startsWith("#")) {
    const hex = text.slice(1);
    const full = hex.length === 3 ? hex.split("").map((unit) => unit + unit).join("") : hex;
    if (full.length < 6) return null;
    return [0, 2, 4].map((index) => Number.parseInt(full.slice(index, index + 2), 16));
  }
  const parts = text.match(/[\d.]+/g);
  if (!parts || parts.length < 3) return null;
  return parts.slice(0, 3).map(Number);
}

/* WCAG 相对亮度与对比度。 */
function luminance([r, g, b]) {
  const channel = (value) => {
    const unit = value / 255;
    return unit <= 0.03928 ? unit / 12.92 : ((unit + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
}

function contrastRatio(a, b) {
  const [high, low] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (high + 0.05) / (low + 0.05);
}

/* 设备色和卡片底色撞在一起时（电量条、曲线、数字都会看不见），
   朝墨色方向逐步混合，直到图形元素达到 3:1 的对比度为止。 */
function readableOnCard(color) {
  const base = rgbOf(color);
  const { card, ink } = cardPaintOf();
  if (!base || !card || !ink) return color;
  for (let step = 0; step <= 10; step += 1) {
    const ratio = step / 10;
    const mixed = base.map((value, index) => Math.round(value + (ink[index] - value) * ratio));
    if (contrastRatio(mixed, card) >= CARD_CONTRAST_MIN) return `rgb(${mixed.join(", ")})`;
  }
  return `rgb(${ink.join(", ")})`;
}

function deviceCard(device) {
  const snap = device.snapshot;
  const level = snap && snap.level !== null ? Number(snap.level) : null;
  const disabled = !device.enabled;
  const pending = !snap;
  const state = snap && snap.state ? snap.state : (snap && snap.online ? "normal" : "offline");
  const kind = disabled ? "disabled" : pending ? "pending" : state;
  const stateLabel = disabled
    ? "已停用"
    : pending
      ? "等待首次扫描"
      : snap.state_label || (state === "offline" ? "已断开" : "正常");
  // 卡片配色只跟「能不能用」有关：停用与断连走灰，其余一律用设备色。
  // 充电、低电只改状态文字与圆点的颜色，不再覆盖设备色。
  // 设备色和卡片底色太接近时自动加深，别让电量条与曲线糊在背景里。
  const picked = disabled || kind === "offline" ? "var(--ink-3)" : device.color;
  const color = picked.startsWith("#") ? readableOnCard(picked) : picked;

  const link = snap && snap.link ? snap.link : "";
  const metaLeft = [device.type_label, link].filter(Boolean).join(" · ");
  const detail = snap && snap.detail ? snap.detail : snap && snap.source ? snap.source : "";
  const width = level === null ? 0 : Math.max(3, Math.min(100, level));

  return `
    <article class="device-card ${kind}" role="button" tabindex="0" data-device-id="${escapeHtml(device.id)}" aria-haspopup="dialog" aria-label="${escapeHtml(device.display_name)}，打开设备设置">
      <span class="drag-handle" title="按住拖动调整顺序" aria-hidden="true"><svg><use href="#ico-grip"/></svg></span>
      <div class="device-top">
        <svg class="type-icon" aria-hidden="true"><use href="#${typeIconFor(device.device_type)}"/></svg>
        <span class="device-name" title="${escapeHtml(device.display_name)}">${escapeHtml(device.display_name)}</span>
        <div class="device-battery">
          <div class="battery-value" style="color:${color}">${level === null ? "—" : level}<small>${level === null ? "" : "%"}</small></div>
          <div class="battery-track"><div class="battery-fill" style="width:${width}%;background:${color}"></div></div>
        </div>
      </div>
      <div class="device-meta">
        <span class="meta-left">${escapeHtml(metaLeft)}</span>
        <span class="meta-status ${kind}"><i class="dot"></i>${escapeHtml(stateLabel)}</span>
      </div>
      ${chart(snap, color)}
      <div class="device-foot">
        <div class="device-detail" title="${escapeHtml(detail)}">${escapeHtml(detail)}</div>
        <span class="card-hint">打开设备设置 ›</span>
      </div>
    </article>`;
}

function typeIconFor(type) {
  switch (type) {
    case "keyboard": return "ico-type-keyboard";
    case "headset": return "ico-type-headset";
    case "gamepad": return "ico-type-gamepad";
    case "mouse": return "ico-type-mouse";
    default: return "ico-devices";
  }
}

const HISTORY_WINDOW_SECONDS = 86400;

/* 24 小时曲线：后端只记变化点，这里按「步进」画满整段——
   值不变就一直平到下一个变化点，最后一个点平到当前时刻。 */
function chart(snap, color) {
  const now = Number(state.now) || Math.floor(Date.now() / 1000);
  const points = chartPoints(snap, now);
  const axis = `<div class="chart-axis"><span>24 小时前</span><span>12 小时前</span><span>现在</span></div>`;
  if (!points.length) {
    return `<div class="chart empty"><span>暂无电量记录</span></div>${axis}`;
  }
  const line = [];
  let held = points[0].y;
  line.push(`0,${held.toFixed(1)}`);
  for (const point of points) {
    line.push(`${point.x.toFixed(1)},${held.toFixed(1)}`);
    if (point.y !== held) line.push(`${point.x.toFixed(1)},${point.y.toFixed(1)}`);
    held = point.y;
  }
  line.push(`100,${held.toFixed(1)}`);
  const area = [`0,40`, ...line, `100,40`].join(" ");
  return `
    <div class="chart">
      <svg class="chart-line" viewBox="0 0 100 40" preserveAspectRatio="none" aria-hidden="true" style="color:${color}">
        <polygon class="area" points="${area}"></polygon>
        <polyline points="${line.join(" ")}"></polyline>
      </svg>
    </div>${axis}`;
}

function chartPoints(snap, now) {
  const raw = snap && Array.isArray(snap.history) ? snap.history : [];
  const start = now - HISTORY_WINDOW_SECONDS;
  return raw
    .filter((point) => Array.isArray(point) && Number.isFinite(Number(point[0])) && Number.isFinite(Number(point[1])))
    .map((point) => {
      const x = Math.max(0, Math.min(100, ((Number(point[0]) - start) / HISTORY_WINDOW_SECONDS) * 100));
      const y = 34 - (Math.max(0, Math.min(100, Number(point[1]))) / 100) * 28;
      return { x, y };
    })
    .sort((left, right) => left.x - right.x);
}

/* ---------- 页内临时提示 ---------- */

function showToast(message, kind) {
  const toast = $("#toast");
  if (!toast) return;
  toast.textContent = message;
  toast.className = `toast ${kind || "info"}`;
  window.clearTimeout(errorTimer);
  errorTimer = window.setTimeout(hideToast, kind === "error" ? 5000 : 3000);
}

function hideToast() {
  const toast = $("#toast");
  if (!toast) return;
  window.clearTimeout(errorTimer);
  toast.className = "toast hidden";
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

async function commitDeviceName(input) {
  const action = readAction(input);
  const current = deviceById(action && action.id)?.display_name ?? "";
  const name = input.value.trim();
  input.value = name || current;
  if (!name) {
    flashError("设备名不能为空");
    return;
  }
  if (!action || name === current) {
    input.value = current;
    return;
  }
  try {
    render(await invoke("rename_device", { id: action.id, name }));
  } catch (error) {
    input.value = current;
    flashError(String(error));
  }
}

function deviceById(id) {
  return state && state.devices ? state.devices.find((device) => device.id === id) : null;
}

function flashError(message) {
  showToast(message, "error");
}

function flashInfo(message) {
  showToast(message, "info");
}

function clearFlash() {
  hideToast();
}

function escapeHtml(value) {
  return String(value ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}
