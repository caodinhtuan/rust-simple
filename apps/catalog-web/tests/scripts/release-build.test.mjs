import assert from "node:assert/strict";
import {mkdirSync, writeFileSync} from "node:fs";
import {mkdir, mkdtemp, readFile, rm, stat} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {test} from "node:test";
import {buildRelease, createBuildEnvironment, TRUSTED_PATH} from "../../scripts/build-release.mjs";

test("build environment adds the Cargo toolchain directory to the fixed path", () => {
    const environment = createBuildEnvironment({
        PATH: "/tmp/attacker-bin",
        HOME: "/home/catalog",
        CARGO_HOME: "/home/catalog/.cargo",
        RUSTFLAGS: "-C opt-level=2",
        CATALOG_API_VERSION: "v3",
        CUSTOM_SECRET: "not-needed-by-the-build",
    });

    assert.equal(environment.PATH, ["/home/catalog/.cargo/bin", TRUSTED_PATH].join(":"));
    assert.equal(environment.CATALOG_API_VERSION, "v3");
    assert.equal(environment.HOME, "/home/catalog");
    assert.equal(environment.CARGO_HOME, "/home/catalog/.cargo");
    assert.equal(environment.RUSTFLAGS, "-C opt-level=2");
    assert.equal(Object.hasOwn(environment, "CUSTOM_SECRET"), false);
});

test("build release copies staged assets concurrently and removes staging", async () => {
    const root = await mkdtemp(join(tmpdir(), "catalog-release-test-"));
    const webRoot = join(root, "web");
    let stagingRoot;
    try {
        await mkdir(webRoot, {recursive: true});
        const result = await buildRelease({
            webRoot,
            tmpDirectory: root,
            environment: {PATH: "/tmp/unsafe", HOME: "/tmp/home"},
            spawn(command, arguments_, options) {
                assert.equal(command, "trunk");
                assert.equal(options.env.PATH, ["/tmp/home/.cargo/bin", TRUSTED_PATH].join(":"));
                stagingRoot = arguments_[3].replace(/\/dist$/, "");
                mkdirSync(arguments_[3], {recursive: true});
                writeFileSync(join(arguments_[3], "index.html"), "catalog");
                mkdirSync(join(arguments_[3], "assets"));
                writeFileSync(join(arguments_[3], "assets", "app.js"), "window.ready=true;");
                return {status: 0};
            },
        });

        assert.equal(result, 0);
        assert.equal(await readFile(join(webRoot, "dist", "index.html"), "utf8"), "catalog");
        assert.equal(await readFile(join(webRoot, "dist", "assets", "app.js"), "utf8"), "window.ready=true;");
        await assert.rejects(stat(stagingRoot));
    } finally {
        await rm(root, {recursive: true, force: true});
    }
});

test("failed release builds skip publishing and still clean their staging directory", async () => {
    const root = await mkdtemp(join(tmpdir(), "catalog-release-failure-"));
    const webRoot = join(root, "web");
    let stagingRoot;
    try {
        await mkdir(webRoot, {recursive: true});
        const result = await buildRelease({
            webRoot,
            tmpDirectory: root,
            environment: {},
            spawn(_command, arguments_) {
                stagingRoot = arguments_[3].replace(/\/dist$/, "");
                return {status: 7};
            },
        });
        assert.equal(result, 7);
        await assert.rejects(stat(join(webRoot, "dist")));
        await assert.rejects(stat(stagingRoot));
    } finally {
        await rm(root, {recursive: true, force: true});
    }
});
