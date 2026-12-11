const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const { getCurrentWindow } = window.__TAURI__.window;
const { LogicalSize } = window.__TAURI__.dpi;

const queryEl = document.getElementById("query");
const resultsEl = document.getElementById("results");
const warningEl = document.getElementById("warning");
const hotkeyHintEl = document.getElementById("hotkey-hint");

/** @type {Array<any>} */
let results = [];
let selected = 0;
let searchSeq = 0;

function setWarning(message) {
  if (!message) {
    warningEl.hidden = true;
    warningEl.textContent = "";
    return;
  }
  warningEl.hidden = false;
  warningEl.textContent = message;
}

function kindLabel(item) {
  return item?.payload?.type ?? item?.payload?.kind_label ?? "";
}

function render() {
  resultsEl.innerHTML = "";
  results.forEach((result, index) => {
    const li = document.createElement("li");
    li.className = "result" + (index === selected ? " selected" : "");
    li.setAttribute("role", "option");
    li.setAttribute("aria-selected", index === selected ? "true" : "false");

    const title = document.createElement("div");
    title.className = "result-title";
    title.textContent = result.item.title;

    const sub = document.createElement("div");
    sub.className = "result-sub";
    sub.textContent = result.item.subtitle ?? "";

    const meta = document.createElement("div");
    meta.className = "result-meta";
    meta.textContent = kindLabel(result.item);

    li.append(title, sub, meta);
    li.addEventListener("mouseenter", () => {
      selected = index;
      render();
    });
    li.addEventListener("click", () => {
      selected = index;
      void runSelected();
    });
    resultsEl.appendChild(li);
  });

  const selectedEl = resultsEl.querySelector(".result.selected");
  selectedEl?.scrollIntoView({ block: "nearest" });

  // Grow window with result count (MVP height band).
  const height = Math.min(420, Math.max(120, 92 + results.length * 52));
  void getCurrentWindow().setSize(new LogicalSize(700, height));
}

async function doSearch() {
  const seq = ++searchSeq;
  const query = queryEl.value;
  try {
    const next = await invoke("search", { query });
    if (seq !== searchSeq) return;
    results = next;
    selected = 0;
    render();
  } catch (err) {
    setWarning(String(err));
  }
}

async function runSelected() {
  const hit = results[selected];
  if (!hit) return;
  try {
    await invoke("execute_item", { id: hit.item.id });
    queryEl.value = "";
    results = [];
    render();
  } catch (err) {
    setWarning(String(err));
  }
}

async function hide() {
  await invoke("hide_launcher");
}

async function reload() {
  try {
    const warning = await invoke("reload_config");
    setWarning(warning);
    await doSearch();
  } catch (err) {
    setWarning(String(err));
  }
}

queryEl.addEventListener("input", () => {
  void doSearch();
});

window.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    event.preventDefault();
    void hide();
    return;
  }

  if (event.key === "ArrowDown") {
    event.preventDefault();
    if (results.length === 0) return;
    selected = (selected + 1) % results.length;
    render();
    return;
  }

  if (event.key === "ArrowUp") {
    event.preventDefault();
    if (results.length === 0) return;
    selected = (selected - 1 + results.length) % results.length;
    render();
    return;
  }

  if (event.key === "Enter") {
    event.preventDefault();
    void runSelected();
    return;
  }

  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "r") {
    event.preventDefault();
    void reload();
  }
});

async function boot() {
  try {
    const info = await invoke("bootstrap");
    hotkeyHintEl.textContent = info.hotkey_active || "no hotkey";
    setWarning(info.warning);
  } catch (err) {
    setWarning(String(err));
  }

  await listen("forge://focus-search", () => {
    queryEl.value = "";
    queryEl.focus();
    void doSearch();
  });

  queryEl.focus();
  await doSearch();
}

void boot();
