// iOS: the launcher runs inside the game's app, without Tauri (launcher/src/ios.rs, shin/src/ios.rs). This stands in
// for the window.__TAURI__ the page uses: commands go to the app over the web view's message channel, which answers
// with window.__catbox.reply. Files are picked with the system's document picker; a file to save is put in a folder
// picked the same way, under its suggested name.
"use strict";
(() => {
  let next = 1;
  const waiting = new Map();
  const listeners = new Map();

  const invoke = (cmd, args) => new Promise((resolve, reject) => {
    const id = next++;
    waiting.set(id, { resolve, reject });
    window.ipc.postMessage(JSON.stringify({ id, cmd, args: args ?? {} }));
  });

  window.__catbox = {
    ios: true,
    reply(id, ok, value, bytes) {
      const call = waiting.get(id);
      if (!call) return;
      waiting.delete(id);
      if (bytes) {
        const text = atob(value);
        const buffer = new Uint8Array(text.length);
        for (let i = 0; i < text.length; i++) buffer[i] = text.charCodeAt(i);
        value = buffer.buffer;
      }
      (ok ? call.resolve : call.reject)(value);
    },
    event(event, payload) {
      for (const handler of listeners.get(event) ?? []) handler({ event, payload });
    },
  };

  // the web view shows no confirm(): a small box of the page's own, true for OK
  const ask = (message, options = {}) => new Promise((resolve) => {
    const shade = document.createElement("div");
    shade.style.cssText = "position:fixed;inset:0;z-index:9999;display:flex;align-items:center;justify-content:center;"
      + "background:rgba(0,0,0,.6);font:inherit";
    const box = document.createElement("div");
    box.style.cssText = "max-width:min(90vw,520px);padding:20px;border-radius:10px;background:rgb(8,10,28);"
      + "color:#eee;white-space:pre-wrap;box-shadow:0 0 24px #000";
    const text = document.createElement("p");
    text.textContent = (options.title ? `${options.title}\n\n` : "") + message;
    const row = document.createElement("div");
    row.style.cssText = "display:flex;gap:12px;justify-content:flex-end;margin-top:16px";
    const button = (label, result) => {
      const b = document.createElement("button");
      b.textContent = label;
      b.addEventListener("click", () => { shade.remove(); resolve(result); });
      row.append(b);
    };
    if (!options.noCancel) button(options.cancelLabel ?? "Cancel", false);
    button(options.okLabel ?? "OK", true);
    box.append(text, row);
    shade.append(box);
    document.body.append(shade);
  });

  const pick = (folder) => invoke("pick", { folder });

  window.__TAURI__ = {
    core: { invoke },
    app: { getVersion: () => invoke("app_version") },
    event: {
      async listen(event, handler) {
        if (!listeners.has(event)) listeners.set(event, []);
        listeners.get(event).push(handler);
        return () => listeners.set(event, listeners.get(event).filter((h) => h !== handler));
      },
    },
    dialog: {
      ask,
      confirm: ask,
      message: (message, options = {}) => ask(message, { ...options, noCancel: true }).then(() => {}),
      // one file or folder (filters are left to the player: the picker shows every file)
      open: (options = {}) => pick(Boolean(options.directory)),
      save: async (options = {}) => {
        const folder = await pick(true);
        return folder && `${folder}/${(options.defaultPath ?? "file").split("/").pop()}`;
      },
    },
    opener: {
      openUrl: (url) => invoke("open_url", { url }),
      // the Files app, at the folder (for a file, the one it is in: the Files app cannot point at a file)
      revealItemInDir: (path) => {
        const folder = /\.[a-z0-9]+$/i.test(path) ? path.replace(/\/[^/]*$/, "") : path;
        return invoke("open_url", { url: `shareddocuments://${encodeURI(folder)}` });
      },
    },
    // AltStore or SideStore update the app
    updater: { check: async () => null },
    process: { exit: async () => {}, relaunch: async () => {} },
  };
})();
