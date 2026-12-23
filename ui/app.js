import { text } from "./text.js";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const view = document.getElementById("view");

let status = await invoke("status");
const t = text[status.language];
let beta = false;
document.documentElement.lang = status.language;

/** Builds an element. Text is always added as text, never as HTML. */
function el(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children.filter((child) => child !== null));
  return node;
}

function show(...children) {
  view.replaceChildren(el("img", { className: "logo", src: "logo.svg", alt: "bongodex" }), ...children.filter((child) => child !== null));
  view.scrollTop = 0;
}

/** An icon that can't load leaves only the name. */
const hide = ({ target }) => target.remove();

const heading = (value) => el("h1", { className: "center" }, value);
const paragraph = (value, className = "") => el("p", { className }, value);
const errorLine = () => el("p", { className: "error center", role: "alert", hidden: true });

function fail(line, code) {
  line.textContent = t.errors[code] ?? t.errors.unavailable;
  line.hidden = false;
}

function button(label, className, action) {
  const node = el("button", { type: "button", className }, label);
  node.addEventListener("click", async () => {
    node.disabled = true;
    try {
      await action();
    } finally {
      node.disabled = false;
    }
  });
  return node;
}

function toggle(label, checked, onChange = () => {}) {
  const input = el("input", { type: "checkbox", checked });
  input.setAttribute("role", "switch");
  input.addEventListener("change", () => onChange(input));
  return { row: el("label", { className: "toggle" }, label, input), input };
}

function welcome() {
  const error = errorLine();
  show(
    heading(t.welcome.title),
    paragraph(t.welcome.body, "center"),
    el(
      "div",
      { className: "group push" },
      error,
      button(t.welcome.start, "", async () => {
        try {
          ({ beta } = await invoke("begin"));
          records();
        } catch (code) {
          fail(error, code);
        }
      }),
      paragraph(t.welcome.note, "note center"),
    ),
  );
}

function records() {
  const error = errorLine();
  show(
    heading(t.records.title),
    el("ul", {}, ...t.records.items.map(([name, detail]) => el("li", {}, el("strong", {}, name), ` ${detail}`))),
    el(
      "div",
      { className: "group" },
      paragraph(t.records.never, "note"),
      paragraph(t.records.why, "note"),
      beta ? paragraph(t.records.beta, "note") : null,
    ),
    el(
      "div",
      { className: "group push" },
      error,
      button(t.records.accept, "", () => link(error)),
      button(t.records.more, "link", () => invoke("open_page", { page: "privacy" })),
    ),
  );
}

async function link(error) {
  try {
    const { userCode } = await invoke("start_link");
    show(
      heading(t.link.title),
      paragraph(t.link.body, "center"),
      paragraph(userCode, "code center"),
      paragraph(t.link.waiting, "note center"),
      el("div", { className: "group push" }, button(t.link.again, "secondary", () => invoke("open_link_page"))),
    );
  } catch (code) {
    fail(error, code);
  }
}

function expired() {
  const error = errorLine();
  show(
    heading(t.link.title),
    paragraph(t.link.expired, "center"),
    el("div", { className: "group push" }, error, button(t.link.renew, "", () => link(error))),
  );
}

function done(name, equipped) {
  const error = errorLine();
  const autostart = toggle(t.done.autostart, true);
  show(
    heading(t.done.title(name)),
    paragraph(equipped.length ? t.done.found : t.done.missing, "center"),
    equipped.length
      ? el(
          "div",
          { className: "items" },
          ...equipped.map((item) =>
            el(
              "figure",
              {},
              item.icon ? el("img", { src: item.icon, alt: "", onerror: hide }) : null,
              el("figcaption", {}, item.name),
            ),
          ),
        )
      : null,
    el(
      "div",
      { className: "group push" },
      autostart.row,
      paragraph(t.done.tray, "note center"),
      error,
      button(t.done.finish, "", async () => {
        try {
          await invoke("finish_setup", { autostart: autostart.input.checked });
        } catch (code) {
          // Setup can still finish without starting automatically.
          autostart.input.checked = false;
          fail(error, code);
        }
      }),
    ),
  );
}

function settings() {
  const error = errorLine();
  const autostart = toggle(t.settings.autostart, status.autostart, async (input) => {
    try {
      await invoke("set_autostart", { enabled: input.checked });
    } catch (code) {
      input.checked = !input.checked;
      fail(error, code);
    }
  });
  const recording = toggle(t.settings.recording, !status.paused, (input) =>
    invoke("set_paused", { paused: !input.checked }),
  );
  const disconnect = async (deleteData) => {
    try {
      await invoke("unlink", { deleteData });
      status = await invoke("status");
      welcome();
    } catch (code) {
      fail(error, code);
    }
  };
  const actions = el("div", { className: "group push" });
  const showActions = () =>
    actions.replaceChildren(
      button(t.settings.unlink, "secondary", () => disconnect(false)),
      button(t.settings.remove, "secondary", confirmRemoval),
    );
  const confirmRemoval = () =>
    actions.replaceChildren(
      paragraph(t.settings.confirm, "note center"),
      button(t.settings.confirmYes, "danger", () => disconnect(true)),
      button(t.settings.cancel, "secondary", showActions),
    );
  showActions();
  show(
    heading(t.settings.title),
    paragraph(t.settings.connected(status.accountName), "center"),
    el("div", { className: "group" }, recording.row, autostart.row),
    error,
    actions,
    el(
      "div",
      { className: "center" },
      paragraph(t.settings.version(status.version), "note"),
      button(t.settings.privacy, "link", () => invoke("open_page", { page: "privacy" })),
    ),
  );
}

await listen("link", ({ payload }) => {
  if (payload.result === "linked") done(payload.name, payload.equipped);
  else expired();
});

// The tray menu can change these while the window is in the background.
window.addEventListener("focus", async () => {
  const latest = await invoke("status");
  const changed = latest.activity !== status.activity || latest.paused !== status.paused;
  status = latest;
  if (changed && status.setupDone) (status.activity === "notLinked" ? welcome : settings)();
});

if (status.activity === "notLinked") welcome();
else if (status.setupDone) settings();
else done(status.accountName, []);
