# Image Converter

A tool to convert image files.

## Usage

```bash
npx @philipseo/image-converter
```

## Options

| Option            | Description                              | Example                         |
| ----------------- | ---------------------------------------- | ------------------------------- |
| `-h, --help`      | Show usage information                   |                                 |
| `-V, --version`   | Show version information                 |                                 |
| `-p, --path`      | Target file or directory (default: `./`) | `-p ./images` or `-p ./cat.jpg` |
| `-f, --format`    | Target extension (default: `webp`)       | `-f png`                        |
| `-q, --quality`   | Target quality (default: `80`)           | `-q 90`                         |
| `-r, --recursive` | Process subdirectories recursively       | `-r`                            |
