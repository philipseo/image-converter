# Image Converter

A tool to convert image files.

## Usage

```bash
npx @philipseo/image-converter ./images
```

Without a path, it converts the images in the current directory. Existing outputs are never overwritten, and the run ends with a summary of converted, skipped and failed files.

With `-o` and `-r`, outputs keep the subdirectory layout of the input, e.g. `images/sub/a.jpg` becomes `out/sub/a.webp`.

## Options

| Option            | Description                                                          | Example                         |
| ----------------- | -------------------------------------------------------------------- | ------------------------------- |
| `-h, --help`      | Show usage information                                               |                                 |
| `-V, --version`   | Show version information                                             |                                 |
| `-p, --path`      | Target file or directory, same as the positional path (default: `./`) | `-p ./images` or `-p ./cat.jpg` |
| `-o, --out-dir`   | Write outputs to this directory (default: next to each input)       | `-o ./converted`                |
| `-f, --format`    | Target extension (default: `webp`)                                   | `-f png`                        |
| `-q, --quality`   | Target quality, 0–100 (default: `80`)                                | `-q 90`                         |
| `-r, --recursive` | Process subdirectories recursively                                   | `-r`                            |
| `-j, --jobs`      | Number of images to convert at once (default: number of CPUs, up to 4) | `-j 2`                          |

## Supported platforms

Node.js 18 or later on macOS (Apple silicon and Intel), Linux (x64 and arm64, including Alpine) and Windows (x64). The npm package contains a binary for each of them.

## Release

1. In a pull request, set the new version in `Cargo.toml` and `package.json` and run `cargo check` to update `Cargo.lock`.
2. After merging it, run the **Release** workflow on `main` (`gh workflow run release.yml --ref main`). It builds and tests every platform, publishes to npm, then creates the `v<version>` tag and the GitHub release.
3. If a step fails, re-run the failed jobs of the same run. A re-run skips publishing when npm already has the version from the same commit. To release a different commit, bump the version again.
