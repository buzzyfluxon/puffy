vendor/smooth
=============

The source of the widgets: Smooth, a desktop shell by its own authors
(https://github.com/fursonek/smooth), version 0.6.0, commit
f8599a83c7216d11eca02cb884f4af203839281f, with parts of version 0.7.0, commit
2af463db7d2f336667e2112b9eeb0d518ac9e263 (CHANGES.txt says which).

It is a separate program under the GNU GPL, version 3 (LICENSE), and is built
on its own, with its own Cargo.toml and Cargo.lock. The app starts it and talks
to it through its command line and settings file. No code of it is linked into
the app, which is under the Apache License 2.0. Its crates motion, shapes and
compose are under MIT or Apache-2.0.

Build:  cargo build --release -p smooth-shell    (in this folder)
Result: target/release/smooth.exe, shipped as utility-widgets.exe

What was changed here, and when, is in CHANGES.txt. Left out: the film folder,
the pictures and the workflows. README.upstream.md and CHANGELOG.upstream.md
are the original texts and describe the original program.

Folders without a README.txt of their own belong to the original.
