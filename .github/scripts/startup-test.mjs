// Selects "Open with Windows" in the app's settings and takes a picture before and after.
import { writeFileSync } from "node:fs";
import { setTimeout as wait } from "node:timers/promises";

const [page] = (await (await fetch("http://127.0.0.1:9222/json")).json()).filter(({ type }) => type === "page");
const socket = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((resolve, reject) => Object.assign(socket, { onopen: resolve, onerror: reject }));
let last = 0;
const send = (method, params = {}) =>
  new Promise((resolve) => {
    const id = ++last;
    socket.addEventListener("message", ({ data }) => {
      const answer = JSON.parse(data);
      if (answer.id === id) resolve(answer.result);
    });
    socket.send(JSON.stringify({ id, method, params }));
  });
const run = async (expression) => (await send("Runtime.evaluate", { expression, returnByValue: true })).result.value;
const picture = async (name) =>
  writeFileSync(`${process.env.RUNNER_TEMP}/startup-${name}.png`, (await send("Page.captureScreenshot")).data, "base64");

const find = `[...document.querySelectorAll("button")].find((button) => button.textContent === "Open with Windows")`;
await picture("off");
if (!(await run(`Boolean(${find})`))) throw new Error("The settings don't say that it is off.");
await run(`${find}.click()`);
await wait(2000);
await picture("on");
if (await run(`Boolean(${find})`)) throw new Error("The settings still say that it is off.");
socket.close();
