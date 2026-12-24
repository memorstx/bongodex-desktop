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
  const brand = el(
    "div",
    { className: "brand" },
    el("img", { src: "logo.svg", alt: "bongodex" }),
    el("span", { className: "product" }, t.product),
  );
  view.replaceChildren(brand, ...children.filter((child) => child !== null));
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

function welcome() {
  const error = errorLine();
  show(
    heading(t.welcome.title),
    paragraph(t.welcome.body, "center"),
    el(
      "div",
      { className: "group push" },
      error,
      paragraph(t.welcome.note, "note center"),
      button(t.welcome.start, "", async () => {
        try {
          ({ beta } = await invoke("begin"));
          await link(error);
        } catch (code) {
          fail(error, code);
        }
      }),
      button(t.welcome.more, "link", () => invoke("open_page", { page: "privacy" })),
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
      el(
        "div",
        { className: "group push" },
        beta ? paragraph(t.link.beta, "note center") : null,
        button(t.link.again, "secondary", () => invoke("open_link_page")),
      ),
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
      paragraph(t.done.tray, "note center"),
      button(t.done.finish, "", () => invoke("finish_setup")),
    ),
  );
}

function settings() {
  const error = errorLine();
  show(
    heading(t.settings.connected(status.accountName)),
    paragraph(t.settings.body, "center"),
    el(
      "div",
      { className: "group push" },
      error,
      button(t.settings.unlink, "secondary", async () => {
        try {
          await invoke("unlink");
          status = await invoke("status");
          welcome();
        } catch (code) {
          fail(error, code);
        }
      }),
      paragraph(t.settings.hint, "note center"),
    ),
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

// The website can disconnect the account while the window is in the background.
window.addEventListener("focus", async () => {
  const latest = await invoke("status");
  const changed = latest.activity !== status.activity;
  status = latest;
  if (changed && status.setupDone) (status.activity === "notLinked" ? welcome : settings)();
});

if (status.activity === "notLinked") welcome();
else if (status.setupDone) settings();
else done(status.accountName, []);
