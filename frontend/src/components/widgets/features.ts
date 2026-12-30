import { Accessibility, Bluetooth, Brush, Cast, Leaf, Lock, Moon, Pin, Pipette, Scissors, SlidersHorizontal, Sun, Target, Volume2, VolumeX, Wifi } from 'lucide-react';
import type { LucideIcon } from 'lucide-react';

export interface Tool {
  name: string;
  what: string;
  icon: LucideIcon;
  battery?: boolean;
}

export const TOOLS: Tool[] = [
  { name: 'Colour picker', what: 'Takes the colour of any point on the screen and copies it.', icon: Pipette },
  { name: 'Screenshot', what: 'Cuts out a part of the screen. It waits in the pill for you.', icon: Scissors },
  { name: 'Night light', what: 'Warmer colours in the evening. Opens the page of Windows.', icon: Moon },
  { name: 'Dark or light', what: 'Switches the look of the widgets.', icon: Brush },
  { name: 'Quiet', what: 'New notifications wait in the home panel.', icon: VolumeX },
  { name: 'Focus', what: 'Starts a focus session, and ends it.', icon: Target },
  { name: 'Cast', what: 'Shows your screen on a TV or another screen.', icon: Cast },
  { name: 'Accessibility', what: 'Opens the page of Windows.', icon: Accessibility },
  { name: 'Wi-Fi and network', what: 'Networks near you, and connecting to them.', icon: Wifi },
  { name: 'Bluetooth', what: 'On or off, and your devices.', icon: Bluetooth },
  { name: 'Sound', what: 'Volume, and where it plays.', icon: Volume2 },
  { name: 'Volume mixer', what: 'A volume for each app.', icon: SlidersHorizontal },
  { name: 'Brightness', what: 'Also of a monitor, if it allows that.', icon: Sun },
  { name: 'Power mode', what: 'Saves power or gives you all of it.', icon: Leaf, battery: true },
  { name: 'Pin icons', what: 'Which tray icons are on the bar.', icon: Pin },
  { name: 'Lock and power', what: 'Lock, sleep, sign out, restart and shut down.', icon: Lock },
];

export const KEYS: [key: string, what: string][] = [
  ['Win', 'Start and search'],
  ['Win + 1 … 9', 'That app on the bar'],
  ['Win + Shift + 1 … 9', 'A new window of that app'],
  ['Win + A', 'Quick settings'],
  ['Win + N', 'Notifications'],
  ['Win + B', 'Apps in the background'],
  ['Win + V', 'Everything you copied'],
  ['Win + Ctrl + V', 'Sound and the volume mixer'],
  ['Alt + Tab', 'Windows with live previews: as a grid, Flip 3D or Cover flow'],
  ['Ctrl + Enter', 'Opens what you found as administrator'],
];

export const MOUSE: [gesture: string, what: string][] = [
  ['Click the pill', 'Home panel'],
  ['Click the date', 'Quick settings'],
  ['Right-click', 'A menu for what is there, also on the bar itself'],
  ['Wheel over the pill', 'Volume'],
  ['Rest at the middle of the upper edge', 'Motion island, if you switched it on'],
  ['Point at the motion island', 'Opens it; a click on one of its icons opens that one'],
  ['Middle-click an app', 'A new window'],
  ['Right-click a browser', 'Also a new private window'],
  ['Click the search button', 'Find apps, settings, files and the web, or open your browser'],
  ['Middle-click the search button', 'Your browser in a small window'],
  ['Right-click the search button', 'Another browser, or a private window'],
  ['Right-click a process in Task Manager', 'End it, or all it has started'],
  ['Right-click a card on the desktop', 'Arranges the cards, or changes this one'],
  ['Drag a widget', 'Moves it along the bar'],
  ['Drop on the pill', 'Keeps files and texts in the stash'],
];
