Utility Uninstaller (utility-uninstaller.exe).

main.rs   starts it, and its copy in the temporary folder that can delete the
          program files, itself included.
rules.rs  what belongs to the app, and what is never touched.
steps.rs  what it does, one step after the other: bring the taskbar, the lock
          screen picture and the monitor colours back, then delete the files.

dialog.rs asks first, and says how it went.
system.rs the calls to Windows for all that.

See docs/utility-uninstaller.md.
