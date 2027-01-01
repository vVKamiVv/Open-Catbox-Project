// Launcher UI. Talks to the Rust side through Tauri commands (see src/main.rs).
"use strict";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const dialog = window.__TAURI__.dialog;
const opener = window.__TAURI__.opener;
const updater = window.__TAURI__.updater;
const processApi = window.__TAURI__.process;

// Android: no folders to pick or show, no window settings, updates are a new APK opened in the browser; the picker gives
// content:// links, which the Rust side opens as files (content_path)
// iOS: the launcher in the game's app (ios-bridge.js), laid out and limited as on Android
const IOS = Boolean(window.__catbox?.ios);
const ANDROID = /Android/i.test(navigator.userAgent) || IOS;
if (IOS) document.documentElement.classList.add("ios");
if (ANDROID) {
  document.documentElement.classList.add("android");
  // an app, not a page: no long-press menu (text fields keep theirs)
  document.addEventListener("contextmenu", (e) => {
    if (!e.target.closest("input, textarea")) e.preventDefault();
  });
}

/** A file the player picks (to write to with `write`), as a path for the Rust side; null if none */
async function pickFile(options, write = false) {
  const picked = await (write ? dialog.save(options) : dialog.open(ANDROID ? { title: options.title } : options));
  return picked ? invoke("picked_path", { picked, write }) : null;
}

const LANGS = [
  {
    id: "en", name: "English", variant: "Catbox English",
    repo: "https://github.com/andOlga/umineko-catbox-english",
    about: "The full English translation.",
    credits: "By &Olga and contributors.",
  },
  {
    id: "enx", name: "English", variant: "Catbox X",
    repo: "https://github.com/Foxdear/umineko-catbox-X-english",
    about: "Catbox English with fixes, up to Episode 7.",
    credits: "By Foxdear, based on Catbox English.",
  },
  {
    id: "ja", name: "Japanese", variant: "Original",
    about: "The original text. Needs the 1.0.3 update.",
    credits: "By Ryukishi07 / 07th Expansion and Entergram.",
  },
  {
    // not downloaded: installed from the player's own copy of the patch (langs::LOCAL)
    id: "zh", name: "Chinese", variant: "日不落汉化", local: true,
    website: "https://snsteam.club/saku/",
    about: ANDROID ? "Install the Simplified Chinese fan translation from your copy of the patch (.zip)."
      : "Install the Simplified Chinese fan translation from the .zip or the top-level folder of the unpacked patch. For Atmosphère, include both contents and exefs_patches.",
    aboutZh: ANDROID ? "从你的汉化补丁 .zip 安装。"
      : "请选择汉化补丁 .zip 或解压后的顶层文件夹。Atmosphère 版须同时包含 contents 和 exefs_patches。",
    credits: "By 日不落汉化组 (SNSTeam).",
  },
];

const $ = (sel, root = document) => root.querySelector(sel);
const $$ = (sel, root = document) => [...root.querySelectorAll(sel)];

let state = null; // until it arrives (and while moving in from %APPDATA%), no screen shows: only the backdrop
let migrating = false;
let showSetup = false;
let showUninstall = false;
let installDir = null; // chosen on the install screen
const picks = { base: null, update: null, prodKeys: null, titleKeys: null };
const downloads = {}; // id -> fraction while downloading
const latest = {}; // id -> latest release tag, after "check for updates"
const errors = {}; // id -> last download error

function say(el, text, kind = "") {
  el.textContent = text;
  el.className = `message ${kind}`;
}

async function refresh() {
  state = await invoke("get_state");
  render();
  if (state.data_ready) loadProfiles();
  loadTitle();
  openFiles(); // iOS: files opened before the game was set up
}

function selectedLanguage() {
  const installed = (id) => state.languages[id] != null;
  const remembered = state.settings.language;
  return installed(remembered) ? remembered : LANGS.map((l) => l.id).find(installed) ?? null;
}

function render() {
  if (!state || migrating) return;
  const program = state.program;
  const screen = program.uninstall || showUninstall ? "uninstall"
    : program.can_install && !program.installed ? "install"
    : showSetup || !state.data_ready ? "setup" : "main";
  $$(".screen").forEach((s) => (s.hidden = s.id !== screen));
  if (screen !== "main") $("#notice").hidden = true;
  installDir ??= program.folder;
  $("#install-dir").textContent = installDir;
  $("#install-dir").title = installDir;
  $("#uninstall-dir").textContent = program.folder;
  $("#uninstall-data-dir").textContent = state.data_dir;
  $("#uninstall-saves").textContent = state.savedata.replace(/[\\/]SAVEDATA$/, "");
  $("#open-uninstall").hidden = !program.installed;
  // started by RecompLauncher, which installs every update itself
  $("#check-app-update").hidden = $("#history-check-update").hidden = $("#side-check-update").hidden = program.managed;
  if (program.managed) say($("#app-update-msg"), "RecompLauncher keeps Open Catbox up to date.");
  // and keeps the game data in its own folder
  $("#move-data").hidden = $("#existing-use").hidden = program.managed;
  $("#setup-data").textContent = state.data_dir;
  $("#setup-cancel").hidden = !state.data_ready;
  renderPicker();
  renderCards();
  renderSettings();
  if (screen === "main") musicPlayer.setLanguage(state.data_ready ? selectedLanguage() : null);
}

// --- Play view ---

function renderPicker() {
  const picker = $("#lang-picker");
  $$(".lang-option", picker).forEach((n) => n.remove());
  const selected = selectedLanguage();
  for (const lang of LANGS) {
    const installed = state.languages[lang.id] != null;
    const row = document.createElement("label");
    row.className = `lang-option${installed ? "" : " unavailable"}${lang.id === selected ? " checked" : ""}`;
    row.innerHTML = `<input type="radio" name="lang"><span class="lang-name"></span>`;
    const input = $("input", row);
    input.value = lang.id;
    input.disabled = !installed;
    input.checked = lang.id === selected;
    $(".lang-name", row).innerHTML = `${lang.name} <small></small>`;
    $(".lang-name small", row).textContent = lang.variant;
    if (!installed && lang.local) {
      const btn = document.createElement("button");
      btn.className = "btn small primary";
      btn.textContent = "Set up";
      btn.addEventListener("click", (e) => {
        e.preventDefault();
        $('.nav button[data-view="languages"]').click();
      });
      row.append(btn);
    } else if (!installed) row.append(installButton(lang, "small"));
    input.addEventListener("change", () => {
      state.settings.language = lang.id;
      invoke("save_settings", { settings: state.settings });
      renderPicker();
      loadTitle();
    });
    picker.append(row);
  }
  $("#play").disabled = !selected;
}

function installButton(lang, size = "", folder = false) {
  const btn = document.createElement("button");
  btn.className = `btn ${size}`;
  if (lang.local) return localInstallButton(btn, lang, folder);
  if (lang.id === "ja") {
    btn.textContent = state.languages.ja ? "Set up again" : "Set up";
    btn.title = "Japanese needs the 1.0.3 update from your dump";
    btn.addEventListener("click", (e) => { e.preventDefault(); showSetup = true; render(); });
    return btn;
  }
  const busy = lang.id in downloads;
  const installed = state.languages[lang.id];
  btn.textContent = busy ? "Downloading…" : !installed ? "Download" : latest[lang.id] && latest[lang.id] !== installed ? "Update" : "Reinstall";
  btn.disabled = busy;
  btn.dataset.dl = lang.id;
  if (!installed) btn.classList.add("primary");
  btn.addEventListener("click", (e) => { e.preventDefault(); install(lang); });
  return btn;
}

/** A translation installed from the player's own copy: its .zip, or (on a computer) a folder with it unpacked */
function localInstallButton(btn, lang, folder) {
  const busy = lang.id in downloads;
  const installed = state.languages[lang.id];
  btn.textContent = busy ? "Installing…" : folder ? "From folder…" : installed ? "Reinstall from .zip…" : "Install from .zip…";
  btn.disabled = busy;
  if (folder) btn.classList.add("pc-only");
  else btn.dataset.dl = lang.id;
  if (!installed && !folder) btn.classList.add("primary");
  btn.addEventListener("click", async (e) => {
    e.preventDefault();
    try {
      const from = folder
        ? await dialog.open({ directory: true, title: "Choose the top-level folder of the unpacked patch (选择汉化补丁解压后的顶层文件夹)" })
        : await pickFile({ title: "Choose the patch's .zip (选择汉化补丁 .zip)", filters: [{ name: "Zip archive", extensions: ["zip"] }] });
      if (from) await install(lang, from);
    } catch (err) {
      errors[lang.id] = String(err);
      renderCards();
    }
  });
  return btn;
}

async function install(lang, from = null) {
  downloads[lang.id] = 0;
  delete errors[lang.id];
  render();
  try {
    await (from ? invoke("install_language_from", { id: lang.id, from }) : invoke("install_language", { id: lang.id }));
  } catch (e) {
    errors[lang.id] = String(e);
  } finally {
    delete downloads[lang.id];
    await refresh();
  }
}

$("#play").addEventListener("click", async () => {
  const lang = selectedLanguage();
  const msg = $("#play-msg");
  // a save played with other story mods may open its bookmarks in the wrong place
  const warning = await invoke("story_check", { lang }).catch(() => null);
  if (warning && !(await dialog.ask(warning,
    { title: "Story mods changed", kind: "warning", okLabel: "Play anyway", cancelLabel: "Cancel" }))) return;
  try {
    $("#play").disabled = true;
    await invoke("launch", { lang });
    say(msg, "The game is starting…", "ok");
    musicPlayer.gameStarted();
    setTimeout(() => say(msg, ""), 5000);
  } catch (e) {
    say(msg, String(e), "error");
  } finally {
    setTimeout(() => { $("#play").disabled = false; }, 3000);
  }
});

// --- Languages view ---

function renderCards() {
  const box = $("#lang-cards");
  box.replaceChildren();
  for (const lang of LANGS) {
    const card = document.createElement("article");
    card.className = "card";
    card.innerHTML = `<h4></h4><p class="about"></p><p class="credits"></p><div class="card-side"><div class="status"></div></div>`;
    $("h4", card).innerHTML = `${lang.variant} <small></small>`;
    $("h4 small", card).textContent = lang.name;
    const about = $(".about", card);
    about.textContent = lang.about;
    if (lang.aboutZh) {
      const zh = document.createElement("span");
      zh.lang = "zh-CN";
      zh.textContent = lang.aboutZh;
      about.append(zh);
    }
    $(".credits", card).textContent = lang.credits + " ";
    if (lang.repo || lang.website) {
      const a = document.createElement("a");
      a.href = lang.repo ?? lang.website;
      a.textContent = lang.repo ? "Repository" : "Website";
      $(".credits", card).append(a);
    }
    const installed = state.languages[lang.id];
    const status = $(".status", card);
    status.textContent = errors[lang.id] ?? (installed ? `Installed ${installed}` : "Not installed");
    status.classList.toggle("installed", !!installed && !errors[lang.id]);
    if (latest[lang.id] && installed && latest[lang.id] !== installed) status.textContent += ` · ${latest[lang.id]} available`;
    else if (latest[lang.id] && installed) status.textContent += " · up to date";
    const side = $(".card-side", card);
    side.append(installButton(lang, "small"));
    if (lang.local) side.append(installButton(lang, "small", true));
    if (lang.id in downloads) {
      const bar = document.createElement("div");
      bar.className = "bar";
      bar.dataset.bar = lang.id;
      bar.innerHTML = `<span style="width:${downloads[lang.id] * 100}%"></span>`;
      side.append(bar);
    }
    box.append(card);
  }
}

$("#check-updates").addEventListener("click", async (e) => {
  e.target.disabled = true;
  e.target.textContent = "Checking…";
  const results = await invoke("check_updates");
  results.forEach((r, i) => {
    const id = LANGS[i].id;
    if (r.Ok) { latest[id] = r.Ok.tag; delete errors[id]; } else errors[id] = r.Err;
  });
  e.target.disabled = false;
  e.target.textContent = "Check for updates";
  renderCards();
  renderPicker();
});

// --- The title picture behind the launcher ---
// As on the game's title screen, the save's progress picks it; Settings can pick any the save has reached instead.
// It comes from the game data (src/progress.rs); before setup, the backdrop is a plain sky.

const TITLE_WIDTH = ANDROID ? 1280 : 1920;
const titleUrls = new Map(); // "lang/row/width" -> promise of its object URL, so two asks share one decode
let titleReached = null; // the save's row, 0 before the first save; null without game data
let titleAsked = 0;

function titleUrl(lang, row, width) {
  const key = `${lang}/${row}/${width}`;
  if (!titleUrls.has(key)) {
    const url = invoke("title_picture", { lang, row, width }).then((bytes) => {
      // the raw response arrives as an ArrayBuffer, a typed array or a plain array depending on the transport
      const data = bytes instanceof ArrayBuffer || ArrayBuffer.isView(bytes) ? bytes : Uint8Array.from(bytes);
      return URL.createObjectURL(new Blob([data], { type: "image/jpeg" }));
    });
    url.catch(() => titleUrls.delete(key)); // asked again next time
    titleUrls.set(key, url);
  }
  return titleUrls.get(key);
}

async function loadTitle() {
  const asked = ++titleAsked;
  const lang = state?.data_ready ? selectedLanguage() : null;
  let reached = null;
  if (lang) reached = (await invoke("save_title", { profile: profile() }).catch(() => null)) ?? 0;
  if (asked !== titleAsked) return;
  titleReached = reached;
  renderTitlePicks();
  const picked = state.settings.title_picture;
  const row = reached === null ? null : picked != null && picked <= reached ? picked : reached;
  let url = "";
  if (row !== null) url = await titleUrl(lang, row, TITLE_WIDTH).catch(() => "");
  if (asked !== titleAsked) return;
  $("#backdrop").style.backgroundImage = url ? `url("${url}")` : "";
}

// Settings: "Your save's" and every picture the save has reached, as small pictures
function renderTitlePicks() {
  const picks = $("#title-picks");
  const lang = state.data_ready ? selectedLanguage() : null;
  $("#title-note").textContent = titleReached === null
    ? "Set up the game to choose the picture behind the launcher."
    : "The picture behind the launcher. More appear as your save goes further in the story.";
  if (titleReached === null) return picks.replaceChildren();
  const picked = state.settings.title_picture;
  const choose = (row) => {
    state.settings.title_picture = row;
    saveSettings();
  };
  const auto = document.createElement("button");
  auto.className = `title-pick auto${picked == null || picked > titleReached ? " chosen" : ""}`;
  auto.textContent = "Follow my save";
  auto.addEventListener("click", () => choose(null));
  const rows = Array.from({ length: titleReached + 1 }, (_, row) => {
    const btn = document.createElement("button");
    btn.className = `title-pick${picked === row ? " chosen" : ""}`;
    btn.setAttribute("aria-label", `Title picture ${row + 1}`);
    const img = document.createElement("img");
    img.alt = "";
    titleUrl(lang, row, 320).then((url) => (img.src = url), () => btn.remove());
    btn.append(img);
    btn.addEventListener("click", () => choose(row));
    return btn;
  });
  picks.replaceChildren(auto, ...rows);
}

// --- Settings view ---

function renderSettings() {
  const dataDir = $("#data-dir");
  dataDir.textContent = state.data_dir;
  dataDir.classList.add("set");
  $("#fullscreen").checked = state.settings.fullscreen;
  $("#debug-logging").checked = state.settings.debug_logging;
  $("#android-graphics").value = state.graphics || "auto";
}

async function saveSettings() {
  await invoke("save_settings", { settings: state.settings });
  await refresh();
}

$("#fullscreen").addEventListener("change", (e) => { state.settings.fullscreen = e.target.checked; saveSettings(); });
$("#debug-logging").addEventListener("change", (e) => { state.settings.debug_logging = e.target.checked; saveSettings(); });
$("#android-graphics").addEventListener("change", async (e) => {
  try {
    await invoke("set_graphics", { backend: e.target.value });
    await refresh();
  } catch (err) {
    say($("#settings-msg"), String(err), "error");
  }
});

$("#move-data").addEventListener("click", async () => {
  const target = await dialog.open({ directory: true, title: "Choose an empty folder for the game data" });
  if (!target) return;
  const msg = $("#settings-msg");
  say(msg, "Moving the game data…");
  try {
    await invoke("move_data_dir", { target });
    say(msg, "Moved.", "ok");
  } catch (e) {
    say(msg, String(e), "error");
  }
  await refresh();
});

$("#rerun-setup").addEventListener("click", () => { showSetup = true; render(); });

// --- Saves (see src/saves.rs) ---

function played(seconds) {
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  return h ? `${h} h ${m} min` : `${m} min`;
}

// "12 saves · 34 h 5 min played · last saved 2026-11-07 22:41"
function describe(summary) {
  if (!summary) return "Cannot be read.";
  const count = summary.slots.filter((s) => s.number != null).length;
  const last = summary.slots.map((s) => s.date).sort().pop();
  return [
    count === 1 ? "1 save" : `${count} saves`,
    `${played(summary.play_seconds)} played`,
    last && `last saved ${last}`,
  ].filter(Boolean).join(" · ");
}

let savesFolder = null;
let profiles = [];
const NEW_SAVE = "\u0000new"; // the "New save…" entry; no save can have this name
const profile = () => state.settings.save_profile ?? null;
const profileName = (name) => name ?? "Main save";

// both pickers (Play and Saves): every save with its play time, then "New save…"
async function loadProfiles() {
  profiles = await invoke("save_profiles");
  if (profile() !== null && !profiles.some((p) => p.name === profile())) state.settings.save_profile = null;
  for (const select of $$(".profile-select")) {
    select.replaceChildren(
      ...profiles.map((p) => new Option(
        `${profileName(p.name)} · ${p.summary ? played(p.summary.play_seconds) : "not started"}`, p.name ?? "")),
      new Option("New save…", NEW_SAVE),
    );
    select.value = profile() ?? "";
  }
  $("#profile-rename").hidden = $("#profile-delete").hidden = profile() === null;
  renderGreeting();
}

// Play's line about the picked save, said in the game's message window
function renderGreeting() {
  const picked = profiles.find((p) => p.name === profile())?.summary;
  const who = profile() === null ? "Your main save" : `"${profileName(profile())}"`;
  const last = picked?.slots.map((s) => s.date).sort().pop();
  $("#play-greeting").textContent = picked
    ? `${who} is ${played(picked.play_seconds)} in${last ? `, last saved ${last}` : ""}. Shall we continue?`
    : `${who} has not been started yet. Shall we begin?`;
}

async function pickProfile(name) {
  state.settings.save_profile = name;
  await saveSettings();
  if (!$("#view-saves").hidden) loadSaves();
}

// a small name form (new save, rename): `submit(name)` runs on Enter or its button; Cancel or Escape hides it
function nameForm(form, submit) {
  const input = $("input", form);
  form.addEventListener("submit", async (e) => {
    e.preventDefault();
    if (await submit(input.value)) form.hidden = true;
  });
  const cancel = () => { form.hidden = true; loadProfiles(); };
  $("[data-cancel]", form).addEventListener("click", cancel);
  input.addEventListener("keydown", (e) => { if (e.key === "Escape") cancel(); });
}

function openForm(form, value = "") {
  form.hidden = false;
  const input = $("input", form);
  input.value = value;
  input.focus();
  input.select();
}

for (const select of $$(".profile-select")) {
  const form = $(`#${select.dataset.newForm}`);
  const msg = select.id === "play-profile" ? $("#play-msg") : $("#saves-msg");
  select.addEventListener("change", () => {
    say(msg, "");
    if (select.value === NEW_SAVE) openForm(form, `Save ${profiles.length + 1}`);
    else pickProfile(select.value || null);
  });
  nameForm(form, async (name) => {
    try {
      const made = await invoke("create_profile", { name });
      say(msg, `"${made}" is ready. The game starts from the beginning with it.`, "ok");
      await pickProfile(made);
      return true;
    } catch (e) {
      say(msg, String(e), "error");
      return false;
    }
  });
}

nameForm($("#rename-form"), async (to) => {
  try {
    await invoke("rename_profile", { name: profile(), to });
    say($("#saves-msg"), "Renamed.", "ok");
    await refresh(); // launcher.json follows the new name
    loadSaves();
    return true;
  } catch (e) {
    say($("#saves-msg"), String(e), "error");
    return false;
  }
});
$("#profile-rename").addEventListener("click", () => openForm($("#rename-form"), profile()));
$("#profile-delete").addEventListener("click", async () => {
  const name = profile();
  const sure = await dialog.ask(`Delete the save "${name}" and its backups? This cannot be undone.`,
    { title: "Delete save", kind: "warning", okLabel: "Delete", cancelLabel: "Cancel" });
  if (!sure) return;
  try {
    await invoke("delete_profile", { name });
    say($("#saves-msg"), `"${name}" was deleted. The main save is picked now.`, "ok");
  } catch (e) {
    say($("#saves-msg"), String(e), "error");
  }
  await refresh();
  loadSaves();
});

// The scenario select's other tabs and the episodes' titles, as its pictures name them (the order is progress.rs's)
const SIDE_TABS = [
  ["Tea Party", 8, 8], ["????", 16, 8], ["Tsubasa", 24, 20], ["Hane", 44, 2], ["Saku", 46, 2],
];
const EPISODES = ["Legend", "Turn", "Banquet", "Alliance", "End", "Dawn", "Requiem", "Twilight"]
  .map((word) => `${word} of the golden witch`);

// one row: name, bar, value
function meter(name, sub, fraction, value, locked) {
  const row = document.createElement("div");
  row.className = locked ? "meter locked" : "meter";
  const label = document.createElement("span");
  label.textContent = name;
  if (sub) {
    const small = document.createElement("small");
    small.textContent = sub;
    label.append(" ", small);
  }
  const bar = document.createElement("div");
  bar.className = "bar";
  const fill = document.createElement("span");
  fill.style.width = `${Math.min(100, (fraction || 0) * 100)}%`;
  bar.append(fill);
  const text = document.createElement("span");
  text.className = "meter-value";
  text.textContent = value;
  row.append(label, bar, text);
  return row;
}

function heading(text) {
  const h = document.createElement("h4");
  h.textContent = text;
  return h;
}

// how much of the story the picked save has read, and its galleries; answers for a save no longer picked are dropped
let progressAsked = 0;
// the save and language on show, kept while the same one reloads (on each focus) so the page does not jump
let progressShown = null;
async function loadProgress(exists) {
  const asked = ++progressAsked;
  const group = $("#progress-group");
  const lang = selectedLanguage();
  const shown = JSON.stringify([profile(), lang]);
  group.hidden = !exists || !lang;
  if (group.hidden) return;
  if (shown !== progressShown) {
    progressShown = null;
    $("#progress-note").textContent = "Reading the story…";
    $("#progress-list").replaceChildren();
  }
  let progress;
  try {
    progress = await invoke("save_progress", { profile: profile(), lang });
  } catch (e) {
    if (asked !== progressAsked) return;
    progressShown = null;
    $("#progress-note").textContent = String(e);
    $("#progress-list").replaceChildren();
    return;
  }
  if (asked !== progressAsked) return;
  if (!progress) {
    group.hidden = true;
    return;
  }
  const pieces = progress.pieces;
  const total = (list, key) => list.reduce((n, piece) => n + piece[key], 0);
  // rounded down, so 100% means every line
  const percent = (got, of) => (of ? Math.floor((got * 100) / of) : 0);
  $("#progress-note").textContent =
    `${percent(total(pieces, "read"), total(pieces, "lines"))}% of the story read.`;

  const rows = [heading("Episodes")];
  pieces.slice(0, 8).forEach((piece, i) => {
    const locked = piece.state === 0;
    const value = locked ? "Locked" : `${percent(piece.read, piece.lines)}%${piece.state >= 3 ? " · finished" : ""}`;
    rows.push(meter(`Episode ${i + 1}`, EPISODES[i], piece.read / piece.lines, value, locked));
  });
  rows.push(heading("Other stories"));
  for (const [name, first, count] of SIDE_TABS) {
    const list = pieces.slice(first, first + count);
    const open = list.some((piece) => piece.state >= 1);
    const finished = list.filter((piece) => piece.state >= 3).length;
    const value = open ? `${finished} of ${count} finished` : "Locked";
    rows.push(meter(name, null, total(list, "read") / total(list, "lines"), value, !open));
  }
  rows.push(heading("Galleries"));
  for (const [name, count] of [["Pictures", progress.pictures], ["Music", progress.music], ["Movies", progress.movies]]) {
    rows.push(meter(name, null, count.got / count.of, `${count.got} of ${count.of}`, false));
  }
  $("#progress-list").replaceChildren(...rows);
  progressShown = shown;
}

let saveExists = false;

async function loadSaves() {
  const saves = await invoke("saves_state", { profile: profile() });
  savesFolder = saves.folder;
  saveExists = saves.exists;
  loadProgress(saves.exists);
  $("#save-summary").textContent = saves.exists ? describe(saves.current) : "No save yet. It appears once you play.";
  $("#save-export").disabled = $("#save-backup").disabled = !saves.exists;
  $("#save-slots").replaceChildren(...(saves.current?.slots ?? []).map((slot) => {
    const li = document.createElement("li");
    const b = document.createElement("b");
    b.textContent = slot.number == null ? "Auto" : `Slot ${slot.number}`;
    li.append(b, slot.date);
    return li;
  }));

  const list = $("#backup-list");
  list.replaceChildren(...saves.backups.map((backup) => {
    const card = document.createElement("div");
    card.className = "card";
    const title = document.createElement("h4");
    title.textContent = backup.made;
    if (backup.auto) {
      const tag = document.createElement("small");
      tag.className = "auto";
      tag.textContent = " · automatic";
      title.append(tag);
    }
    const text = document.createElement("p");
    text.textContent = describe(backup.summary);
    const side = document.createElement("div");
    side.className = "card-side row";
    const button = (label, action) => {
      const b = document.createElement("button");
      b.className = "btn ghost small";
      b.textContent = label;
      b.addEventListener("click", action);
      return b;
    };
    side.append(
      button("Restore", () => restoreBackup(backup)),
      button("Export…", () => exportSave(backup.name)),
      button("Delete", () => deleteBackup(backup)),
    );
    card.append(title, side, text);
    return card;
  }));
  if (!saves.backups.length) {
    const none = document.createElement("p");
    none.className = "note";
    none.textContent = "No backups yet.";
    list.append(none);
  }
}

// runs `action`, says `done` (or done(result)) or the error, and shows the new state
async function savesAction(action, done) {
  const msg = $("#saves-msg");
  try {
    const result = await action();
    say(msg, typeof done === "function" ? done(result) : done, "ok");
  } catch (e) {
    say(msg, String(e), "error");
  }
  loadTitle(); // an imported or restored save may be further on, or not as far
  await loadSaves();
}

async function restoreBackup(backup) {
  const sure = await dialog.ask(`Replace your save with the backup from ${backup.made}?\n\nYour current save is backed up first.`,
    { title: "Restore backup", kind: "warning", okLabel: "Restore", cancelLabel: "Cancel" });
  if (sure) savesAction(() => invoke("restore_save", { profile: profile(), name: backup.name }), "Backup restored.");
}

async function deleteBackup(backup) {
  const sure = await dialog.ask(`Delete the backup from ${backup.made}? This cannot be undone.`,
    { title: "Delete backup", kind: "warning", okLabel: "Delete", cancelLabel: "Cancel" });
  if (sure) savesAction(() => invoke("delete_backup", { profile: profile(), name: backup.name }), "Backup deleted.");
}

async function exportSave(name = null) {
  const to = await pickFile({ title: "Export the save", defaultPath: "SAVEDATA" }, true);
  if (to) savesAction(() => invoke("export_save", { profile: profile(), name, to }), "Exported.");
}

$("#save-backup").addEventListener("click", () => savesAction(() => invoke("back_up_save", { profile: profile() }),
  (made) => (made ? "Backed up." : "Nothing changed since the last backup.")));
$("#save-export").addEventListener("click", () => exportSave());
$("#import-save").addEventListener("click", async () => {
  const file = await pickFile({ title: "Choose a SAVEDATA file" });
  if (file) savesAction(() => invoke("import_save", { profile: profile(), file }), "Save imported. The old one is in the backups.");
});
$("#saves-open").addEventListener("click", () =>
  opener.revealItemInDir(savesFolder).catch((e) => say($("#saves-msg"), String(e), "error")));
// the game may have saved meanwhile (or switched Android's graphics.txt after Vulkan failed)
window.addEventListener("focus", () => {
  if (!state?.data_ready) return;
  if (ANDROID && !IOS) refresh();
  loadProfiles();
  loadTitle();
  if (!$("#view-saves").hidden) loadSaves();
});

// --- Mods ---

let modList = [];

async function loadMods() {
  modList = await invoke("mods_list");
  const list = $("#mod-list");
  list.replaceChildren(...modList.map((mod, i) => {
    const card = document.createElement("div");
    card.className = "card mod" + (mod.on ? "" : " off");
    const title = document.createElement("h4");
    title.textContent = mod.name;
    if (mod.version) {
      const version = document.createElement("small");
      version.className = "auto";
      version.textContent = ` ${mod.version}`;
      title.append(version);
    }
    const about = document.createElement("p");
    const files = `${mod.files} file${mod.files === 1 ? "" : "s"}`;
    about.textContent = [mod.author && `By ${mod.author}`, files].filter(Boolean).join(" · ");
    const lines = [about];
    if (mod.description) {
      const text = document.createElement("p");
      text.textContent = mod.description;
      lines.push(text);
    }
    if (mod.story) {
      const names = mod.story.map((id) => {
        const lang = LANGS.find((l) => l.id === id);
        return lang ? (lang.id === "ja" ? lang.name : lang.variant) : id;
      });
      const story = document.createElement("p");
      story.textContent = names.length ? `Changes the story · for ${names.join(", ")}` : "Changes the story";
      lines.push(story);
    }
    for (const warning of [
      mod.covered_by.length && `Some of its files are replaced by ${mod.covered_by.join(", ")}, above it.`,
      mod.story && !mod.story.length && !mod.problem
        && "Its story changes were made for a script none of your languages has, so the game skips them.",
      mod.problem,
    ].filter(Boolean)) {
      const p = document.createElement("p");
      p.className = "warn";
      p.textContent = warning;
      lines.push(p);
    }

    const side = document.createElement("div");
    side.className = "card-side row";
    const toggle = document.createElement("label");
    toggle.className = "switch";
    const box = document.createElement("input");
    box.type = "checkbox";
    box.checked = mod.on;
    box.setAttribute("aria-label", `Use ${mod.name}`);
    box.addEventListener("change", () => {
      mod.on = box.checked;
      modsAction(saveMods, "");
    });
    const track = document.createElement("span");
    track.className = "switch-track";
    track.setAttribute("aria-hidden", "true");
    toggle.append(box, track);
    const button = (label, title, action, disabled = false) => {
      const b = document.createElement("button");
      b.className = "btn ghost small";
      b.textContent = label;
      b.title = title;
      b.setAttribute("aria-label", title);
      b.disabled = disabled;
      b.addEventListener("click", action);
      return b;
    };
    side.append(
      toggle,
      button("↑", "Move up", () => moveMod(i, -1), i === 0),
      button("↓", "Move down", () => moveMod(i, 1), i === modList.length - 1),
      button("Remove", `Remove ${mod.name}`, () => removeMod(mod)),
    );
    card.append(title, side, ...lines);
    return card;
  }));
  if (!modList.length) {
    const none = document.createElement("p");
    none.className = "note";
    none.textContent = ANDROID ? "No mods yet. Add one from a .zip." : "No mods yet. Add one from a folder or a .zip.";
    list.append(none);
  }
}

function saveMods() {
  return invoke("save_mods", { order: modList.map((m) => ({ id: m.id, on: m.on })) });
}

// runs `action`, says `done` (or done(result)) or the error, and shows the new list
async function modsAction(action, done) {
  const msg = $("#mods-msg");
  try {
    const result = await action();
    say(msg, typeof done === "function" ? done(result) : done, "ok");
  } catch (e) {
    say(msg, String(e), "error");
  }
  await loadMods();
}

function moveMod(i, by) {
  [modList[i], modList[i + by]] = [modList[i + by], modList[i]];
  modsAction(saveMods, "");
}

async function removeMod(mod) {
  const sure = await dialog.ask(`Remove the mod "${mod.name}"? Its files are deleted from the mods folder.`,
    { title: "Remove mod", kind: "warning", okLabel: "Remove", cancelLabel: "Cancel" });
  if (sure) modsAction(() => invoke("remove_mod", { id: mod.id }), `Removed ${mod.name}.`);
}

async function addMod(from) {
  if (!from) return;
  say($("#mods-msg"), "Adding…");
  return modsAction(() => invoke("add_mod", { from }), (id) => `Added ${id}.`);
}

$("#mod-add-folder").addEventListener("click", async () =>
  addMod(await dialog.open({ directory: true, title: "Choose the mod's folder" })));
$("#mod-add-zip").addEventListener("click", async () =>
  addMod(await pickFile({ title: "Choose the mod's .zip", filters: [{ name: "Zip archive", extensions: ["zip"] }] })));
$("#mods-open").addEventListener("click", () =>
  invoke("mods_folder").then((dir) => opener.revealItemInDir(dir)).catch((e) => say($("#mods-msg"), String(e), "error")));

// --- Launcher updates ---

let pendingUpdate = null;

// Android: the newest GitHub release if it is newer than this app (the changelog lists this version, newest first)
async function newerRelease() {
  const history = await invoke("version_history", { online: true });
  if (history.online_error) throw history.online_error;
  const newest = history.entries[0];
  return newest && newest.version !== history.installed ? newest : null;
}

// manual: say "up to date" or the error in `msg`; an automatic check's failure (offline, no release yet) stays silent
let lastUpdateCheck = 0;
async function checkAppUpdate(manual, msg = $("#app-update-msg")) {
  // a focus before get_state answers would check before `managed` is known; the startup check follows it
  if (!state || state.program.managed) return;
  lastUpdateCheck = Date.now();
  if (manual) say(msg, "Checking…");
  try {
    // iOS: AltStore or SideStore update the app
    const update = IOS ? null : ANDROID ? await newerRelease() : await updater.check();
    if (!update) {
      if (manual) say(msg, "You have the latest version.", "ok");
      return;
    }
    pendingUpdate = update;
    $("#update-title").textContent = `Open Catbox ${update.version}`;
    // one bullet per line: the notes come hard-wrapped from the changelog
    const notes = update.notes ?? (await invoke("release_notes", { body: update.body ?? "" }));
    $("#update-notes").textContent = notes.map((n) => `• ${plain(n)}`).join("\n");
    $("#update-banner").hidden = false;
    $("#update-now").hidden = false;
    if (manual) say(msg, `Version ${update.version} is available.`, "ok");
  } catch (e) {
    if (manual) say(msg, `Could not check for updates.\n${e}`, "error");
  }
}

for (const [button, msg] of [["#check-app-update", "#app-update-msg"], ["#history-check-update", "#history-update-msg"],
  ["#side-check-update", "#side-update-msg"]]) {
  $(button).addEventListener("click", async (e) => {
    e.target.disabled = true;
    await checkAppUpdate(true, $(msg));
    e.target.disabled = false;
  });
}

// while the launcher stays open: again every hour, and when its window comes back into focus after 10 minutes
const autoCheck = () => {
  if (!state?.program?.uninstall && !pendingUpdate && Date.now() - lastUpdateCheck > 10 * 60 * 1000) checkAppUpdate(false);
};
window.addEventListener("focus", autoCheck);
setInterval(autoCheck, 60 * 60 * 1000);

$("#update-later").addEventListener("click", () => { $("#update-banner").hidden = true; });

$("#update-now").addEventListener("click", async () => {
  const msg = $("#update-msg");
  if (ANDROID) {
    // the browser may already install apps (it installed this one); the APK is signed alike, so data and saves stay
    // shortcut: in a release's first minutes, before its workflow attaches the APK, this is a 404 page; try again later
    opener.openUrl(`https://github.com/vVKamiVv/Open-Catbox-Project/releases/download/v${pendingUpdate.version}/OpenCatbox.apk`);
    say(msg, "Open the APK when it has downloaded.", "ok");
    return;
  }
  const buttons = $$("#update-banner button");
  buttons.forEach((b) => (b.disabled = true));
  $("#update-progress").hidden = false;
  say(msg, "Downloading…");
  try {
    // downloads and checks the new version, starts it and closes this launcher; the new one opens by itself
    await invoke("install_update");
  } catch (e) {
    say(msg, `The update failed: ${e}`, "error");
    buttons.forEach((b) => (b.disabled = false));
  }
});

// --- Installing and uninstalling the launcher ---

$("#install-browse").addEventListener("click", async () => {
  const picked = await dialog.open({ directory: true, title: "Choose where to install Open Catbox" });
  if (!picked) return;
  // always a folder of its own, so uninstalling never has to touch anything else
  installDir = /[\\/]Open Catbox$/i.test(picked) ? picked : `${picked.replace(/[\\/]+$/, "")}\\Open Catbox`;
  render();
});

$("#install-start").addEventListener("click", async () => {
  const controls = $$("#install button, #install input");
  controls.forEach((c) => (c.disabled = true));
  $("#install-progress").hidden = false;
  say($("#install-msg"), "");
  try {
    // on success the installed copy starts and this window closes
    await invoke("install_program", { folder: installDir, menu: $("#install-menu").checked, desktop: $("#install-desktop").checked });
  } catch (e) {
    $("#install-progress").hidden = true;
    say($("#install-msg"), String(e), "error");
    controls.forEach((c) => (c.disabled = false));
  }
});

$("#open-uninstall").addEventListener("click", () => { showUninstall = true; render(); });

$("#uninstall-cancel").addEventListener("click", () => {
  if (state.program.uninstall) processApi.exit(0); // opened from Installed apps just for this
  showUninstall = false;
  render();
});

$("#uninstall-start").addEventListener("click", async () => {
  const controls = $$("#uninstall button, #uninstall input");
  controls.forEach((c) => (c.disabled = true));
  const msg = $("#uninstall-msg");
  say(msg, "Uninstalling…");
  try {
    await invoke("uninstall_program", { deleteData: $("#uninstall-data").checked });
    say(msg, "Open Catbox was removed. Farewell.", "ok");
    setTimeout(() => processApi.exit(0), 2000);
  } catch (e) {
    say(msg, String(e), "error");
    controls.forEach((c) => (c.disabled = false));
  }
});

// --- Version history ---

// markdown emphasis, code marks and links ([text](url) keeps the text), shown as plain text
const plain = (note) => note.replace(/\[([^\]]*)\]\([^)]*\)/g, "$1").replace(/\*\*?|`/g, "");

function renderHistory(history) {
  const list = $("#history-list");
  list.replaceChildren();
  for (const entry of history.entries) {
    const item = document.createElement("article");
    item.className = "release";
    const head = document.createElement("h4");
    head.textContent = `v${entry.version}`;
    if (entry.version === history.installed) {
      item.classList.add("current");
      const tag = document.createElement("span");
      tag.className = "tag";
      tag.textContent = "Installed";
      head.append(tag);
    }
    const date = document.createElement("small");
    date.textContent = entry.date;
    head.append(date);
    const ul = document.createElement("ul");
    for (const note of entry.notes) {
      const li = document.createElement("li");
      li.textContent = plain(note);
      ul.append(li);
    }
    item.append(head, ul);
    list.append(item);
  }
}

let historyLoaded = false;
async function loadHistory() {
  if (historyLoaded) return;
  historyLoaded = true;
  renderHistory(await invoke("version_history", { online: false }));
  const history = await invoke("version_history", { online: true });
  renderHistory(history);
  // offline only hides releases newer than this launcher, so a quiet note is enough
  if (history.online_error) say($("#history-msg"), "Could not check for newer releases.", "warn");
}

// --- Setup screen ---

const FILTERS = {
  base: [{ name: "Switch game (NSP, XCI, NUP)", extensions: ["nsp", "xci", "nup"] }, { name: "All files", extensions: ["*"] }],
  update: [{ name: "Switch package (NSP)", extensions: ["nsp"] }],
  prodKeys: [{ name: "Key file", extensions: ["keys", "txt"] }, { name: "All files", extensions: ["*"] }],
  titleKeys: [{ name: "Key file", extensions: ["keys", "txt"] }, { name: "All files", extensions: ["*"] }],
};

// "nsp", "xci" or "nup", read from the game file picked: a .nup needs no keys and holds its own update,
// an XCI needs title.keys only for an update NSP
let gameKind = null;
const fileRow = (key) => $(`[data-path="${key}"]`).closest(".file-row");
const used = (key) => !fileRow(key).hidden && picks[key];
function showFileRows() {
  const nup = gameKind === "nup";
  fileRow("update").hidden = fileRow("prodKeys").hidden = nup;
  fileRow("titleKeys").hidden = nup || (gameKind === "xci" && !picks.update);
}

$$("[data-pick]").forEach((btn) => btn.addEventListener("click", async () => {
  const key = btn.dataset.pick;
  const path = await pickFile({ filters: FILTERS[key] });
  if (!path) return;
  picks[key] = path;
  const out = $(`[data-path="${key}"]`);
  out.textContent = path;
  out.title = path;
  out.classList.add("set");
  if (key === "base") gameKind = await invoke("game_kind", { path });
  showFileRows();
}));

$("#setup-cancel").addEventListener("click", () => { showSetup = false; render(); });

$("#setup-start").addEventListener("click", async () => {
  const msg = $("#setup-msg");
  const needsKeys = gameKind !== "nup";
  if (!picks.base || (needsKeys && !picks.prodKeys)) {
    say(msg, needsKeys ? "Choose your game and prod.keys." : "Choose your game.", "error");
    return;
  }
  if (ANDROID && !(await dialog.ask(
    "The game data takes about 11 GB on this device.\n\nUninstalling the app deletes it, and your saves with it. "
      + "Export saves you want to keep first (Saves tab).",
    { title: "Before setup", okLabel: "Continue", cancelLabel: "Cancel" }))) return;
  const controls = $$("#setup button");
  controls.forEach((b) => (b.disabled = true));
  $("#setup-progress").hidden = false;
  say(msg, "This takes a few minutes. Keep the launcher open.");
  try {
    const warnings = await invoke("run_setup", {
      base: picks.base, update: used("update") || null, prodKeys: used("prodKeys") || null, titleKeys: used("titleKeys") || null,
    });
    $("#setup-progress").hidden = true;
    say(msg, ["The game data is ready.", ...warnings].join("\n"), warnings.length ? "warn" : "ok");
    await refresh();
    setTimeout(() => { showSetup = false; render(); }, warnings.length ? 6000 : 1500);
  } catch (e) {
    $("#setup-progress").hidden = true;
    say(msg, String(e), "error");
  } finally {
    controls.forEach((b) => (b.disabled = false));
  }
});

// a folder that already holds data.rom (another PC, a backup, an earlier install): copied here or used where it is
let existing = null;

$("#existing-pick").addEventListener("click", async () => {
  const folder = await dialog.open({ directory: true, title: "Choose the folder with data.rom" });
  if (folder) checkExisting(folder);
});

async function checkExisting(folder) {
  const msg = $("#setup-msg");
  const controls = $$("#setup button");
  existing = null;
  $("#existing-choice").hidden = true;
  $("#existing-path").textContent = folder;
  $("#existing-path").title = folder;
  $("#existing-path").classList.add("set");
  controls.forEach((b) => (b.disabled = true));
  $("#setup-progress").hidden = false;
  say(msg, "Checking data.rom…");
  try {
    const known = await invoke("check_game_folder", { folder });
    existing = folder;
    say(msg, known ? "Game data OK." : "Unknown data.rom version. It may still work.",
      known ? "ok" : "warn");
    $("#existing-choice").hidden = false;
  } catch (e) {
    say(msg, String(e), "error");
  } finally {
    $("#setup-progress").hidden = true;
    controls.forEach((b) => (b.disabled = false));
  }
}

async function useExisting(copy) {
  const msg = $("#setup-msg");
  const controls = $$("#setup button");
  controls.forEach((b) => (b.disabled = true));
  $("#setup-progress").hidden = !copy;
  say(msg, copy ? "Copying the game data…" : "");
  try {
    await invoke("use_game_folder", { folder: existing, copy });
    say(msg, "The game data is ready.", "ok");
    await refresh();
    setTimeout(() => { showSetup = false; render(); }, 1500);
  } catch (e) {
    say(msg, String(e), "error");
  } finally {
    $("#setup-progress").hidden = true;
    controls.forEach((b) => (b.disabled = false));
  }
}

$("#existing-copy").addEventListener("click", () => useExisting(true));
$("#existing-use").addEventListener("click", () => useExisting(false));

// --- Moving in from %APPDATA% (first start of a portable home) ---

async function moveIn() {
  migrating = true;
  let said;
  try {
    said = await invoke("migrate");
  } catch (e) {
    said = [`Some settings could not be brought over: ${e}`];
  }
  migrating = false;
  $("#migrate").hidden = true;
  await refresh();
  if (said.length) {
    $("#notice-text").textContent = [`Your settings are now in ${state.home}.`, ...said].join("\n");
    $("#notice").hidden = false;
  }
}

$("#notice-ok").addEventListener("click", () => { $("#notice").hidden = true; });

// --- shared ---

listen("progress", ({ payload }) => {
  const percent = `${Math.round(payload.fraction * 100)}%`;
  if (payload.task === "install") {
    $("#install-progress .progress-label").textContent = `${payload.label}…`;
    $("#install-progress .bar span").style.width = percent;
    return;
  }
  if (payload.task === "app-update") {
    $("#update-progress span").style.width = percent;
    say($("#update-msg"), payload.fraction >= 1 ? "Installing… the launcher restarts by itself." : `Downloading… ${percent}`);
    return;
  }
  if (payload.task === "migrate") {
    if (!migrating) return;
    // only a copy across drives reports progress; a rename is done before anything would show
    $$(".screen").forEach((s) => (s.hidden = s.id !== "migrate"));
    $("#migrate-progress .progress-label").textContent = `${payload.label}… ${percent}`;
    $("#migrate-progress .bar span").style.width = percent;
    return;
  }
  if (payload.task === "move") {
    say($("#settings-msg"), `${payload.label}… ${percent}`);
    return;
  }
  if (payload.task === "setup") {
    $("#setup-progress .progress-label").textContent = `${payload.label}… ${percent}`;
    $("#setup-progress .bar span").style.width = percent;
    return;
  }
  if (!(payload.task in downloads)) return; // a late event after the download ended would leave it busy
  downloads[payload.task] = payload.fraction;
  $$(`[data-bar="${payload.task}"] span`).forEach((bar) => (bar.style.width = percent));
  $$(`[data-dl="${payload.task}"]`).forEach((btn) => (btn.textContent = `${payload.label} ${percent}`));
});

// --- Moving a save to another device (transfer.rs) ---

let sendWatch = null;

function stopWatchingSend() {
  clearInterval(sendWatch);
  sendWatch = null;
}

$("#send-save").addEventListener("click", async () => {
  const msg = $("#transfer-msg");
  say(msg, "");
  $("#receive-form").hidden = true;
  try {
    const offer = await invoke("send_save", { profile: profile() });
    $("#send-code").textContent = `${offer.code.slice(0, 3)} ${offer.code.slice(3)}`;
    $("#send-address").textContent = offer.address ? `If it is not found there, enter this address too: ${offer.address}` : "";
    $("#send-box").hidden = false;
    stopWatchingSend();
    const watch = (sendWatch = setInterval(async () => {
      const state = await invoke("send_status");
      // a poll still under way when a new offer started must not end that one's watch
      if (state === "waiting" || sendWatch !== watch) return;
      stopWatchingSend();
      $("#send-box").hidden = true;
      const [text, kind] = {
        sent: ["Sent.", "ok"],
        expired: ["Nothing received it within 5 minutes. Send again to try once more.", "error"],
        refused: ["Stopped after too many wrong codes. Send again for a new one.", "error"],
      }[state] ?? ["", ""];
      say(msg, text, kind);
    }, 1000));
  } catch (e) {
    say(msg, String(e), "error");
  }
});
$("#send-stop").addEventListener("click", () => invoke("stop_send"));

$("#receive-save").addEventListener("click", () => {
  invoke("stop_send");
  stopWatchingSend();
  $("#send-box").hidden = true;
  say($("#transfer-msg"), "");
  $("#receive-form").hidden = false;
  $("#receive-code").focus();
});
$("#receive-form [data-cancel]").addEventListener("click", () => ($("#receive-form").hidden = true));
$("#receive-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  const msg = $("#transfer-msg");
  say(msg, "Looking for the other device…");
  // one search at a time: a second would only find the offer already gone
  const button = $("#receive-form button:not([type])");
  button.disabled = true;
  let got;
  try {
    got = await invoke("receive_save", { code: $("#receive-code").value, address: $("#receive-address").value || null });
  } catch (err) {
    say(msg, String(err), "error");
    return;
  } finally {
    button.disabled = false;
  }
  say(msg, "");
  const question = saveExists
    ? `Replace ${profileName(profile())} with the save from the ${got.from}?\n\n${describe(got.summary)}\n\nYour current save is backed up first.`
    : `Use the save from the ${got.from} as ${profileName(profile())}?\n\n${describe(got.summary)}`;
  const sure = await dialog.ask(question,
    { title: "Receive save", kind: "warning", okLabel: saveExists ? "Replace" : "Use it", cancelLabel: "Cancel" });
  if (!sure) return;
  try {
    await invoke("accept_received", { profile: profile() });
    $("#receive-form").hidden = true;
    say(msg, saveExists ? "Received. Your old save is under Backups." : "Received.", "ok");
  } catch (err) {
    say(msg, String(err), "error");
  }
  await loadSaves();
  loadProfiles();
});

// --- Screenshots (screenshots.rs): the game's, newest first, as thumbnails; a tap shows one at full size ---

let shotsFolder = null;
let shotUrls = []; // the pictures' blob URLs, let go when the list is drawn again
let shownShot = null;

function blobUrl(bytes) {
  // the command's bytes come as an ArrayBuffer or, depending on the platform's IPC, as an array of numbers
  const url = URL.createObjectURL(new Blob([new Uint8Array(bytes)]));
  shotUrls.push(url);
  return url;
}

async function loadShots() {
  let names;
  try {
    [shotsFolder, names] = await invoke("screenshots_list");
  } catch (e) {
    say($("#shots-msg"), String(e), "error");
    return;
  }
  shotUrls.forEach((url) => URL.revokeObjectURL(url));
  shotUrls = [];
  const list = $("#shot-list");
  list.replaceChildren(...names.map((name) => {
    const button = document.createElement("button");
    button.className = "shot";
    const img = document.createElement("img");
    img.alt = "";
    const label = document.createElement("span");
    label.textContent = name;
    button.append(img, label);
    invoke("screenshot_thumb", { name }).then((bytes) => (img.src = blobUrl(bytes))).catch(() => {});
    button.addEventListener("click", () => openShot(name));
    return button;
  }));
  if (!names.length) {
    const none = document.createElement("p");
    none.className = "note";
    none.textContent = "No screenshots yet.";
    list.append(none);
  }
}

async function openShot(name) {
  shownShot = name;
  const img = $("#shot-full");
  img.removeAttribute("src");
  img.alt = name;
  say($("#shot-msg"), "");
  $("#shot-viewer").hidden = false;
  try {
    const bytes = await invoke("screenshot_image", { name });
    if (shownShot === name) img.src = blobUrl(bytes);
  } catch (e) {
    closeShot();
    say($("#shots-msg"), String(e), "error");
  }
}

function closeShot() {
  shownShot = null;
  // the full-size picture is let go now, not when the list is next drawn
  const img = $("#shot-full");
  if (img.src) URL.revokeObjectURL(img.src);
  img.removeAttribute("src");
  $("#shot-viewer").hidden = true;
}

$("#shot-close").addEventListener("click", closeShot);
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && shownShot) closeShot();
});
$("#shot-delete").addEventListener("click", async () => {
  const name = shownShot;
  if (!name || !(await dialog.ask(`Delete the screenshot ${name}?`, { kind: "warning" }))) return;
  try {
    await invoke("delete_screenshot", { name });
    closeShot();
    loadShots();
  } catch (e) {
    say($("#shot-msg"), String(e), "error");
  }
});
// errors while the picture is open show under it, where they can be seen
$("#shot-share").addEventListener("click", () =>
  invoke("share_screenshot", { name: shownShot }).catch((e) => say($("#shot-msg"), String(e), "error")));
$("#shot-reveal").addEventListener("click", () =>
  opener.revealItemInDir(`${shotsFolder}/${shownShot}.png`).catch((e) => say($("#shot-msg"), String(e), "error")));
$("#shots-open").addEventListener("click", () =>
  opener.revealItemInDir(shotsFolder).catch((e) => say($("#shots-msg"), String(e), "error")));

$$(".nav button").forEach((btn) => btn.addEventListener("click", () => {
  $$(".nav button").forEach((b) => b.classList.toggle("active", b === btn));
  $$(".view").forEach((v) => (v.hidden = v.id !== `view-${btn.dataset.view}`));
  if (btn.dataset.view === "history") loadHistory();
  if (btn.dataset.view === "saves") loadSaves();
  if (btn.dataset.view === "screenshots") loadShots();
  if (btn.dataset.view === "mods") loadMods();
}));

// Enter on the Play page plays, unless a field, list or button has the key (the sidebar's buttons don't count: one
// keeps the focus after it opens Play)
document.addEventListener("keydown", (e) => {
  // a held key's repeats would click again while the story check runs, before Play is disabled
  if (e.key !== "Enter" || e.repeat || $("#main").hidden || $("#view-play").hidden) return;
  if (e.target.closest("input, select, textarea, button, a") && !e.target.closest(".nav")) return;
  e.preventDefault();
  $("#play").click();
});

// links open in the browser, never inside the launcher window
document.addEventListener("click", (e) => {
  const a = e.target.closest("a[href^='http']");
  if (!a) return;
  e.preventDefault();
  // Linux: from an AppImage, the plugin would start the browser with the packed libraries (open_link)
  if (/Linux/.test(navigator.userAgent) && !ANDROID) invoke("open_link", { url: a.href }).catch(console.error);
  else opener.openUrl(a.href);
});

// About: the licence texts (about 1 MB) load the first time they are opened
$("#notices").addEventListener("toggle", async (e) => {
  const pre = $("#notices-text");
  if (!e.target.open || pre.textContent) return;
  try {
    const r = await fetch("THIRD-PARTY-NOTICES.txt");
    if (!r.ok) throw new Error("HTTP " + r.status);
    pre.textContent = await r.text();
  } catch (err) {
    pre.textContent = "The licence texts could not be loaded: " + err;
  }
});

// iOS: files opened in the app from another (Files, Messages, Mail, AirDrop): a .zip is added as a mod, anything else
// imported as the save, once asked (launcher/src/ios.rs); they wait until the game is set up. One run at a time: the
// event and the page's start may both ask, and each file is asked about after the last is done
let opening = Promise.resolve();
function openFiles() {
  opening = opening.then(openQueued).catch((e) => console.error(e));
}
async function openQueued() {
  if (!IOS || !state?.data_ready) return;
  for (const file of await invoke("opened_files")) {
    const name = file.split("/").pop();
    if (/\.zip$/i.test(name)) {
      $('.nav button[data-view="mods"]').click();
      await addMod(file);
      continue;
    }
    $('.nav button[data-view="saves"]').click();
    // iOS offers any file: a save is SAVEDATA, maybe renamed by the copy, so a photo never replaces one
    if (/\.[a-z0-9]{1,5}$/i.test(name) && !/^SAVEDATA/i.test(name)) {
      say($("#saves-msg"), `"${name}" is not a save. Open a SAVEDATA file, or a mod's .zip.`, "error");
      continue;
    }
    const sure = await dialog.ask(`Import "${name}" as your save?\n\nYour current save is backed up first.`,
      { title: "Import save", kind: "warning", okLabel: "Import", cancelLabel: "Cancel" });
    if (sure) await savesAction(() => invoke("import_save", { profile: profile(), file }), "Save imported. The old one is in the backups.");
  }
}
if (IOS) listen("files-opened", openFiles);

window.__TAURI__.app.getVersion().then((v) => $$(".app-version").forEach((n) => (n.textContent = `v${v}`)));
// after DOMContentLoaded: music.js (loaded after this file) must have run before render() uses musicPlayer
document.addEventListener("DOMContentLoaded", () => invoke("get_state").then(async (first) => {
  state = first;
  if (first.migration && !first.program.uninstall) await moveIn();
  else render();
  if (state.data_ready) loadProfiles();
  loadTitle();
  if (state.program.update_error) {
    $("#update-title").textContent = "The update did not finish";
    say($("#update-msg"), state.program.update_error, "error");
    $("#update-now").hidden = true;
    $("#update-banner").hidden = false;
  }
  if (!state.program.uninstall) checkAppUpdate(false);
  openFiles();
}));
