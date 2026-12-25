import {existsSync, readFileSync, readlinkSync, rmSync} from "node:fs";
import {dirname, resolve} from "node:path";
import {fileURLToPath} from "node:url";

const webRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const port = process.argv[2] || "8080";
if (!/^\d{1,5}$/.test(port) || Number(port) < 1 || Number(port) > 65535) {
    console.error(`Invalid dev server port: ${port}`);
    process.exit(2);
}

const pidFile = resolve(webRoot, `../../logs/web/dev-${port}.pid`);
if (!existsSync(pidFile)) {
    console.log(`No make dev session is tracked for port ${port}.`);
    process.exit(0);
}

const pid = Number(readFileSync(pidFile, "utf8").trim());
function belongsToThisDev() {
    try {
        const procDir = `/proc/${pid}`;
        const command = readFileSync(`${procDir}/cmdline`, "utf8").split("\0");
        return Number.isInteger(pid)
            && pid > 1
            && readlinkSync(`${procDir}/cwd`) === webRoot
            && command.some((part) => part.endsWith("/scripts/dev.mjs") || part === "./scripts/dev.mjs");
    } catch {
        return false;
    }
}

if (!belongsToThisDev()) {
    rmSync(pidFile, {force: true});
    console.log(`Removed stale make dev PID file for port ${port}.`);
    process.exit(0);
}

process.kill(pid, "SIGTERM");
const deadline = Date.now() + 8_000;
await new Promise((done) => {
    function checkStopped() {
        if (Date.now() < deadline && belongsToThisDev()) {
            setTimeout(checkStopped, 100);
        } else {
            done();
        }
    }
    checkStopped();
});
if (belongsToThisDev()) {
    console.error(`make dev session for port ${port} did not stop after SIGTERM.`);
    process.exit(1);
}
rmSync(pidFile, {force: true});
console.log(`Stopped make dev session for port ${port}.`);
