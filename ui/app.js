import { text } from "./text.js";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const view = document.getElementById("view");

let status = await invoke("status");
const t = text[status.language];
let beta = status.beta;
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

const privacyLink = (label, error) =>
  button(label, "link", () => invoke("open_page", { page: "privacy" }).catch(() => fail(error, "privacy")));

/** Also used when Steam changes to an account that isn't connected. */
function welcome() {
  const error = errorLine();
  const other = status.activity === "otherAccount";
  show(
    heading(other ? t.other.title : t.welcome.title),
    paragraph(other ? t.other.body(status.pausedAccount) : t.welcome.body, "center"),
    other ? paragraph(`${t.other.signUp} ${t.other.back}`, "note center") : null,
    el(
      "div",
      { className: "group push" },
      error,
      paragraph(t.welcome.note, "note center"),
      button(other ? t.other.start : t.welcome.start, "", async () => {
        try {
          ({ beta } = await invoke("begin"));
          await link(error);
        } catch (code) {
          fail(error, code);
        }
      }),
      privacyLink(t.welcome.more, error),
    ),
  );
}

async function link(error) {
  try {
    const started = await invoke("start_link");
    waiting(started, { failure: started.opened ? null : "browser" });
  } catch (code) {
    fail(error, code);
  }
}

async function cancel() {
  await invoke("cancel_link");
  welcome();
}

async function copy(value) {
  try {
    await navigator.clipboard.writeText(value);
  } catch {
    // Older systems only allow copying what is selected on the page.
    const field = el("textarea", { value });
    document.body.append(field);
    field.select();
    document.execCommand("copy");
    field.remove();
  }
}

/** Every way out stays on screen while the browser has the next step. */
function waiting({ userCode, url }, { renewed = false, failure = null } = {}) {
  const error = errorLine();
  if (failure) fail(error, failure);
  const copyLink = button(t.link.copy, "secondary", async () => {
    await copy(url);
    copyLink.textContent = t.link.copied;
  });
  show(
    heading(t.link.title),
    paragraph(t.link.body, "center"),
    paragraph(userCode, "code center"),
    paragraph(renewed ? t.link.renewed : t.link.waiting, "note center"),
    error,
    el(
      "div",
      { className: "group push" },
      el(
        "div",
        { className: "pair" },
        button(t.link.again, "secondary", async () => {
          error.hidden = true;
          if (!(await invoke("open_link_page"))) fail(error, "browser");
        }),
        copyLink,
      ),
      paragraph(`${t.link.manual} ${t.link.notInvited}`, "note center"),
      beta ? paragraph(t.link.beta, "note center") : null,
      el(
        "div",
        { className: "row" },
        button(t.link.renew, "link", () => link(error)),
        button(t.link.cancel, "link", cancel),
      ),
    ),
  );
}

function expired() {
  const error = errorLine();
  show(
    heading(t.link.title),
    paragraph(t.link.expired, "center"),
    el(
      "div",
      { className: "group push" },
      error,
      button(t.link.renew, "", () => link(error)),
      button(t.link.cancel, "link", cancel),
    ),
  );
}

function wrongAccount(name) {
  const error = errorLine();
  show(
    heading(t.wrong.title),
    paragraph(t.wrong.body(name), "center"),
    paragraph(t.wrong.hint, "center"),
    el(
      "div",
      { className: "group push" },
      error,
      button(t.wrong.retry, "", () => link(error)),
      button(t.link.cancel, "link", cancel),
    ),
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

/** Only appears when the app doesn't open with the system. */
function startup(error) {
  if (status.opensWithSystem) return null;
  const notice = el(
    "div",
    { className: "group" },
    paragraph(t.settings.startupOff, "note center"),
    button(t.settings.startup, "", async () => {
      status.opensWithSystem = await invoke("open_with_system");
      if (status.opensWithSystem) notice.remove();
      else fail(error, "startup");
    }),
  );
  return notice;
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
      startup(error),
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
      privacyLink(t.settings.privacy, error),
    ),
  );
}

await listen("link", ({ payload }) => {
  if (payload.result === "renewed") waiting(payload, { renewed: true });
  else if (payload.result === "linked") done(payload.name, payload.equipped);
  else if (payload.result === "wrongAccount") wrongAccount(payload.name);
  else expired();
});

const isLinked = () => !["notLinked", "otherAccount"].includes(status.activity);

// Steam changed to another account.
await listen("account", async () => {
  status = await invoke("status");
  (isLinked() ? settings : welcome)();
});

// The website can disconnect the account while the window is in the background.
window.addEventListener("focus", async () => {
  const latest = await invoke("status");
  const changed = latest.activity !== status.activity;
  status = latest;
  if (changed && status.setupDone) (isLinked() ? settings : welcome)();
});

if (status.pendingLink) waiting(status.pendingLink);
else if (!isLinked()) welcome();
else if (status.setupDone) settings();
else done(status.accountName, []);
