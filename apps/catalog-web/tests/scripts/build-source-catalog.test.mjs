import assert from "node:assert/strict";
import {mkdir, mkdtemp, readFile, rm, writeFile} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {test} from "node:test";
import {buildSourceCatalog, canRunAsStandaloneBinary, rustFiles,} from "../../scripts/build-source-catalog.mjs";

test("recognizes standalone Rust binaries and rejects module sources", () => {
    assert.equal(canRunAsStandaloneBinary("fn main() {}"), true);
    assert.equal(canRunAsStandaloneBinary("pub mod app; fn main() {}"), false);
    assert.equal(canRunAsStandaloneBinary("use crate::app; fn main() {}"), false);
    assert.equal(canRunAsStandaloneBinary("pub fn run() {}"), false);
});

test("walks Rust files recursively and ignores other files", async () => {
    const root = await mkdtemp(join(tmpdir(), "source-catalog-files-"));
    try {
        await mkdir(join(root, "nested"));
        await writeFile(join(root, "main.rs"), "fn main() {}\n");
        await writeFile(join(root, "nested", "lib.rs"), "pub mod app;\n");
        await writeFile(join(root, "nested", "notes.txt"), "ignored\n");
        assert.deepEqual(
            (await rustFiles(root)).map((path) => path.replace(`${root}/`, "")).sort(),
            ["main.rs", "nested/lib.rs"],
        );
    } finally {
        await rm(root, {recursive: true, force: true});
    }
});

test("builds a manifest and preserves source bytes with a UTF-8 BOM", async () => {
    const root = await mkdtemp(join(tmpdir(), "source-catalog-build-"));
    const repository = join(root, "repo");
    const output = join(root, "output");
    const source = Buffer.from("fn main() { println!(\"catalog\"); }\n");
    try {
        await mkdir(join(repository, "src"), {recursive: true});
        await mkdir(join(repository, "src", "book"), {recursive: true});
        await writeFile(join(repository, "src", "main.rs"), source);
        await writeFile(join(repository, "src", "lib.rs"), "pub mod app;\n");
        await writeFile(join(repository, "src", "book", "basics.rs"), "pub fn basics() {}\n");
        await writeFile(join(repository, "src", "book", "advanced.rs"), "pub fn advanced() {}\n");

        const manifest = await buildSourceCatalog(repository, output);
        assert.deepEqual(manifest.files.map(({source_path}) => source_path), ["src/main.rs"]);
        assert.deepEqual(manifest.book_sources.map(({source_path}) => source_path), [
            "src/book/basics.rs",
            "src/book/advanced.rs",
        ]);
        for (const {path} of manifest.book_sources) {
            assert.deepEqual(
                await readFile(join(output, `${path}.txt`)),
                await readFile(join(output, path)),
            );
        }
        assert.deepEqual(
            await readFile(join(output, "files", "main.rs")),
            Buffer.concat([Buffer.from([0xef, 0xbb, 0xbf]), source]),
        );
    } finally {
        await rm(root, {recursive: true, force: true});
    }
});
