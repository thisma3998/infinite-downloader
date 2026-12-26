// Pilote l'app installée pour la vérifier : captures d'écran et exécution de code dans l'interface.
// Lancer d'abord l'app avec WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333
// Usage : node scripts/inspect.mjs scenario.mjs   (le scénario exporte une fonction recevant { run, shot, wait })
import { writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

const wait = (ms) => new Promise((r) => setTimeout(r, ms));
let page;
for (let i = 0; i < 40 && !page; i++) {
  page = await fetch('http://127.0.0.1:9333/json').then((r) => r.json()).then((l) => l.find((p) => p.type === 'page')).catch(() => null);
  if (!page) await wait(250);
}
if (!page) throw new Error('App introuvable sur le port 9333');
const socket = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((ok, ko) => { socket.onopen = ok; socket.onerror = ko; });
let id = 0;
const pending = new Map();
socket.onmessage = (m) => {
  const data = JSON.parse(m.data);
  pending.get(data.id)?.(data);
  pending.delete(data.id);
};
const send = (method, params = {}) => new Promise((ok) => { pending.set(++id, ok); socket.send(JSON.stringify({ id, method, params })); });
const run = async (expression) => {
  const { result } = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true, userGesture: true });
  if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description ?? 'erreur');
  return result.result.value;
};
const shot = async (file) => writeFileSync(file, Buffer.from((await send('Page.captureScreenshot', { format: 'png' })).result.data, 'base64'));
const scenario = await import(pathToFileURL(process.argv[2]));
await scenario.default({ run, shot, wait, send });
socket.close();
