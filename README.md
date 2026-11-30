# Shibori

English | [日本語](README.ja.md)

A tool written in Rust for compressing and resizing images. Run it without arguments to open the GUI, or with arguments to use it as a command-line tool. The name comes from the Japanese word *shiboru* ("to squeeze"). The command is `imgc`.

## Features

- Choose the output format by file extension (JPEG / PNG / WebP / AVIF)
- Resize by setting a maximum length for the longer side (keeps the aspect ratio and never upscales smaller images)
- Flattens transparent images onto a white background when converting to JPEG
- When converting to the same format would make the file larger, the original file is kept as-is

## Requirements

- Rust (cargo)
- A C compiler (e.g. gcc), used to build the WebP encoder (libwebp)
- libdav1d, used to read AVIF images (Ubuntu: `sudo apt install libdav1d-dev`)

## Build

```bash
cargo build --release
```

If libdav1d is not available, you can build without AVIF input using `cargo build --release --no-default-features`.

The executable is created at `target/release/imgc`.

## Usage

```text
imgc <input> <output> [max-size] [quality]
```

`[ ]` marks an optional argument.

- max-size: the maximum length of the longer side in pixels. Omit it or pass `0` to skip resizing
- quality: 1–100. Defaults to 80 (not used for PNG)

```bash
# Convert JPEG to WebP
imgc photo.jpg photo.webp

# Resize so the longer side is at most 1920px, then convert to AVIF
imgc photo.jpg photo.avif 1920

# Optimize a PNG
imgc image.png image_min.png

# Convert to WebP at quality 60 without resizing
imgc photo.jpg photo.webp 0 60
```

## Supported formats

### Output

| Format | Compression                    | Quality      | Transparency         |
| ------ | ------------------------------ | ------------ | -------------------- |
| JPEG   | Lossy                          | 80           | Flattened onto white |
| PNG    | Lossless (optimized by oxipng) | -            | Preserved            |
| WebP   | Lossy                          | 80           | Preserved            |
| AVIF   | Lossy                          | 80 (speed 6) | Preserved            |

### Input

JPEG / PNG / WebP / GIF / BMP / TIFF / AVIF and more

## Compression examples

A 4000×3000 photo (1.1MB JPEG) resized so the longer side is 1920px:

| Format | Size  | Reduction |
| ------ | ----- | --------- |
| JPEG   | 450KB | 60%       |
| WebP   | 307KB | 73%       |
| AVIF   | 252KB | 78%       |

AVIF produces the smallest files, but encoding takes a few seconds.

## License

The GUI embeds [Noto Sans JP](https://github.com/notofonts/noto-cjk) (SIL Open Font License 1.1) in the executable to display Japanese text. See [assets/fonts/OFL.txt](assets/fonts/OFL.txt) for the license text.
