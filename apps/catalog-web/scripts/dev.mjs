import {spawn, spawnSync} from "node:child_process";
import {appendFileSync, mkdirSync, readFileSync, rmSync, watch, writeFileSync} from "node:fs";
import {dirname, resolve} from "node:path";
import {fileURLToPath} from "node:url";

const webRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const trunkVersion = "0.22.1";

function ensureTrunk() {
    const available = spawnSync("trunk", ["--version"], {encoding: "utf8"}); //NOSONAR
    if (!available.error && available.status === 0) return true;

    if (available.error?.code !== "ENOENT") {
        console.error("Could not check Trunk:", available.error ?? available.stderr ?? available.stdout);
        return false;
    }

    console.log(`Trunk is not installed; installing trunk ${trunkVersion}...`);
    const cargo = spawnSync(process.env.CARGO || "cargo", [
        "install", "--locked", "trunk", "--version", trunkVersion,
    ], {stdio: "inherit"});
    if (cargo.error || cargo.status !== 0) {
        console.error("Could not install Trunk. Check that Rust/Cargo are installed and try again.");
        if (cargo.error) console.error(cargo.error);
        return false;
    }
    return true;
}

if (!ensureTrunk()) process.exit(1);

const logDir = resolve(webRoot, "../../logs/web");
mkdirSync(logDir, {recursive: true});
const devLog = resolve(logDir, "dev.log");
const args = process.argv.slice(2);
const portIndex = args.indexOf("--port");
const port = portIndex >= 0 ? args[portIndex + 1] : "8080";
if (!/^\d{1,5}$/.test(port) || Number(port) < 1 || Number(port) > 65535) {
    console.error(`Invalid dev server port: ${port}`);
    process.exit(2);
}
const pidFile = resolve(logDir, `dev-${port}.pid`);
writeFileSync(pidFile, `${process.pid}\n`);

process.once("exit", () => {
    try {
        if (Number(readFileSync(pidFile, "utf8").trim()) === process.pid) rmSync(pidFile, {force: true});
    } catch {
    }
});

function logOutput(destination, chunk) {
    destination.write(chunk);
    appendFileSync(devLog, chunk);
}

const admin = args.includes("--admin");
const withApi = args.includes("--api");
const devDist = process.env.CATALOG_WEB_DEV_DIST || (admin ? "dist-dev-admin" : "dist-dev");
const scripts = JSON.parse(readFileSync(resolve(webRoot, "package.json"), "utf8")).scripts;
// Trunk canonicalizes ignored paths, including outputs of the other variants.
for (const directory of ["dist", "dist-admin", "dist-dev", "dist-dev-admin", "target"]) {
    mkdirSync(resolve(webRoot, directory), {recursive: true});
}

const children = new Set();
let stopping = false;
let sourceWatcher;
let sourceTimer;

function stop(code) {
    if (stopping) return;
    stopping = true;
    process.exitCode = code;
    sourceWatcher?.close();
    clearTimeout(sourceTimer);
    for (const child of children) {
        if (!Number.isInteger(child.pid)) continue;
        try {
            process.kill(-child.pid, "SIGTERM");
        } catch (error) {
            if (error.code !== "ESRCH") console.error(error);
        }
    }
    // Also stop grandchildren such as Cargo if a tool ignores SIGTERM.
    const timer = setTimeout(() => {
        for (const child of children) {
            if (!Number.isInteger(child.pid)) continue;
            try {
                process.kill(-child.pid, "SIGKILL");
            } catch {
            }
        }
    }, 3000);
    timer.unref();
}

process.once("SIGINT", () => stop(130));
process.once("SIGTERM", () => stop(143));

function start(command, commandArgs, stdio = "inherit", cwd = webRoot) {
    const child = spawn(command, commandArgs, {
        cwd,
        env: {...process.env, NO_COLOR: "true"},
        detached: true,
        stdio,
    });
    children.add(child);
    child.once("error", (error) => {
        if (error.code === "ENOENT" && command === "trunk") {
            const cargoBin = resolve(process.env.CARGO_HOME || `${process.env.HOME}/.cargo`, "bin");
            console.error(`Trunk was installed but is not available in PATH. Add ${cargoBin} to PATH before running make dev.`);
        } else {
            console.error(error);
        }
        stop(1);
    });
    child.once("exit", (code, signal) => {
        if (!stopping) {
            console.error(`${command} exited (${signal ?? code}); stopping dev watchers.`);
            stop(code || 1);
        }
        children.delete(child);
    });
    return child;
}

function buildSource() {
    const result = spawnSync(process.execPath, ["scripts/build-source-catalog.mjs"], {
        cwd: webRoot,
        stdio: "inherit",
    });
    if (result.error) console.error(result.error);
    return result.error ? 1 : (result.status ?? 1);
}

if (!admin) {
    const code = buildSource();
    if (code !== 0) process.exit(code);
    // Watch the library outside Trunk's web root, only rebuilding static source
    // assets when Rust examples change. Debounce editor rename/write bursts.
    sourceWatcher = watch(resolve(webRoot, "../../src"), {recursive: true}, (_event, filename) => {
        if (filename && !filename.endsWith(".rs")) return;
        clearTimeout(sourceTimer);
        sourceTimer = setTimeout(() => {
            const code = buildSource();
            if (code !== 0) stop(code);
        }, 100);
    });
    sourceWatcher.on("error", (error) => {
        console.error(error);
        stop(1);
    });
}

if (withApi) {
    start(process.env.CARGO || "cargo", [
        "run", "--locked", "--no-default-features",
        "--features", admin ? "sqlite,postgres" : "sqlite,postgres,lab", "--bin", "catalog-api",
    ], "inherit", resolve(webRoot, "../catalog-api"));
}

// Wait for Tailwind's first output before Trunk reads the CSS. This also avoids
// queuing a second Rust pipeline just for the watcher's initial CSS write.
// Reuse the package script and PATH supplied by npm/pnpm, without nesting
// another package manager (pnpm can also be installed as a standalone binary).
const css = start("/bin/sh", ["-c", scripts["css:watch"]], ["ignore", "pipe", "pipe"]);
let output = "";
let started = false;
const startupTimer = setTimeout(() => {
    console.error("Tailwind did not finish its initial build within 30 seconds.");
    stop(1);
}, 30_000);
startupTimer.unref();

function onCssOutput(destination, chunk) {
    // Cargo/Trunk already report real rebuilds; suppress Tailwind's no-op ticks
    // while Cargo writes its cache, retaining errors and initial readiness output.
    logOutput(destination, started ? chunk.toString().replace(/^Done in .+\n?/gm, "") : chunk);
    output = (output + chunk.toString()).slice(-2048);
    if (started || stopping || !output.includes("Done in")) return;
    started = true;
    clearTimeout(startupTimer);
    const trunk = start("trunk", [
        "serve", admin ? "index-admin.html" : "index.html",
        "--release=false", "--locked", "--skip-version-check",
        "--dist", devDist,
        "--address", "127.0.0.1",
        ...(admin ? ["--no-default-features"] : []),
        ...args.filter((arg) => !["--admin", "--api"].includes(arg)),
    ], ["inherit", "pipe", "pipe"]);
    trunk.stdout.on("data", (chunk) => logOutput(process.stdout, chunk));
    trunk.stderr.on("data", (chunk) => logOutput(process.stderr, chunk));
}

css.stdout.on("data", (chunk) => onCssOutput(process.stdout, chunk));
css.stderr.on("data", (chunk) => onCssOutput(process.stderr, chunk));
