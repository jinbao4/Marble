// Installs Marble on Windows, opens it and looks at what its window shows. Used by the Windows workflow.
import { mkdir, readdir } from "node:fs/promises";

const PORT = 9333;
const out = "windows-check";
await mkdir(out, { recursive: true });

const bundle = "src-tauri/target/release/bundle/nsis";
const installer = (await readdir(bundle)).find((name) => name.endsWith(".exe"));
if (!installer) throw new Error("There's no installer.");
await Bun.$`${bundle}/${installer} /S`;
const folder = `${process.env.LOCALAPPDATA}/Marble`;
const program = (await readdir(folder)).find((name) => name.endsWith(".exe") && !name.startsWith("uninstall"));
if (!program) throw new Error(`Marble wasn't installed in ${folder}.`);
console.log("Installed", program);

const app = Bun.spawn([`${folder}/${program}`], {
	env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT} --remote-allow-origins=*` },
});

/** A picture of the whole Windows desktop. */
async function screen(name: string) {
	const script = `Add-Type -AssemblyName System.Windows.Forms, System.Drawing; $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height; [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size); $i.Save("$PWD\\${out}\\${name}.png")`;
	await Bun.$`powershell -NoProfile -Command ${script}`.nothrow();
}

type Page = { type: string; url: string; webSocketDebuggerUrl: string };
async function find(): Promise<Page> {
	for (let i = 0; i < 60; i++) {
		if (app.exitCode !== null) throw new Error(`Marble closed by itself with code ${app.exitCode}.`);
		const pages: Page[] = await fetch(`http://127.0.0.1:${PORT}/json`).then((r) => r.json() as Promise<Page[]>, () => []);
		const page = pages.find(({ type, url }) => type === "page" && url.includes("tauri.localhost"));
		if (page) return page;
		await Bun.sleep(1000);
	}
	// Show what is there, to tell a broken app from a broken check.
	await screen("failed");
	console.log("Pages:", await fetch(`http://127.0.0.1:${PORT}/json`).then((r) => r.text(), String));
	console.log(await Bun.$`powershell -NoProfile -Command ${"Get-CimInstance Win32_Process | Where-Object { $_.Name -match 'ssc|webview' } | Select-Object -First 4 | ForEach-Object { $_.Name + ' ' + $_.CommandLine }; Get-Process ssc | Select-Object MainWindowTitle, Responding | Format-List"}`.nothrow().text());
	throw new Error("Marble's window couldn't be reached.");
}

const socket = new WebSocket((await find()).webSocketDebuggerUrl);
await new Promise((open, failed) => ((socket.onopen = open), (socket.onerror = failed)));
let id = 0;
const problems: string[] = [];
const waiting = new Map<number, (value: any) => void>();
socket.onmessage = ({ data }) => {
	const { id, result, method, params } = JSON.parse(String(data));
	if (id) waiting.get(id)?.(result);
	else if (method === "Runtime.exceptionThrown") problems.push(params.exceptionDetails.exception?.description ?? params.exceptionDetails.text);
	else if (method === "Runtime.consoleAPICalled" && params.type === "error") problems.push(params.args.map((arg: any) => arg.value ?? arg.description).join(" "));
	else if (method === "Log.entryAdded" && params.entry.level === "error") problems.push(`${params.entry.text} ${params.entry.url ?? ""}`);
};
const send = (method: string, params = {}) => new Promise<any>((done) => {
	waiting.set(++id, done);
	socket.send(JSON.stringify({ id, method, params }));
});
const run = async (expression: string) => (await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true })).result?.value;
const picture = async (name: string) => Bun.write(`${out}/${name}.png`, Buffer.from((await send("Page.captureScreenshot")).data, "base64"));

await send("Runtime.enable");
await send("Log.enable");
await Bun.sleep(6000);
await picture("home");
const home = await run("document.body.innerText");
console.log("Home:", home);
await send("Page.navigate", { url: (await run("location.origin")) + "/settings?tab=ssc" });
await Bun.sleep(4000);
await picture("settings");
console.log("Settings:", await run("document.body.innerText"));

// Signing in opens Spotify's own page in a second window, and Marble has to keep working behind it.
await run(`[...document.querySelectorAll("button")].find((button) => button.textContent.includes("Sign in"))?.click()`);
let login: Page | undefined;
for (let i = 0; i < 25 && !login; i++) {
	await Bun.sleep(1000);
	const pages: Page[] = await fetch(`http://127.0.0.1:${PORT}/json`).then((r) => r.json() as Promise<Page[]>, () => []);
	login = pages.find(({ url }) => new URL(url).hostname === "accounts.spotify.com");
}
const alive = await Promise.race([run("document.readyState"), Bun.sleep(5000).then(() => "frozen")]);
await screen("sign-in");
console.log("Sign-in page:", login ? "opened" : "missing", "| Marble:", alive);
console.log("Browser:", await run("navigator.userAgent"));
console.log("Problems:", problems.length ? problems.join("\n") : "none");
app.kill();
if (!login || alive !== "complete") throw new Error("Signing in doesn't work.");
if (!String(home).includes("What do you want") && !String(home).includes("Recently played")) throw new Error("Home didn't show.");
process.exit(0);
