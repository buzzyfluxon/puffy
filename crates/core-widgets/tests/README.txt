explorer_glass_live.rs opens a real File Explorer window and checks its glass:
that it follows, hides, and is gone afterwards, even when the widgets are killed.
widgets_live.rs runs the widgets program end to end. It replaces the taskbar, so
both only run on CI, which builds vendor/smooth first.
