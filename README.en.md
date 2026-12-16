# Image Converter

[한국어](README.md) | [English](README.en.md)

Convert images between WebP, JPEG and PNG from the command line. It runs with one `npx` command on macOS, Linux and Windows.

## Usage

```bash
# Convert every image in ./images to WebP, next to each input
npx @philipseo/image-converter ./images

# Convert one file to JPEG at quality 90
npx @philipseo/image-converter ./cat.png -f jpg -q 90

# Convert a folder tree into ./converted, keeping subfolders
npx @philipseo/image-converter ./images -r -o ./converted
```

Without a path, it converts the images in the current directory. The run ends with a summary such as `Done: 12 converted, 1 skipped, 0 failed`.

## Options

| Option            | Description                                                                 | Example                         |
| ----------------- | --------------------------------------------------------------------------- | ------------------------------- |
| `-f, --format`    | Output format: `webp`, `jpg` or `png`; `jpeg` means `jpg` (default: `webp`) | `-f png`                        |
| `-q, --quality`   | 0–100 (default: `80`), see [Quality](#quality)                              | `-q 90`                         |
| `-o, --out-dir`   | Write outputs to this directory (default: next to each input)               | `-o ./converted`                |
| `-r, --recursive` | Also convert images in subdirectories                                       | `-r`                            |
| `-j, --jobs`      | Number of images to convert at once (default: number of CPUs, up to 4)      | `-j 2`                          |
| `-p, --path`      | Same as the positional path                                                 | `-p ./images` or `-p ./cat.jpg` |
| `-h, --help`      | Show usage information                                                      |                                 |
| `-V, --version`   | Show the version                                                            |                                 |

## What it does

- Reads `.jpg`, `.jpeg`, `.png` and `.webp` files, by extension. Files already in the output format are left alone.
- Never overwrites a file. If the output exists, it skips the input. If two inputs would produce the same output (`a.jpg` and `a.png`), it converts the first by path order and skips the others. Skipped inputs are counted as skipped.
- With `-o` and `-r`, outputs keep the input's subfolders: `images/sub/a.jpg` becomes `converted/sub/a.webp`. With `-r`, it does not follow links to directories.
- Rotates JPEG inputs by their EXIF orientation, so photos come out upright.
- Fills transparent areas with white when converting to JPEG, which has no transparency.
- Keeps the color profile (ICC) of JPEG and PNG inputs when it matches the output's colors. It does not copy the color profile of WebP inputs, or other metadata such as EXIF and XMP.
- Exits with code 1 if any file fails, and code 2 for invalid options.

### Quality

| Output | What `-q` sets                                                                 |
| ------ | ------------------------------------------------------------------------------ |
| WebP   | Lossy quality. Higher is better and larger.                                    |
| JPEG   | Quality. Higher is better and larger.                                          |
| PNG    | Compression effort, always lossless: 0–30 fast, 31–80 default, 81–100 smallest |

## Supported platforms

Node.js 22 or later on macOS (Apple silicon and Intel), Linux (x64 and arm64, including Alpine) and Windows (x64). The npm package contains a binary for each of them. 0.1.0 accepts Node.js 18 or later.

## Development

Commits run `rustfmt` on staged Rust files and block staged secrets with [gitleaks](https://github.com/gitleaks/gitleaks). Install [Lefthook](https://lefthook.dev) and gitleaks once per machine, then the hooks once per clone:

```bash
npm install -g lefthook@2.3.1
brew install gitleaks
lefthook install
```

## Release

1. In a pull request, set the new version in `Cargo.toml` and `package.json` and run `cargo check` to update `Cargo.lock`.
2. After merging it, run the **Release** workflow on `main` (`gh workflow run release.yml --ref main`). It builds and tests every platform, publishes to npm, then creates the `v<version>` tag and the GitHub release.
3. If a step fails, re-run the failed jobs of the same run. A re-run skips publishing when npm already has the version from the same commit. To release a different commit, bump the version again.

## License

[MIT](LICENSE)
