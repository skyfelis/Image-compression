# Image-compression

English | [日本語](README.ja.md)

A command-line tool written in Rust for compressing and resizing images. (A GUI version is planned.)

## Features

- Choose the output format by file extension (JPEG / PNG / WebP / AVIF)
- Resize by setting a maximum length for the longer side (keeps the aspect ratio and never upscales smaller images)
- Flattens transparent images onto a white background when converting to JPEG
- When converting to the same format would make the file larger, the original file is kept as-is

## Requirements

- Rust (cargo)
- A C compiler (e.g. gcc), used to build the WebP encoder (libwebp)

## Build

```bash
cargo build --release
```

The executable is created at `target/release/imgc`.

## Usage

```
imgc <input> <output> [max-size]
```

`[ ]` marks an optional argument. If omitted, the image is not resized.

```bash
# Convert JPEG to WebP
imgc photo.jpg photo.webp

# Resize so the longer side is at most 1920px, then convert to AVIF
imgc photo.jpg photo.avif 1920

# Optimize a PNG
imgc image.png image_min.png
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

JPEG / PNG / WebP / GIF / BMP / TIFF and more (AVIF input is not supported)

## Compression examples

A 4000×3000 photo (1.1MB JPEG) resized so the longer side is 1920px:

| Format | Size  | Reduction |
| ------ | ----- | --------- |
| JPEG   | 450KB | 60%       |
| WebP   | 307KB | 73%       |
| AVIF   | 252KB | 78%       |

AVIF produces the smallest files, but encoding takes a few seconds.
