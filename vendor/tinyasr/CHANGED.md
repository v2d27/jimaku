tinyasr of https://github.com/dkaraush/tinyasr, commit c2e03f26442ab2e4b9e14c3919a85eede2f86d84 (29 December 2026,
Apache-2.0). Left out: the models, the C header files and the demo for the browser.

Changed: in `src/model.rs`, `code0` may be unused without the C interface. This only takes a warning away.

It is here because the version on crates.io (0.1.0) is older and under another licence, and because the repository holds
more than a gigabyte of models, which every build would download. When crates.io has a version under Apache-2.0, use that.
