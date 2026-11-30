# Shibori（しぼり）

[English](README.md) | 日本語

画像の圧縮とリサイズをする、Rust 製のツールです。引数なしで起動すると GUI、引数を付けるとコマンドラインツールとして動きます。名前は「画像を絞る（圧縮する）」から。コマンド名は `imgc` です。

![Shibori の画面](docs/images/screenshot.png)

## 特徴

- 出力ファイルの拡張子で形式を選べる（JPEG / PNG / WebP / AVIF）
- 長辺の最大ピクセル数を指定してリサイズできる（縦横比は維持、小さい画像は拡大しない）
- 透過画像を JPEG にすると、白背景に合成する
- 同じ形式で変換して元より大きくなった場合は、元ファイルをそのまま使う

## ダウンロード

[Releases](../../releases) から、使っている OS 用のファイルをダウンロードして展開してください。

- Linux：`shibori-<バージョン>-linux-x86_64.tar.gz`
- Windows：`shibori-<バージョン>-windows-x86_64.zip`

リリース前の最新版は、[Actions](../../actions) の実行結果の「Artifacts」からダウンロードできます。

実行ファイルには必要なライブラリと日本語フォントが組み込まれているので、そのまま起動できます。

## ビルドに必要なもの

- Rust（cargo）
- C コンパイラ（Linux: gcc など、Windows: Visual Studio の C++ ビルドツール）：WebP（libwebp）と AVIF の読み込み（dav1d）のビルドに使います
- meson・ninja・nasm・git：dav1d をソースからビルドして組み込むのに使います
  - Ubuntu: `sudo apt install meson ninja-build nasm git`

## ビルド

```bash
cargo build --release
```

初回は dav1d のソースを取得してビルドするので、数分かかります。実行ファイルは `target/release/imgc` にできます。

meson などを用意できない場合は、`cargo build --release --no-default-features` で AVIF の読み込みなしでビルドできます。

## 使い方

```text
imgc <入力> <出力> [最大サイズ] [品質]
```

`[ ]` は省略可能です。

- 最大サイズ：長辺の最大ピクセル数。省略または `0` でリサイズしません
- 品質：1〜100。省略すると 80 です（PNG では使いません）

```bash
# JPEG を WebP に変換
imgc photo.jpg photo.webp

# 長辺 1920px に縮小して AVIF に変換
imgc photo.jpg photo.avif 1920

# PNG を最適化
imgc image.png image_min.png

# リサイズせず、品質 60 で WebP に変換
imgc photo.jpg photo.webp 0 60
```

## 対応形式

### 出力

| 形式 | 圧縮                    | 品質          | 透過         |
| ---- | ----------------------- | ------------- | ------------ |
| JPEG | 非可逆                  | 80            | 白背景に合成 |
| PNG  | 可逆（oxipng で最適化） | -             | 維持         |
| WebP | 非可逆                  | 80            | 維持         |
| AVIF | 非可逆                  | 80（speed 6） | 維持         |

### 入力

JPEG / PNG / WebP / GIF / BMP / TIFF / AVIF など

## 圧縮の目安

4000×3000 の写真（JPEG 1.1MB）を長辺 1920px に縮小した場合：

| 形式 | サイズ | 削減率 |
| ---- | ------ | ------ |
| JPEG | 450KB  | 60%    |
| WebP | 307KB  | 73%    |
| AVIF | 252KB  | 78%    |

AVIF は最も小さくなりますが、変換に数秒かかります。

## ライセンス

GUI の日本語表示に、[Noto Sans JP](https://github.com/notofonts/noto-cjk)（SIL Open Font License 1.1）を実行ファイルに埋め込んで使っています。ライセンス文は [assets/fonts/OFL.txt](assets/fonts/OFL.txt) にあります。
