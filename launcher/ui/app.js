// Launcher UI. Talks to the Rust side through Tauri commands (see src/main.rs). Its texts are in i18n.js.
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

// name, about, credits and the variants of ja and zh are keys of i18n.js; t() gives the English ones' names as they are
const LANGS = [
  {
    id: "en", name: "lang.english", variant: "Catbox English",
    repo: "https://github.com/andOlga/umineko-catbox-english",
    about: "lang.enAbout", credits: "lang.enCredits",
  },
  {
    id: "enx", name: "lang.english", variant: "Catbox X",
    repo: "https://github.com/Foxdear/umineko-catbox-X-english",
    about: "lang.enxAbout", credits: "lang.enxCredits",
  },
  {
    id: "ja", name: "lang.japanese", variant: "lang.original",
    about: "lang.jaAbout", credits: "lang.jaCredits",
  },
  {
    id: "zh", name: "lang.chinese", variant: "lang.zhVariant", local: true,
    website: "https://www.snsteam.club/download/saku/",
    about: ANDROID ? "lang.zhAboutPhone" : "lang.zhAbout", credits: "lang.zhCredits",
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

/** Shows a message: a text of i18n.js by its key (with its `vars`), or what the Rust side said */
function say(el, text, kind = "", vars = {}) {
  setText(el, () => (text in TEXTS ? t(text, vars) : said(text, kind)));
  el.className = `message ${kind}`;
}

async function refresh() {
  state = await invoke("get_state");
  followSettings();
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
  if (program.managed) say($("#app-update-msg"), "update.managed");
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
    row.innerHTML = `<input type="radio" name="lang"><span class="lang-name"><small></small></span>`;
    const input = $("input", row);
    input.value = lang.id;
    input.disabled = !installed;
    input.checked = lang.id === selected;
    $(".lang-name", row).prepend(`${t(lang.name)} `);
    $(".lang-name small", row).textContent = t(lang.variant);
    if (!installed && lang.local) {
      const btn = document.createElement("button");
      btn.className = "btn small primary";
      btn.textContent = t("lang.chooseEdition");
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
  $("#play").disabled = !selected || selected in downloads;
}

function installButton(lang, size = "", edition = lang.id) {
  const btn = document.createElement("button");
  btn.className = `btn ${size}`;
  if (lang.id === "ja") {
    btn.textContent = t(state.languages.ja ? "lang.setUpAgain" : "lang.setUp");
    btn.title = t("lang.jaNeeds");
    btn.addEventListener("click", (e) => { e.preventDefault(); showSetup = true; render(); });
    return btn;
  }
  const busy = lang.id in downloads;
  const version = state.languages[lang.id];
  const installed = !lang.local || edition === installedEdition(version) ? version : null;
  btn.textContent = t(busy ? "lang.downloading" : !installed ? "lang.download"
    : latest[lang.id] && latest[lang.id] !== installed ? "lang.update" : "lang.reinstall");
  btn.disabled = busy;
  btn.dataset.dl = lang.id;
  if (!installed) btn.classList.add("primary");
  btn.addEventListener("click", (e) => { e.preventDefault(); install(lang, null, edition); });
  return btn;
}

/** A translation installed from the player's own copy: its .zip, or (on a computer) a folder with it unpacked */
function localInstallButton(lang, folder) {
  const btn = document.createElement("button");
  btn.className = "btn small";
  const busy = lang.id in downloads;
  const installed = state.languages[lang.id];
  btn.textContent = t(busy ? "lang.installing" : folder ? "lang.fromFolder"
    : installed ? "lang.reinstallZip" : "lang.installZip");
  btn.disabled = busy;
  if (folder) btn.classList.add("pc-only");
  btn.addEventListener("click", async (e) => {
    e.preventDefault();
    try {
      const from = folder
        ? await dialog.open({ directory: true, title: t("lang.pickFolder") })
        : await pickFile({ title: t("lang.pickZip"), filters: [{ name: t("files.zip"), extensions: ["zip"] }] });
      if (from) await install(lang, from);
    } catch (err) {
      errors[lang.id] = String(err);
      renderCards();
    }
  });
  return btn;
}

function installedEdition(version) {
  if (/^Restored v\d/.test(version)) return "zh-restored";
  return /^Basic v\d/.test(version) ? "zh" : null;
}

function versionLabel(lang, version) {
  if (!lang.local) return version;
  return version.replace(/^(Basic|Restored)(?= v\d)/, () =>
    t(installedEdition(version) === "zh-restored" ? "lang.restored" : "lang.basic"));
}

let chosenEdition = null;

async function install(lang, from = null, edition = lang.id) {
  if (lang.id in downloads) return;
  downloads[lang.id] = 0;
  delete errors[lang.id];
  render();
  try {
    await (from ? invoke("install_language_from", { id: lang.id, from }) : invoke("install_language", { id: edition }));
    delete latest[lang.id];
    if (lang.local) chosenEdition = null;
  } catch (e) {
    errors[lang.id] = String(e);
  } finally {
    delete downloads[lang.id];
    await refresh();
  }
}

$("#play").addEventListener("click", async () => {
  const lang = selectedLanguage();
  if (!lang || lang in downloads) return;
  const msg = $("#play-msg");
  // a save played with other story mods may open its bookmarks in the wrong place
  const warning = await invoke("story_check", { lang }).catch(() => null);
  if (warning && !(await dialog.ask(said(warning), {
    title: t("play.modsChanged"), kind: "warning", okLabel: t("play.anyway"), cancelLabel: t("common.cancel"),
  }))) return;
  try {
    if (lang in downloads || lang !== selectedLanguage()) return;
    $("#play").disabled = true;
    await invoke("launch", { lang });
    say(msg, "play.starting", "ok");
    musicPlayer.gameStarted();
    setTimeout(() => say(msg, ""), 5000);
  } catch (e) {
    say(msg, String(e), "error");
  } finally {
    setTimeout(renderPicker, 3000);
  }
});

// --- Languages view ---

function renderCards() {
  const box = $("#lang-cards");
  box.replaceChildren();
  for (const lang of LANGS) {
    const card = document.createElement("article");
    card.className = "card";
    card.innerHTML = `<h4><small></small></h4><p class="about"></p><p class="credits"></p>
      <div class="card-side"><div class="status"></div></div>`;
    $("h4", card).prepend(`${t(lang.variant)} `);
    $("h4 small", card).textContent = t(lang.name);
    $(".about", card).textContent = t(lang.about);
    $(".credits", card).textContent = t(lang.credits) + " ";
    if (lang.repo || lang.website) {
      const a = document.createElement("a");
      a.href = lang.repo ?? lang.website;
      a.textContent = t(lang.repo ? "lang.repository" : "lang.website");
      $(".credits", card).append(a);
    }
    const installed = state.languages[lang.id];
    const status = $(".status", card);
    status.textContent = errors[lang.id] ? said(errors[lang.id], "error")
      : installed ? t("lang.installed", { version: versionLabel(lang, installed) }) : t("lang.notInstalled");
    status.classList.toggle("installed", !!installed && !errors[lang.id]);
    const newest = latest[lang.id];
    if (newest && installed) {
      const news = newest === installed ? t("lang.upToDate") : t("lang.available", { version: versionLabel(lang, newest) });
      status.textContent += ` · ${news}`;
    }
    const side = $(".card-side", card);
    if (lang.local) {
      const choice = document.createElement("select");
      choice.setAttribute("aria-label", t("lang.chooseEdition"));
      choice.add(new Option(t("lang.basic"), "zh"));
      choice.add(new Option(t("lang.restored"), "zh-restored"));
      choice.value = chosenEdition ?? installedEdition(installed) ?? "zh";
      choice.disabled = lang.id in downloads;
      choice.addEventListener("change", () => {
        chosenEdition = choice.value;
        renderCards();
        $("#lang-cards select").focus();
      });
      side.append(choice, installButton(lang, "small", choice.value), localInstallButton(lang, false));
      if (!ANDROID) side.append(localInstallButton(lang, true));
    } else {
      side.append(installButton(lang, "small"));
    }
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
  setText(e.target, () => t("common.checking"));
  const results = await invoke("check_updates");
  results.forEach(([id, r]) => {
    if (r.Ok) { latest[id] = r.Ok.tag; delete errors[id]; }
    else { delete latest[id]; errors[id] = r.Err; }
  });
  e.target.disabled = false;
  setText(e.target, () => t("common.checkUpdates"));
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
  $("#title-note").textContent = t(titleReached === null ? "settings.titleNoteEmpty" : "settings.titleNote");
  if (titleReached === null) return picks.replaceChildren();
  const picked = state.settings.title_picture;
  const choose = (row) => {
    state.settings.title_picture = row;
    saveSettings();
  };
  const auto = document.createElement("button");
  auto.className = `title-pick auto${picked == null || picked > titleReached ? " chosen" : ""}`;
  auto.textContent = t("settings.followSave");
  auto.addEventListener("click", () => choose(null));
  const rows = Array.from({ length: titleReached + 1 }, (_, row) => {
    const btn = document.createElement("button");
    btn.className = `title-pick${picked === row ? " chosen" : ""}`;
    btn.setAttribute("aria-label", t("settings.titlePictureN", { n: row + 1 }));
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
  const language = state.settings.ui_language;
  for (const select of $$(".ui-language")) select.value = UI_LANGUAGES.includes(language) ? language : "auto";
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

// the launcher's own language, in Settings and on the setup screen: everything is drawn again in it at once
for (const select of $$(".ui-language")) {
  select.addEventListener("change", async () => {
    state.settings.ui_language = select.value === "auto" ? null : select.value;
    if (setLanguage(state.settings.ui_language)) redraw();
    renderSettings();
    try {
      await invoke("save_settings", { settings: state.settings });
    } catch (e) {
      say($(select.closest("#setup") ? "#setup-msg" : "#settings-msg"), String(e), "error");
    }
  });
}

/** Puts the launcher in the settings' language before the rest is drawn; the music player may already be */
function followSettings() {
  if (setLanguage(state.settings.ui_language)) musicPlayer.redraw();
}

/** Draws what the scripts made again, in the language just set; setLanguage did the rest */
function redraw() {
  render();
  renderTitlePicks();
  if (state.data_ready) loadProfiles();
  for (const view of openedViews) VIEWS[view]?.();
  if (shownHistory) renderHistory(shownHistory);
  musicPlayer.redraw();
}

$("#move-data").addEventListener("click", async () => {
  const target = await dialog.open({ directory: true, title: t("settings.movePick") });
  if (!target) return;
  const msg = $("#settings-msg");
  say(msg, "settings.moving");
  try {
    await invoke("move_data_dir", { target });
    say(msg, "settings.moved", "ok");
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
  return h ? t("time.hours", { h, m }) : t("time.minutes", { m });
}

// "12 saves · 34 h 5 min played · last saved 2026-11-07 22:41"
function describe(summary) {
  if (!summary) return t("saves.unreadable");
  const count = summary.slots.filter((s) => s.number != null).length;
  const last = summary.slots.map((s) => s.date).sort().pop();
  return [
    t(count === 1 ? "saves.countOne" : "saves.countMany", { count }),
    t("saves.played", { time: played(summary.play_seconds) }),
    last && t("saves.lastSaved", { date: last }),
  ].filter(Boolean).join(" · ");
}

let savesFolder = null;
let profiles = [];
const NEW_SAVE = "\u0000new"; // the "New save…" entry; no save can have this name
const profile = () => state.settings.save_profile ?? null;
const profileName = (name) => name ?? t("saves.main");

// both pickers (Play and Saves): every save with its play time, then "New save…"
async function loadProfiles() {
  profiles = await invoke("save_profiles");
  if (profile() !== null && !profiles.some((p) => p.name === profile())) state.settings.save_profile = null;
  for (const select of $$(".profile-select")) {
    // a new save still being named stays picked, as its form stays open
    const naming = select.value === NEW_SAVE && !$(`#${select.dataset.newForm}`).hidden;
    select.replaceChildren(
      ...profiles.map(({ name, summary }) => new Option(
        `${profileName(name)} · ${summary ? played(summary.play_seconds) : t("saves.notStarted")}`, name ?? "")),
      new Option(t("saves.newSave"), NEW_SAVE),
    );
    select.value = naming ? NEW_SAVE : profile() ?? "";
  }
  $("#profile-rename").hidden = $("#profile-delete").hidden = profile() === null;
  renderGreeting();
}

// Play's line about the picked save, said in the game's message window
function renderGreeting() {
  const picked = profiles.find((p) => p.name === profile())?.summary;
  const last = picked?.slots.map((s) => s.date).sort().pop();
  const name = profile();
  setText($("#play-greeting"), () => t(!picked ? "play.new" : last ? "play.begunOn" : "play.begun", {
    who: name === null ? t("play.mainSave") : t("play.namedSave", { name }),
    time: picked && played(picked.play_seconds),
    date: last?.replaceAll("-", "\u2011"), // kept on one line: Chinese breaks anywhere else
  }));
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
    if (select.value === NEW_SAVE) openForm(form, t("saves.defaultName", { n: profiles.length + 1 }));
    else pickProfile(select.value || null);
  });
  nameForm(form, async (name) => {
    try {
      const made = await invoke("create_profile", { name });
      form.hidden = true; // named: the lists, drawn again now, pick it
      say(msg, "saves.created", "ok", { name: made });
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
    say($("#saves-msg"), "saves.renamed", "ok");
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
  const sure = await dialog.ask(t("saves.deleteSaveAsk", { name }),
    { title: t("saves.deleteSave"), kind: "warning", okLabel: t("common.delete"), cancelLabel: t("common.cancel") });
  if (!sure) return;
  try {
    await invoke("delete_profile", { name });
    say($("#saves-msg"), "saves.deleteSaveDone", "ok", { name });
  } catch (e) {
    say($("#saves-msg"), String(e), "error");
  }
  await refresh();
  loadSaves();
});

// The scenario select's other tabs and the episodes' titles, as its pictures name them (the order is progress.rs's)
const SIDE_TABS = [
  ["progress.teaParty", 8, 8], ["????", 16, 8], ["progress.tsubasa", 24, 20], ["progress.hane", 44, 2],
  ["progress.saku", 46, 2],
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
// the save and languages on show, kept while the same one reloads (on each focus) so the page does not jump
let progressShown = null;
async function loadProgress(exists) {
  const asked = ++progressAsked;
  const group = $("#progress-group");
  const lang = selectedLanguage();
  const shown = JSON.stringify([profile(), lang, uiLanguage]);
  group.hidden = !exists || !lang;
  if (group.hidden) return;
  if (shown !== progressShown) {
    progressShown = null;
    $("#progress-note").textContent = t("progress.reading");
    $("#progress-list").replaceChildren();
  }
  let progress;
  try {
    progress = await invoke("save_progress", { profile: profile(), lang });
  } catch (e) {
    if (asked !== progressAsked) return;
    progressShown = null;
    $("#progress-note").textContent = said(e, "error");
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
    t("progress.read", { percent: percent(total(pieces, "read"), total(pieces, "lines")) });

  const rows = [heading(t("progress.episodes"))];
  pieces.slice(0, 8).forEach((piece, i) => {
    const locked = piece.state === 0;
    const value = locked ? t("progress.locked")
      : `${percent(piece.read, piece.lines)}%${piece.state >= 3 ? ` · ${t("progress.finished")}` : ""}`;
    rows.push(meter(t("progress.episode", { n: i + 1 }), EPISODES[i], piece.read / piece.lines, value, locked));
  });
  rows.push(heading(t("progress.others")));
  for (const [name, first, count] of SIDE_TABS) {
    const list = pieces.slice(first, first + count);
    const open = list.some((piece) => piece.state >= 1);
    const finished = list.filter((piece) => piece.state >= 3).length;
    const value = open ? t("progress.finishedOf", { got: finished, count }) : t("progress.locked");
    rows.push(meter(t(name), null, total(list, "read") / total(list, "lines"), value, !open));
  }
  rows.push(heading(t("progress.galleries")));
  for (const [name, { got, of }] of [["progress.pictures", progress.pictures], ["progress.music", progress.music],
    ["progress.movies", progress.movies]]) {
    rows.push(meter(t(name), null, got / of, t("progress.of", { got, count: of }), false));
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
  $("#save-summary").textContent = saves.exists ? describe(saves.current) : t("saves.noSave");
  $("#save-export").disabled = $("#save-backup").disabled = !saves.exists;
  $("#save-slots").replaceChildren(...(saves.current?.slots ?? []).map((slot) => {
    const li = document.createElement("li");
    const b = document.createElement("b");
    b.textContent = slot.number == null ? t("saves.auto") : t("saves.slot", { n: slot.number });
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
      tag.textContent = ` · ${t("saves.automatic")}`;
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
      button(t("saves.restore"), () => restoreBackup(backup)),
      button(t("saves.export"), () => exportSave(backup.name)),
      button(t("common.delete"), () => deleteBackup(backup)),
    );
    card.append(title, side, text);
    return card;
  }));
  if (!saves.backups.length) {
    const none = document.createElement("p");
    none.className = "note";
    none.textContent = t("saves.noBackups");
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
  const sure = await dialog.ask(t("saves.restoreAsk", { date: backup.made }),
    { title: t("saves.restoreTitle"), kind: "warning", okLabel: t("saves.restore"), cancelLabel: t("common.cancel") });
  if (sure) savesAction(() => invoke("restore_save", { profile: profile(), name: backup.name }), "saves.restored");
}

async function deleteBackup(backup) {
  const sure = await dialog.ask(t("saves.deleteBackupAsk", { date: backup.made }),
    { title: t("saves.deleteBackup"), kind: "warning", okLabel: t("common.delete"), cancelLabel: t("common.cancel") });
  if (!sure) return;
  savesAction(() => invoke("delete_backup", { profile: profile(), name: backup.name }), "saves.deleteBackupDone");
}

async function exportSave(name = null) {
  const to = await pickFile({ title: t("saves.exportTitle"), defaultPath: "SAVEDATA" }, true);
  if (to) savesAction(() => invoke("export_save", { profile: profile(), name, to }), "saves.exported");
}

$("#save-backup").addEventListener("click", () => savesAction(() => invoke("back_up_save", { profile: profile() }),
  (made) => (made ? "saves.backedUp" : "saves.nothingNew")));
$("#save-export").addEventListener("click", () => exportSave());
$("#import-save").addEventListener("click", async () => {
  const file = await pickFile({ title: t("saves.importPick") });
  if (file) savesAction(() => invoke("import_save", { profile: profile(), file }), "saves.imported");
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
    const files = t(mod.files === 1 ? "mods.fileOne" : "mods.fileMany", { count: mod.files });
    about.textContent = [mod.author && t("mods.author", { name: mod.author }), files].filter(Boolean).join(" · ");
    const lines = [about];
    if (mod.description) {
      const text = document.createElement("p");
      text.textContent = mod.description;
      lines.push(text);
    }
    if (mod.story) {
      const names = mod.story.map((id) => {
        const lang = LANGS.find((l) => l.id === id);
        return lang ? t(lang.id === "ja" ? lang.name : lang.variant) : id;
      });
      const story = document.createElement("p");
      story.textContent = names.length ? t("mods.storyFor", { names: names.join(", ") }) : t("mods.story");
      lines.push(story);
    }
    for (const warning of [
      mod.covered_by.length && t("mods.covered", { names: mod.covered_by.join(", ") }),
      mod.story && !mod.story.length && !mod.problem && t("mods.storySkipped"),
      mod.problem && said(mod.problem),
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
    box.setAttribute("aria-label", t("mods.use", { name: mod.name }));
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
      button("↑", t("mods.up"), () => moveMod(i, -1), i === 0),
      button("↓", t("mods.down"), () => moveMod(i, 1), i === modList.length - 1),
      button(t("mods.remove"), t("mods.removeName", { name: mod.name }), () => removeMod(mod)),
    );
    card.append(title, side, ...lines);
    return card;
  }));
  if (!modList.length) {
    const none = document.createElement("p");
    none.className = "note";
    none.textContent = t(ANDROID ? "mods.nonePhone" : "mods.none");
    list.append(none);
  }
}

function saveMods() {
  return invoke("save_mods", { order: modList.map((m) => ({ id: m.id, on: m.on })) });
}

// runs `action`, says `done` (with the name of the mod it was about) or the error, and shows the new list
async function modsAction(action, done, name) {
  const msg = $("#mods-msg");
  try {
    const result = await action();
    say(msg, done, "ok", { name: name ?? result });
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
  const sure = await dialog.ask(t("mods.removeAsk", { name: mod.name }),
    { title: t("mods.removeTitle"), kind: "warning", okLabel: t("mods.remove"), cancelLabel: t("common.cancel") });
  if (sure) modsAction(() => invoke("remove_mod", { id: mod.id }), "mods.removed", mod.name);
}

async function addMod(from) {
  if (!from) return;
  say($("#mods-msg"), "mods.adding");
  return modsAction(() => invoke("add_mod", { from }), "mods.added");
}

$("#mod-add-folder").addEventListener("click", async () =>
  addMod(await dialog.open({ directory: true, title: t("mods.pickFolder") })));
$("#mod-add-zip").addEventListener("click", async () =>
  addMod(await pickFile({ title: t("mods.pickZip"), filters: [{ name: t("files.zip"), extensions: ["zip"] }] })));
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
  if (manual) say(msg, "common.checking");
  try {
    // iOS: AltStore or SideStore update the app
    const update = IOS ? null : ANDROID ? await newerRelease() : await updater.check();
    if (!update) {
      if (manual) say(msg, "update.latest", "ok");
      return;
    }
    pendingUpdate = update;
    setText($("#update-title"), () => `Open Catbox ${update.version}`);
    // one bullet per line: the notes come hard-wrapped from the changelog
    const notes = update.notes ?? (await invoke("release_notes", { body: update.body ?? "" }));
    $("#update-notes").textContent = notes.map((n) => `• ${plain(n)}`).join("\n");
    $("#update-banner").hidden = false;
    $("#update-now").hidden = false;
    if (manual) say(msg, "update.available", "ok", { version: update.version });
  } catch (e) {
    if (manual) say(msg, "update.checkFailed", "error", { error: () => said(e) });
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
    say(msg, "update.apk", "ok");
    return;
  }
  const buttons = $$("#update-banner button");
  buttons.forEach((b) => (b.disabled = true));
  $("#update-progress").hidden = false;
  say(msg, "update.downloading");
  try {
    // downloads and checks the new version, starts it and closes this launcher; the new one opens by itself
    await invoke("install_update");
  } catch (e) {
    say(msg, "update.failed", "error", { error: () => said(e) });
    buttons.forEach((b) => (b.disabled = false));
  }
});

// --- Installing and uninstalling the launcher ---

$("#install-browse").addEventListener("click", async () => {
  const picked = await dialog.open({ directory: true, title: t("install.pick") });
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
  say(msg, "uninstall.working");
  try {
    await invoke("uninstall_program", { deleteData: $("#uninstall-data").checked });
    say(msg, "uninstall.done", "ok");
    setTimeout(() => processApi.exit(0), 2000);
  } catch (e) {
    say(msg, String(e), "error");
    controls.forEach((c) => (c.disabled = false));
  }
});

// --- Version history ---

// markdown emphasis, code marks and links ([text](url) keeps the text), shown as plain text
const plain = (note) => note.replace(/\[([^\]]*)\]\([^)]*\)/g, "$1").replace(/\*\*?|`/g, "");

let shownHistory = null;
function renderHistory(history) {
  shownHistory = history;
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
      tag.textContent = t("history.installed");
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
  if (history.online_error) say($("#history-msg"), "history.offline", "warn");
}

// --- Setup screen ---

const FILTERS = {
  base: [{ name: "files.game", extensions: ["nsp", "xci", "nup"] }, { name: "files.all", extensions: ["*"] }],
  update: [{ name: "files.update", extensions: ["nsp"] }],
  prodKeys: [{ name: "files.keys", extensions: ["keys", "txt"] }, { name: "files.all", extensions: ["*"] }],
  titleKeys: [{ name: "files.keys", extensions: ["keys", "txt"] }, { name: "files.all", extensions: ["*"] }],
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
  const path = await pickFile({ filters: FILTERS[key].map((f) => ({ ...f, name: t(f.name) })) });
  if (!path) return;
  picks[key] = path;
  const out = $(`[data-path="${key}"]`);
  setText(out, () => path);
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
    say(msg, needsKeys ? "setup.chooseGameAndKeys" : "setup.chooseGame", "error");
    return;
  }
  if (ANDROID && !(await dialog.ask(t("setup.space"),
    { title: t("setup.spaceTitle"), okLabel: t("setup.continue"), cancelLabel: t("common.cancel") }))) return;
  const controls = $$("#setup button");
  controls.forEach((b) => (b.disabled = true));
  $("#setup-progress").hidden = false;
  say(msg, "setup.working");
  try {
    const warnings = await invoke("run_setup", {
      base: picks.base, update: used("update") || null, prodKeys: used("prodKeys") || null, titleKeys: used("titleKeys") || null,
    });
    $("#setup-progress").hidden = true;
    const more = () => warnings.map((warning) => said(warning)).join("\n");
    say(msg, warnings.length ? "setup.readyBut" : "setup.ready", warnings.length ? "warn" : "ok", { warnings: more });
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
  const folder = await dialog.open({ directory: true, title: t("setup.pickExisting") });
  if (folder) checkExisting(folder);
});

async function checkExisting(folder) {
  const msg = $("#setup-msg");
  const controls = $$("#setup button");
  existing = null;
  $("#existing-choice").hidden = true;
  setText($("#existing-path"), () => folder);
  $("#existing-path").title = folder;
  $("#existing-path").classList.add("set");
  controls.forEach((b) => (b.disabled = true));
  $("#setup-progress").hidden = false;
  say(msg, "setup.checking");
  try {
    const known = await invoke("check_game_folder", { folder });
    existing = folder;
    say(msg, known ? "setup.known" : "setup.unknown", known ? "ok" : "warn");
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
  say(msg, copy ? "setup.copying" : "");
  try {
    await invoke("use_game_folder", { folder: existing, copy });
    say(msg, "setup.ready", "ok");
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
  let notes; // each as a function, which gives it in the language then
  try {
    notes = (await invoke("migrate")).map((note) => () => said(note));
  } catch (e) {
    notes = [() => t("migrate.failed", { error: () => said(e) })];
  }
  migrating = false;
  $("#migrate").hidden = true;
  await refresh();
  if (notes.length) {
    const more = () => notes.map((note) => note()).join("\n");
    setText($("#notice-text"), () => t("notice.text", { home: state.home, more }));
    $("#notice").hidden = false;
  }
}

$("#notice-ok").addEventListener("click", () => { $("#notice").hidden = true; });

// --- shared ---

listen("progress", ({ payload }) => {
  const percent = `${Math.round(payload.fraction * 100)}%`;
  const step = () => said(payload.label); // these follow the language, as no later event may come to write them again
  if (payload.task === "install") {
    setText($("#install-progress .progress-label"), () => `${step()}…`);
    $("#install-progress .bar span").style.width = percent;
    return;
  }
  if (payload.task === "app-update") {
    $("#update-progress span").style.width = percent;
    say($("#update-msg"), payload.fraction >= 1 ? "update.installing" : "update.percent", "", { percent });
    return;
  }
  if (payload.task === "migrate") {
    if (!migrating) return;
    // only a copy across drives reports progress; a rename is done before anything would show
    $$(".screen").forEach((s) => (s.hidden = s.id !== "migrate"));
    setText($("#migrate-progress .progress-label"), () => t("common.step", { step, percent }));
    $("#migrate-progress .bar span").style.width = percent;
    return;
  }
  if (payload.task === "move") {
    say($("#settings-msg"), "common.step", "", { step, percent });
    return;
  }
  if (payload.task === "setup") {
    setText($("#setup-progress .progress-label"), () => t("common.step", { step, percent }));
    $("#setup-progress .bar span").style.width = percent;
    return;
  }
  if (!(payload.task in downloads)) return; // a late event after the download ended would leave it busy
  downloads[payload.task] = payload.fraction;
  $$(`[data-bar="${payload.task}"] span`).forEach((bar) => (bar.style.width = percent));
  $$(`[data-dl="${payload.task}"]`).forEach((btn) => (btn.textContent = `${step()} ${percent}`));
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
    setText($("#send-address"), () => (offer.address ? t("transfer.manual", { address: offer.address }) : ""));
    $("#send-box").hidden = false;
    stopWatchingSend();
    const watch = (sendWatch = setInterval(async () => {
      const state = await invoke("send_status");
      // a poll still under way when a new offer started must not end that one's watch
      if (state === "waiting" || sendWatch !== watch) return;
      stopWatchingSend();
      $("#send-box").hidden = true;
      const [text, kind] = {
        sent: ["transfer.sent", "ok"],
        expired: ["transfer.expired", "error"],
        refused: ["transfer.refused", "error"],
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
  say(msg, "transfer.looking");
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
  const question = t(saveExists ? "transfer.replaceAsk" : "transfer.useAsk",
    { name: profileName(profile()), device: said(got.from), summary: describe(got.summary) });
  const sure = await dialog.ask(question, {
    title: t("transfer.titleReceive"), kind: "warning",
    okLabel: t(saveExists ? "transfer.replace" : "transfer.use"), cancelLabel: t("common.cancel"),
  });
  if (!sure) return;
  try {
    await invoke("accept_received", { profile: profile() });
    $("#receive-form").hidden = true;
    say(msg, saveExists ? "transfer.receivedOver" : "transfer.received", "ok");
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
    none.textContent = t("shots.none");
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
  if (!name || !(await dialog.ask(t("shots.delete", { name }), {
    title: t("shots.deleteTitle"), kind: "warning", okLabel: t("common.delete"), cancelLabel: t("common.cancel"),
  }))) return;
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

// what each section loads when it opens, and those opened so far (`redraw` loads them again)
const VIEWS = { history: loadHistory, saves: loadSaves, screenshots: loadShots, mods: loadMods };
const openedViews = new Set();
$$(".nav button").forEach((btn) => btn.addEventListener("click", () => {
  const { view } = btn.dataset;
  $$(".nav button").forEach((b) => b.classList.toggle("active", b === btn));
  $$(".view").forEach((v) => (v.hidden = v.id !== `view-${view}`));
  openedViews.add(view);
  VIEWS[view]?.();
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
    setText(pre, () => t("about.noticeError", { error: err }));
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
      say($("#saves-msg"), "saves.notASave", "error", { name });
      continue;
    }
    const sure = await dialog.ask(t("saves.importAsk", { name }), {
      title: t("saves.importTitle"), kind: "warning", okLabel: t("saves.importNow"), cancelLabel: t("common.cancel"),
    });
    if (sure) await savesAction(() => invoke("import_save", { profile: profile(), file }), "saves.imported");
  }
}
if (IOS) listen("files-opened", openFiles);

window.__TAURI__.app.getVersion().then((v) => $$(".app-version").forEach((n) => (n.textContent = `v${v}`)));
// after DOMContentLoaded: music.js (loaded after this file) must have run before render() uses musicPlayer
document.addEventListener("DOMContentLoaded", () => invoke("get_state").then(async (first) => {
  state = first;
  followSettings();
  if (first.migration && !first.program.uninstall) await moveIn();
  else render();
  if (state.data_ready) loadProfiles();
  loadTitle();
  if (state.program.update_error) {
    setText($("#update-title"), () => t("update.unfinished"));
    say($("#update-msg"), state.program.update_error, "error");
    $("#update-now").hidden = true;
    $("#update-banner").hidden = false;
  }
  if (!state.program.uninstall) checkAppUpdate(false);
  openFiles();
}));
