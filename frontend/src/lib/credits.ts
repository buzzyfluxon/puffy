export interface Credit {
  project: string;
  by: string;
  url: `https://github.com/${string}`;
  note: string;
  license?: string;
}

export const CREDITS: Credit[] = [
  {
    project: 'Smooth',
    by: 'fursonek',
    url: 'https://github.com/fursonek/smooth',
    note: 'The widgets and their smooth motion. Thank you, fursonek, for making the source public.',
    license: 'GPL-3.0',
  },
  {
    project: 'Win11Debloat',
    by: 'Raphire',
    url: 'https://github.com/Raphire/Win11Debloat',
    note: 'The list of tweaks and apps in Debloat is based on it. Thank you, Raphire.',
    license: 'MIT',
  },
  {
    project: 'winget-pkgs',
    by: 'Microsoft',
    url: 'https://github.com/microsoft/winget-pkgs',
    note: 'The list of versions behind Program updates. Thank you to everyone who keeps it current.',
    license: 'MIT',
  },
  {
    project: 'NvAPIWrapper',
    by: 'falahati',
    url: 'https://github.com/falahati/NvAPIWrapper',
    note: 'Display colours reaches NVIDIA digital vibrance and hue with the numbers and layouts documented there. No code is used. Thank you, falahati.',
    license: 'LGPL-3.0',
  },
  {
    project: 'AMD Display Library',
    by: 'AMD (GPUOpen)',
    url: 'https://github.com/GPUOpen-LibrariesAndSDKs/display-library',
    note: 'Display colours reaches AMD saturation and hue as this SDK describes them. Thank you, AMD.',
    license: 'MIT',
  },
  {
    project: 'Inter',
    by: 'Rasmus Andersson',
    url: 'https://github.com/rsms/inter',
    note: 'Bundled Inter Variable font for crisp macOS-style typography offline.',
    license: 'OFL-1.1',
  },
  {
    project: 'Original idea',
    by: 'phenomenal911',
    url: 'https://github.com/phenomenal911',
    note: 'The concept this app started from. Thank you, phenomenal911.',
  },
];
