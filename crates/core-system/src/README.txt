crates/core-system/src/
=======================

Source for core-system: Windows integration helpers such as startup app
enumeration and toggling (registry Run keys, Startup folder, scheduled tasks).

elevated_start.rs  The app's own administrator start at sign-in: a scheduled
                   task running a protected copy in Program Files.
user_process.rs    Starts other programs with the user's ordinary rights, also from the
                   elevated app, by making Explorer their parent.
