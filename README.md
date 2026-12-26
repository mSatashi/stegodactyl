# 🦖 StegoDactyl

> **LSB steganography** for PNG images and WAV audio, with an interactive web UI.

StegoDactyl hides data in the least-significant bit of image pixels and audio
samples. The visual/audible difference is imperceptible, but the payload is
recoverable by anyone who knows it's there (LSB stego is *not* encryption —
think of it as obfuscation, not secrecy).

## Why it's "bizarre"

- One LSB engine powers **both** PNG pixels and WAV sample bytes.
- Payloads are framed with a magic marker + length prefix, so extraction can
  distinguish a stego carrier from a clean file.
- A browser UI does the whole hide/reveal dance over JSON+base64 — no multipart,
  no server-side temp files.

## Quick start

```bash
# Embed a secret into an image
cargo run --release -- embed --image cover.png --payload secret.txt -o hidden.png

# Recover it
cargo run --release -- extract --image hidden.png

# How much can this carrier hide?
cargo run --release -- capacity --image cover.png

# Same, for 16-bit PCM WAV audio
cargo run --release -- embed --audio in.wav --payload secret.txt -o out.wav
cargo run --release -- extract --audio out.wav

# Interactive web UI
cargo run --release -- serve   # -> http://127.0.0.1:8082
```

## How it works

```
payload -> magic("STGD") || length(u32 BE) || data   (one bit per carrier byte)
```

Each bit overwrites the LSB of one carrier byte (`cover[i] |= 1` or `&= !1`).
Extraction walks the LSB stream, finds the magic, reads the length, then the
payload.

## Security notes

- LSB steganography is **detectable** (statistical tools flag LSB noise) and is
  **not encryption**. Use real crypto (e.g. [DeadVault](../deadvault)) for secrecy.
- Educational/research tooling. Only embed data into media you own.

## License

[MIT](LICENSE)
