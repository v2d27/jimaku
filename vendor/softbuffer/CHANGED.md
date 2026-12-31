softbuffer 0.4.8 from crates.io (MIT or Apache-2.0), without its tests and benchmarks. Two changes, both marked with
"Changed for Jimaku", so that the subtitles can be transparent:

- `src/backends/cg.rs`: macOS uses the transparency of the picture.
- `src/backends/win32.rs`: a layered window on Windows is drawn with `UpdateLayeredWindow`.
