import {cp, mkdir, mkdtemp, readdir, rm} from "node:fs/promises";
import {spawnSync} from "node:child_process";
import {tmpdir} from "node:os";
import {delimiter, dirname, isAbsolute, join, resolve} from "node:path";
import {fileURLToPath} from "node:url";

const scriptDirectory = dirname(fileURLToPath(import.meta.url));
const trustedDirectories = [
    "/usr/local/sbin",
    "/usr/local/bin",
    "/usr/sbin",
    "/usr/bin",
    "/sbin",
    "/bin",
];
const inheritedBuildVariables = [
    "HOME",
    "CARGO_HOME",
    "RUSTUP_HOME",
    "RUSTUP_TOOLCHAIN",
    "CARGO_ENCODED_RUSTFLAGS",
    "RUSTFLAGS",
    "CARGO_PROFILE_RELEASE_OPT_LEVEL",
    "CARGO_PROFILE_RELEASE_LTO",
    "CARGO_PROFILE_RELEASE_CODEGEN_UNITS",
    "CARGO_PROFILE_RELEASE_STRIP",
    "CATALOG_API_URL",
    "CATALOG_API_VERSION",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "ALL_PROXY",
    "NO_PROXY",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
];

export const TRUSTED_PATH = trustedDirectories.join(delimiter);

export function createBuildEnvironment(sourceEnvironment) {
    const buildEnvironment = Object.fromEntries(
        inheritedBuildVariables
            .filter((name) => sourceEnvironment[name] !== undefined)
            .map((name) => [name, sourceEnvironment[name]]),
    );
    buildEnvironment.NO_COLOR = "true";
    const cargoHome = sourceEnvironment.CARGO_HOME
        || (sourceEnvironment.HOME ? join(sourceEnvironment.HOME, ".cargo") : "");
    buildEnvironment.PATH = isAbsolute(cargoHome) && !cargoHome.includes(delimiter)
        ? [join(cargoHome, "bin"), TRUSTED_PATH].join(delimiter)
        : TRUSTED_PATH;
    return buildEnvironment;
}

export async function buildRelease({
                                       webRoot = resolve(scriptDirectory, ".."),
                                       tmpDirectory = tmpdir(),
                                       environment = process.env,
                                       spawn = spawnSync,
                                   } = {}) {
    const stagingRoot = await mkdtemp(join(tmpDirectory, "catalog-web-trunk-"));
    const stagingDist = join(stagingRoot, "dist");

    try {
        const build = spawn("trunk", ["build", "--release", "--dist", stagingDist], {
            cwd: webRoot,
            env: createBuildEnvironment(environment),
            stdio: "inherit",
        });

        if (build.error) throw build.error;
        if (build.status !== 0) return build.status ?? 1;

        const outputDist = join(webRoot, "dist");
        await mkdir(outputDist, {recursive: true});
        const entries = await readdir(stagingDist);
        await Promise.all(entries.map((entry) =>
            cp(join(stagingDist, entry), join(outputDist, entry), {
                recursive: true,
                force: true,
            }),
        ));
        return 0;
    } finally {
        await rm(stagingRoot, {recursive: true, force: true});
    }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
    process.exitCode = await buildRelease();
}
