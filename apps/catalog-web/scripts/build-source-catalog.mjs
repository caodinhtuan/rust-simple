import {mkdirSync, readdirSync, readFileSync, writeFileSync} from "node:fs";
import {dirname, join, relative, resolve} from "node:path";
import {fileURLToPath} from "node:url";

const scriptDirectory = dirname(fileURLToPath(import.meta.url));
const utf8Bom = Buffer.from([0xef, 0xbb, 0xbf]);

export function rustFiles(directory) {
    return readdirSync(directory, {withFileTypes: true}).flatMap((entry) => {
        const entryPath = join(directory, entry.name);
        if (entry.isDirectory()) return rustFiles(entryPath);
        return entry.isFile() && entry.name.endsWith(".rs") ? [entryPath] : [];
    });
}

export function canRunAsStandaloneBinary(source) {
    const lines = source.split(/\r?\n/).map((line) => line.trimStart());
    const declaresModule = lines.some((line) => {
        const tokens = line.split(/\s+/, 3);
        return (tokens[0] === "mod" || (tokens[0] === "pub" && tokens[1] === "mod"));
    });
    const importsLocalModule = lines.some((line) =>
        ["use", "extern crate"].some((keyword) => {
            if (!line.startsWith(`${keyword} `)) return false;
            const target = line.slice(keyword.length).trimStart();
            return ["rust_simple", "crate", "super", "self"].some((module) => {
                if (!target.startsWith(module)) return false;
                const suffix = target.slice(module.length);
                return suffix.startsWith("::") || suffix.trimStart().startsWith(";");
            });
        }),
    );
    return /\bfn[ \t]+main[ \t]*\(/.test(source) && !declaresModule && !importsLocalModule;
}

export function buildSourceCatalog(repositoryRoot, outputRoot) {
    const sourceRoot = join(repositoryRoot, "src");
    mkdirSync(outputRoot, {recursive: true});

    const files = rustFiles(sourceRoot)
        .map((absolutePath) => {
            const sourcePath = relative(repositoryRoot, absolutePath).replaceAll("\\", "/");
            const relativePath = relative(sourceRoot, absolutePath).replaceAll("\\", "/");
            const sourceBytes = readFileSync(absolutePath);
            const source = sourceBytes.toString("utf8");
            if (!canRunAsStandaloneBinary(source)) return null;

            const outputPath = join(outputRoot, "files", relativePath);
            mkdirSync(dirname(outputPath), {recursive: true});
            writeFileSync(outputPath, Buffer.concat([utf8Bom, sourceBytes]));

            return {
                id: sourcePath,
                path: `files/${relativePath}`,
                source_path: sourcePath,
                group: dirname(relativePath) === "." ? "src" : `src/${dirname(relativePath)}`,
                name: relativePath.split("/").at(-1),
            };
        })
        .filter(Boolean)
        .sort((left, right) => left.source_path.localeCompare(right.source_path));

    const bookSources = ["src/book/basics.rs", "src/book/advanced.rs"].map((sourcePath) => {
        const relativePath = sourcePath.replace(/^src\//, "");
        const outputPath = join(outputRoot, "files", relativePath);
        mkdirSync(dirname(outputPath), {recursive: true});
        const sourceBytes = readFileSync(join(repositoryRoot, sourcePath));
        const rawSource = Buffer.concat([utf8Bom, sourceBytes]);
        writeFileSync(outputPath, rawSource);
        // Text fragments require text/plain for raw source documents.
        writeFileSync(`${outputPath}.txt`, rawSource);
        return {path: `files/${relativePath}`, source_path: sourcePath};
    });

    const manifest = {files, book_sources: bookSources};
    writeFileSync(join(outputRoot, "manifest.json"), `${JSON.stringify(manifest, null, 2)}\n`);
    return manifest;
}

function main() {
    const repositoryRoot = resolve(scriptDirectory, "../../..");
    const outputRoot = join(scriptDirectory, "../public/source");
    const manifest = buildSourceCatalog(repositoryRoot, outputRoot);
    console.log(
        `Published ${manifest.files.length} standalone examples and ${manifest.book_sources.length} Rust Book source files to apps/catalog-web/public/source`,
    );
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
    main();
}
