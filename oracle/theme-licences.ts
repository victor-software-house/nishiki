// The licence of every Shiki theme that `nishiki-themes` bundles, keyed by
// Shiki's theme id and verified at its source repository.
//
// Invariant 2 (AGENTS.md): no copyleft or unlicensed theme enters the crate.
// `oracle/themes.ts` refuses any theme listed in `refusedThemes` or missing
// from `allowedThemes`.

/** A theme whose permissive licence was verified at its source repository. */
export type AllowedTheme = {
  /** The GitHub `owner/repo` that owns the theme. */
  origin: string;
  /** The commit Shiki 4.6.0 pins for this theme. */
  commit: string;
  /** The SPDX licence id. */
  licence: string;
  /** The file in `origin` that states the licence. */
  file: string;
};

/**
 * Permissive Shiki themes that `nishiki-themes` may bundle.
 * Each origin has an entry in `THIRD-PARTY-NOTICES.md` (`tests/it/notices.rs`).
 */
export const allowedThemes: Record<string, AllowedTheme> = {
  andromeeda: {
    origin: "EliverLara/Andromeda",
    commit: "5a7e7059b4e14f4623eb647464570df70992528a",
    licence: "MIT",
    file: "LICENSE.md",
  },
  "ayu-dark": {
    origin: "ayu-theme/vscode-ayu",
    commit: "97f28cd3c392cb12672a25229f33c4dd420f96ea",
    licence: "MIT",
    file: "LICENSE",
  },
  "ayu-light": {
    origin: "ayu-theme/vscode-ayu",
    commit: "97f28cd3c392cb12672a25229f33c4dd420f96ea",
    licence: "MIT",
    file: "LICENSE",
  },
  "ayu-mirage": {
    origin: "ayu-theme/vscode-ayu",
    commit: "97f28cd3c392cb12672a25229f33c4dd420f96ea",
    licence: "MIT",
    file: "LICENSE",
  },
  "catppuccin-frappe": {
    origin: "catppuccin/vscode",
    commit: "befc9e6fc41980f4241408f7049755d47c06ff45",
    licence: "MIT",
    file: "LICENSE",
  },
  "catppuccin-latte": {
    origin: "catppuccin/vscode",
    commit: "befc9e6fc41980f4241408f7049755d47c06ff45",
    licence: "MIT",
    file: "LICENSE",
  },
  "catppuccin-macchiato": {
    origin: "catppuccin/vscode",
    commit: "befc9e6fc41980f4241408f7049755d47c06ff45",
    licence: "MIT",
    file: "LICENSE",
  },
  "catppuccin-mocha": {
    origin: "catppuccin/vscode",
    commit: "befc9e6fc41980f4241408f7049755d47c06ff45",
    licence: "MIT",
    file: "LICENSE",
  },
  "dark-plus": {
    origin: "microsoft/vscode",
    commit: "e061feef09c2a09a59d0a88ab186aa880b3c56c3",
    licence: "MIT",
    file: "LICENSE.txt",
  },
  dracula: {
    origin: "dracula/visual-studio-code",
    commit: "61743d6ea21cde34d9ad1009ec784ffe6f5e457c",
    licence: "MIT",
    file: "LICENSE",
  },
  "dracula-soft": {
    origin: "dracula/visual-studio-code",
    commit: "61743d6ea21cde34d9ad1009ec784ffe6f5e457c",
    licence: "MIT",
    file: "LICENSE",
  },
  "everforest-dark": {
    origin: "sainnhe/everforest-vscode",
    commit: "b039b30727868d77108ec85f0be66e6d80a9bc1f",
    licence: "MIT",
    file: "LICENSE",
  },
  "everforest-light": {
    origin: "sainnhe/everforest-vscode",
    commit: "b039b30727868d77108ec85f0be66e6d80a9bc1f",
    licence: "MIT",
    file: "LICENSE",
  },
  "github-dark": {
    origin: "primer/github-vscode-theme",
    commit: "f7a67d67fc2302a0ec36ddfb7bdd57142f4575e8",
    licence: "MIT",
    file: "LICENSE",
  },
  "github-dark-default": {
    origin: "primer/github-vscode-theme",
    commit: "f7a67d67fc2302a0ec36ddfb7bdd57142f4575e8",
    licence: "MIT",
    file: "LICENSE",
  },
  "github-dark-dimmed": {
    origin: "primer/github-vscode-theme",
    commit: "f7a67d67fc2302a0ec36ddfb7bdd57142f4575e8",
    licence: "MIT",
    file: "LICENSE",
  },
  "github-dark-high-contrast": {
    origin: "primer/github-vscode-theme",
    commit: "f7a67d67fc2302a0ec36ddfb7bdd57142f4575e8",
    licence: "MIT",
    file: "LICENSE",
  },
  "github-light": {
    origin: "primer/github-vscode-theme",
    commit: "f7a67d67fc2302a0ec36ddfb7bdd57142f4575e8",
    licence: "MIT",
    file: "LICENSE",
  },
  "github-light-default": {
    origin: "primer/github-vscode-theme",
    commit: "f7a67d67fc2302a0ec36ddfb7bdd57142f4575e8",
    licence: "MIT",
    file: "LICENSE",
  },
  "github-light-high-contrast": {
    origin: "primer/github-vscode-theme",
    commit: "f7a67d67fc2302a0ec36ddfb7bdd57142f4575e8",
    licence: "MIT",
    file: "LICENSE",
  },
  "gruvbox-dark-hard": {
    origin: "jdinhify/vscode-theme-gruvbox",
    commit: "f0d6e1fc1f325da636b90591eccc45d2f44738fd",
    licence: "MIT",
    file: "LICENSE",
  },
  "gruvbox-dark-medium": {
    origin: "jdinhify/vscode-theme-gruvbox",
    commit: "f0d6e1fc1f325da636b90591eccc45d2f44738fd",
    licence: "MIT",
    file: "LICENSE",
  },
  "gruvbox-dark-soft": {
    origin: "jdinhify/vscode-theme-gruvbox",
    commit: "f0d6e1fc1f325da636b90591eccc45d2f44738fd",
    licence: "MIT",
    file: "LICENSE",
  },
  "gruvbox-light-hard": {
    origin: "jdinhify/vscode-theme-gruvbox",
    commit: "f0d6e1fc1f325da636b90591eccc45d2f44738fd",
    licence: "MIT",
    file: "LICENSE",
  },
  "gruvbox-light-medium": {
    origin: "jdinhify/vscode-theme-gruvbox",
    commit: "f0d6e1fc1f325da636b90591eccc45d2f44738fd",
    licence: "MIT",
    file: "LICENSE",
  },
  "gruvbox-light-soft": {
    origin: "jdinhify/vscode-theme-gruvbox",
    commit: "f0d6e1fc1f325da636b90591eccc45d2f44738fd",
    licence: "MIT",
    file: "LICENSE",
  },
  horizon: {
    origin: "alexandernanberg/horizon-theme-vscode",
    commit: "83c848d0efd5d57ac7c9d868b53ae375d8a27692",
    licence: "MIT",
    file: "LICENSE",
  },
  "horizon-bright": {
    origin: "alexandernanberg/horizon-theme-vscode",
    commit: "83c848d0efd5d57ac7c9d868b53ae375d8a27692",
    licence: "MIT",
    file: "LICENSE",
  },
  houston: {
    origin: "withastro/houston-vscode",
    commit: "d297233be95e3f8fdecc22e4ffa92bb0e7265592",
    licence: "MIT",
    file: "LICENSE",
  },
  "kanagawa-dragon": {
    origin: "metapho-re/kanagawa-vscode-theme",
    commit: "cfc400efbda65f273f50bffd32c65a4077e82fce",
    licence: "MIT",
    file: "LICENSE",
  },
  "kanagawa-lotus": {
    origin: "metapho-re/kanagawa-vscode-theme",
    commit: "cfc400efbda65f273f50bffd32c65a4077e82fce",
    licence: "MIT",
    file: "LICENSE",
  },
  "kanagawa-wave": {
    origin: "metapho-re/kanagawa-vscode-theme",
    commit: "cfc400efbda65f273f50bffd32c65a4077e82fce",
    licence: "MIT",
    file: "LICENSE",
  },
  laserwave: {
    origin: "Jaredk3nt/laserwave",
    commit: "f768285c659425fbb6ec5642085df4902f8a8d92",
    licence: "MIT",
    file: "LICENSE",
  },
  "light-plus": {
    origin: "microsoft/vscode",
    commit: "09fe3fcbc1514bc35742dc4325d05b7d7adfcad2",
    licence: "MIT",
    file: "LICENSE.txt",
  },
  "material-theme": {
    origin: "antfu/vsc-material-theme",
    commit: "f09de7a2970defaed43d8e293b4d3ac4e350e71b",
    licence: "Apache-2.0",
    file: "LICENSE",
  },
  "material-theme-darker": {
    origin: "antfu/vsc-material-theme",
    commit: "f09de7a2970defaed43d8e293b4d3ac4e350e71b",
    licence: "Apache-2.0",
    file: "LICENSE",
  },
  "material-theme-lighter": {
    origin: "antfu/vsc-material-theme",
    commit: "f09de7a2970defaed43d8e293b4d3ac4e350e71b",
    licence: "Apache-2.0",
    file: "LICENSE",
  },
  "material-theme-ocean": {
    origin: "antfu/vsc-material-theme",
    commit: "f09de7a2970defaed43d8e293b4d3ac4e350e71b",
    licence: "Apache-2.0",
    file: "LICENSE",
  },
  "material-theme-palenight": {
    origin: "antfu/vsc-material-theme",
    commit: "f09de7a2970defaed43d8e293b4d3ac4e350e71b",
    licence: "Apache-2.0",
    file: "LICENSE",
  },
  "min-dark": {
    origin: "misolori/min-theme",
    commit: "4641b5d395b9a3506572ec717e80ae8c7cdaae2a",
    licence: "MIT",
    file: "LICENSE",
  },
  "min-light": {
    origin: "misolori/min-theme",
    commit: "4641b5d395b9a3506572ec717e80ae8c7cdaae2a",
    licence: "MIT",
    file: "LICENSE",
  },
  monokai: {
    origin: "microsoft/vscode",
    commit: "e886f3e07de31233c89ecdba812b05bfd07616d7",
    licence: "MIT",
    file: "LICENSE.txt",
  },
  "night-owl": {
    origin: "sdras/night-owl-vscode-theme",
    commit: "d298950d6378c36c027f1387e307ebf3f145fc90",
    licence: "MIT",
    file: "LICENSE.md",
  },
  "night-owl-light": {
    origin: "sdras/night-owl-vscode-theme",
    commit: "d298950d6378c36c027f1387e307ebf3f145fc90",
    licence: "MIT",
    file: "LICENSE.md",
  },
  nord: {
    origin: "arcticicestudio/nord-visual-studio-code",
    commit: "27045851c5154fe2d9b116e7491c596cdcd72275",
    licence: "MIT",
    file: "license",
  },
  "one-dark-pro": {
    origin: "Binaryify/OneDark-Pro",
    commit: "194ac088df050c97ff0dd64f8a6a38221d2971ca",
    licence: "MIT",
    file: "LICENSE.txt",
  },
  "one-light": {
    origin: "akamud/vscode-theme-onelight",
    commit: "f1ff6b87c6379a22b34354bbf64d355cd2adc611",
    licence: "MIT",
    file: "LICENSE",
  },
  plastic: {
    origin: "will-stone/plastic",
    commit: "30eaf248a3ee319c85ddf254dd0cb64a443d1571",
    licence: "MIT",
    file: "LICENSE.md",
  },
  poimandres: {
    origin: "drcmda/poimandres-theme",
    commit: "574213aba50e3a46a95fa86a69025a0fae046a8a",
    licence: "MIT",
    file: "LICENSE",
  },
  red: {
    origin: "microsoft/vscode",
    commit: "e886f3e07de31233c89ecdba812b05bfd07616d7",
    licence: "MIT",
    file: "LICENSE.txt",
  },
  "rose-pine": {
    origin: "rose-pine/vscode",
    commit: "c9c08b4fe4131b8c686631046b8ce9223613fd24",
    licence: "MIT",
    file: "LICENSE",
  },
  "rose-pine-dawn": {
    origin: "rose-pine/vscode",
    commit: "c9c08b4fe4131b8c686631046b8ce9223613fd24",
    licence: "MIT",
    file: "LICENSE",
  },
  "rose-pine-moon": {
    origin: "rose-pine/vscode",
    commit: "c9c08b4fe4131b8c686631046b8ce9223613fd24",
    licence: "MIT",
    file: "LICENSE",
  },
  "slack-dark": {
    origin: "slack-theme/visual-studio-code",
    commit: "28cd093d2aac9bfe0d3b96d468efa73a1d6639c2",
    licence: "MIT",
    file: "License",
  },
  "slack-ochin": {
    origin: "slack-theme/visual-studio-code",
    commit: "572452d0da20d384858b28ad14e110ee5daac411",
    licence: "MIT",
    file: "License",
  },
  "snazzy-light": {
    origin: "loilo/vscode-snazzy-light",
    commit: "516646af7e1a114871698ce9090182c582899c71",
    licence: "MIT",
    file: "LICENSE",
  },
  "solarized-dark": {
    origin: "microsoft/vscode",
    commit: "e886f3e07de31233c89ecdba812b05bfd07616d7",
    licence: "MIT",
    file: "LICENSE.txt",
  },
  "solarized-light": {
    origin: "microsoft/vscode",
    commit: "0132168df99ab8830a1eb158b1a5e8242f3e94ff",
    licence: "MIT",
    file: "LICENSE.txt",
  },
  "synthwave-84": {
    origin: "robb0wen/synthwave-vscode",
    commit: "7eaf45c07650295625e1e5ea73274fc50f9ea3c1",
    licence: "MIT",
    file: "LICENSE",
  },
  "tokyo-night": {
    origin: "enkia/tokyo-night-vscode-theme",
    commit: "da5546bc4163a02a30d6f3ced90d4ef7dfcb8460",
    licence: "MIT",
    file: "LICENSE.txt",
  },
  vesper: {
    origin: "raunofreiberg/vesper",
    commit: "9043f3849b776949445f0cd4990365959cca35a3",
    licence: "MIT",
    file: "LICENSE.md",
  },
  "vitesse-black": {
    origin: "antfu/vscode-theme-vitesse",
    commit: "625a5e6fffd15e440e574f353ae0ba777b41d47f",
    licence: "MIT",
    file: "LICENSE.md",
  },
  "vitesse-dark": {
    origin: "antfu/vscode-theme-vitesse",
    commit: "625a5e6fffd15e440e574f353ae0ba777b41d47f",
    licence: "MIT",
    file: "LICENSE.md",
  },
  "vitesse-light": {
    origin: "antfu/vscode-theme-vitesse",
    commit: "625a5e6fffd15e440e574f353ae0ba777b41d47f",
    licence: "MIT",
    file: "LICENSE.md",
  },
};

/** Themes that must never be bundled, with the reason. */
export const refusedThemes: Record<string, string> = {
  "aurora-x": "marqu3ss/Aurora-X is licensed under GPL-3.0",
};
