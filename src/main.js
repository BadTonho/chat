const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

let maxMsgs = clampMax(localStorage.getItem("maxmsgs"));
function clampMax(v) {
  const n = Math.round(Number(v));
  if (!Number.isFinite(n) || n <= 0) return 300; // padrão
  return Math.min(Math.max(n, 50), 2000);
}
const $ = (id) => document.getElementById(id);
const list = $("list");
const root = document.documentElement;
const fontFamily = $("font-family");
const messagePosition = $("message-position");
messagePosition.value = localStorage.getItem("messagePosition") === "top" ? "top" : "bottom";
list.dataset.messagePosition = messagePosition.value;

function isNearLatestMessage() {
  const distance = messagePosition.value === "top"
    ? list.scrollTop
    : list.scrollHeight - list.clientHeight - list.scrollTop;
  return distance <= 20;
}

function scrollToLatestMessage() {
  list.scrollTop = messagePosition.value === "top" ? 0 : list.scrollHeight;
}

// ---- configurações salvas ----
const cfg = {
  link: localStorage.getItem("link") || "",
  font: Number(localStorage.getItem("font")) || 15,
  opacity: Number(localStorage.getItem("opacity")) || 90,
};
function applyStyle() {
  const followLatest = isNearLatestMessage();
  root.style.setProperty("--font", cfg.font + "px");
  root.style.setProperty("--alpha", cfg.opacity / 100);
  list.style.fontFamily = fontFamily.value;
  if (followLatest) scrollToLatestMessage();
}
$("link").value = cfg.link;
$("font").value = cfg.font;
$("opacity").value = cfg.opacity;
fontFamily.value = localStorage.getItem("fontFamily") || fontFamily.options[0].value;
if (fontFamily.selectedIndex === -1) fontFamily.selectedIndex = 0;
applyStyle();
$("maxmsgs").value = maxMsgs;

function trim() {
  const oldest = messagePosition.value === "top" ? "lastElementChild" : "firstElementChild";
  while (list.childElementCount > maxMsgs) list[oldest].remove();
}
$("maxmsgs").addEventListener("change", (e) => {
  const followLatest = isNearLatestMessage();
  maxMsgs = clampMax(e.target.value);
  e.target.value = maxMsgs;
  localStorage.setItem("maxmsgs", maxMsgs);
  trim();
  if (followLatest) scrollToLatestMessage();
});

messagePosition.addEventListener("change", () => {
  localStorage.setItem("messagePosition", messagePosition.value);
  list.dataset.messagePosition = messagePosition.value;
  list.replaceChildren(...Array.from(list.children).reverse());
  scrollToLatestMessage();
});

$("font").addEventListener("input", (e) => {
  cfg.font = Number(e.target.value);
  localStorage.setItem("font", cfg.font);
  applyStyle();
});
$("opacity").addEventListener("input", (e) => {
  cfg.opacity = Number(e.target.value);
  localStorage.setItem("opacity", cfg.opacity);
  applyStyle();
});

fontFamily.addEventListener("change", () => {
  localStorage.setItem("fontFamily", fontFamily.value);
  applyStyle();
});

// ---- ícones das plataformas (SVG inline, sem requisições) ----
const SVG_NS = "http://www.w3.org/2000/svg";
const ICONS = {
  twitch: {
    color: "#9146ff",
    d: "M11.571 4.714h1.715v5.143H11.57zm4.715 0H18v5.143h-1.714zM6 0L1.714 4.286v15.428h5.143V24l4.286-4.286h3.428L22.286 12V0zm14.571 11.143l-3.428 3.428h-3.429l-3 3v-3H6.857V1.714h13.714Z",
  },
  youtube: {
    color: "#ff3030",
    d: "M23.498 6.186a3.016 3.016 0 0 0-2.122-2.136C19.505 3.545 12 3.545 12 3.545s-7.505 0-9.377.505A3.017 3.017 0 0 0 .502 6.186C0 8.07 0 12 0 12s0 3.93.502 5.814a3.016 3.016 0 0 0 2.122 2.136c1.871.505 9.376.505 9.376.505s7.505 0 9.377-.505a3.015 3.015 0 0 0 2.122-2.136C24 15.93 24 12 24 12s0-3.93-.502-5.814zM9.545 15.568V8.432L15.818 12l-6.273 3.568z",
  },
  kick: {
    color: "#53fc18",
    d: "M1.333 0h8v5.333H12V2.667h2.667V0h8v8H20v2.667h-2.667v2.666H20V16h2.667v8h-8v-2.667H12v-2.666H9.333V24h-8Z",
  },
};
function platformIcon(name) {
  const ic = ICONS[String(name).toLowerCase()];
  if (!ic) return null;
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("class", "plat");
  const path = document.createElementNS(SVG_NS, "path");
  path.setAttribute("d", ic.d);
  path.setAttribute("fill", ic.color);
  svg.append(path);
  return svg;
}

// ---- legibilidade: clareia cores de nome escuras demais ----
function readable(hex) {
  let h = hex.slice(1);
  if (h.length === 3) h = [...h].map((c) => c + c).join("");
  const r = parseInt(h.slice(0, 2), 16) / 255;
  const g = parseInt(h.slice(2, 4), 16) / 255;
  const b = parseInt(h.slice(4, 6), 16) / 255;
  const max = Math.max(r, g, b), min = Math.min(r, g, b);
  let l = (max + min) / 2;
  let hue = 0, s = 0;
  if (max !== min) {
    const d = max - min;
    s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
    if (max === r) hue = ((g - b) / d + (g < b ? 6 : 0)) * 60;
    else if (max === g) hue = ((b - r) / d + 2) * 60;
    else hue = ((r - g) / d + 4) * 60;
  }
  l = Math.max(l, 0.68); // luminosidade mínima
  s = Math.min(Math.max(s, 0.5), 1) * (s === 0 ? 0 : 1);
  return `hsl(${Math.round(hue)}, ${Math.round(s * 100)}%, ${Math.round(l * 100)}%)`;
}

function render(msgs) {
  const followLatest = isNearLatestMessage();
  const newestFirst = messagePosition.value === "top";
  const frag = document.createDocumentFragment();
  for (const m of msgs) {
    const row = document.createElement("div");
    row.className = "msg";
    if (m.platform) {
      const icon = platformIcon(m.platform);
      if (icon) {
        icon.setAttribute("aria-label", m.platform);
        row.append(icon);
      }
    }
    const a = document.createElement("span");
    a.className = "author";
    a.textContent = m.author;
    a.style.color = m.color ? readable(m.color) : "#9ecbff";
    const t = document.createElement("span");
    t.textContent = ": " + m.text; // textContent: nunca interpreta HTML
    row.append(a, t);
    if (newestFirst) frag.prepend(row);
    else frag.append(row);
  }
  if (newestFirst) list.prepend(frag);
  else list.append(frag);
  trim();
  if (followLatest) scrollToLatestMessage();
}

listen("chat-messages", (e) => render(e.payload));

// ---- status / erro ----
const statusMap = { connected: "on", connecting: "wait", disconnected: "off" };
listen("chat-status", (e) => {
  const el = $("status");
  el.className = statusMap[e.payload] || "off";
  el.title = e.payload;
});
function showError(msg) {
  const el = $("error");
  el.textContent = msg || "";
  el.hidden = !msg;
}

// ---- painel (engrenagem) ----
const bar = $("bar");
function setPanel(open) {
  const followLatest = isNearLatestMessage();
  bar.classList.toggle("collapsed", !open);
  if (followLatest) scrollToLatestMessage();
}
$("gear").addEventListener("click", () => setPanel(bar.classList.contains("collapsed")));

// ---- conectar ----
async function connect(link) {
  showError("");
  try {
    await invoke("connect", { link });
    localStorage.setItem("link", link);
    setPanel(false); // link aceito: esconde o painel
  } catch (err) {
    showError(String(err));
    setPanel(true); // erro: abre para corrigir
  }
}
$("form").addEventListener("submit", (e) => {
  e.preventDefault();
  list.replaceChildren();
  connect($("link").value.trim());
});

// ---- overlay ----
let overlay = false;
$("overlay").addEventListener("click", async () => {
  const followLatest = isNearLatestMessage();
  overlay = !overlay;
  document.body.classList.toggle("overlay", overlay);
  if (followLatest) scrollToLatestMessage();
  await invoke("set_overlay", { on: overlay });
});
window.addEventListener("keydown", async (e) => {
  if (e.key === "Escape" && overlay) $("overlay").click();
});

// ---- atualizações ----
const updateButton = $("update-button");
const updateStatus = $("update-status");
let updateReady = false;

async function appUpdate(action) {
  updateButton.disabled = true;
  updateStatus.textContent = action === "install" ? "Iniciando a instalação…" : "Verificando atualizações…";
  try {
    const result = await invoke("app_update", { action });
    updateReady = result.status === "ready";
    switch (result.status) {
      case "ready":
        updateStatus.textContent = `${result.version} pronta para instalar na próxima abertura.`;
        break;
      case "current":
        updateStatus.textContent = action === "startup" ? "" : "Nenhuma atualização disponível.";
        break;
      case "unavailable":
        updateStatus.textContent = "Atualizações indisponíveis nesta compilação.";
        return;
      case "installing":
        updateStatus.textContent = "Instalando atualização…";
        return;
    }
  } catch (error) {
    updateStatus.textContent = String(error);
  }
  updateButton.textContent = updateReady ? "Atualizar agora" : "Verificar atualizações";
  updateButton.disabled = false;
}

updateButton.addEventListener("click", () => appUpdate(updateReady ? "install" : "check"));

setPanel(!cfg.link); // sem link salvo: começa aberto
if (cfg.link) connect(cfg.link);
appUpdate("startup");
