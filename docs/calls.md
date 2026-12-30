# Calls in the Motion island

The widgets notice that somebody is calling, show who, and answer or decline where Windows and the calling program
allow it. The code is `vendor/smooth/crates/platform/src/calls.rs`.

**None of this has been tried with a real call yet.** The rules are tested with made-up notifications and buttons.
What each program really sends, and whether its buttons can be pressed, is only known after the checks below.

## How a call is noticed

1. **A notification.** The widgets already read the notifications of Windows. One from a calling program counts when
   it says it is a call (`scenario="incomingCall"`), or has a line only a call has ("Incoming voice call"), or names
   the caller as calling, or has both an accept and a decline button next to words about a call.
2. **A small window of the program** that holds both an accept and a decline button while the program plays a sound.
   A running call and an outgoing call have nothing to accept, so they do not count.

The ringing ends when the notification or window goes, the program starts using the microphone, you answer or
decline, or after 60 seconds.

## Answer and decline

The buttons are pressed through UI Automation, as a screen reader does it. A button is offered only when it is on the
screen right now and there is exactly one that can be meant. A button that would turn the camera on is never used.
If there is no sure button, the green button opens the program and nothing is pressed for you.

A notification that Windows does not show (banners switched off, do not disturb without the call exception) has no
buttons on the screen, so nothing can be pressed there.

## What is known about each program

| Program | Expected way it rings | Answer and decline | Sure |
|---|---|---|---|
| Phone Link | Windows notification with buttons | pressed in the notification | no, to be tried |
| Microsoft Teams | its own small window (default), or a Windows notification if chosen in Teams | pressed in the window or notification | the two styles are documented, the buttons are not |
| Zoom | its own pop-up with Accept and Decline | pressed in the window | no |
| WhatsApp | web notification from its web view, maybe its own pop-up | pressed if the buttons are there, else opens it | no |
| Signal | notification "Incoming voice call..." | opens it | no |
| Discord | a box inside its main window, maybe a notification | only if it sends a notification or a small window of its own; a call shown only inside the main window is **not noticed** | no |
| Telegram | its own call window | pressed only if the window tells UI Automation its buttons | no, may not be noticed |
| Slack (huddles) | invitation inside the window, maybe a notification | only with such a notification | no |
| Skype | retired by Microsoft in May 2025 | as for a notification | not needed |

Calls in a browser tab are not recognised.

The words for calls and buttons are the usual ones in the 16 languages of the widgets. They were not copied from the
programs, so a program may word something differently.

## Cost and privacy

Off: nothing. On: one WinEvent hook for windows being shown. Nothing is loaded into other programs; windows that are
not of call size are dropped after a few cheap questions. UI Automation is used only while something of a calling
program looks like it rings, because it costs Electron programs something. Once a second only during that time.
Nothing is written down or sent, and no files of the calling programs are read.

## To try

With the Motion island on, have somebody call you, once with the program minimised:

1. Phone Link: a phone call. Does the island show the name, and do both buttons work?
2. Teams: with "Notification style" on Teams built-in, then on Windows.
3. Discord: a direct call. Is it noticed at all? Is there a Windows notification or a separate window?
4. WhatsApp, Telegram, Signal, Zoom, Slack: the same.
5. Send a chat message that only says "is calling". Nothing should ring.
6. Let one call ring out, and answer one in the program itself. The island should stop.

If one is not noticed, run this while it rings and keep the output (it prints button names and window classes, no
caller names):

```
cargo test -p smooth-platform dry_run -- --ignored --nocapture
```
