# Original source licence: GPLv2 only, or later?

Question (issue #7): do the source files of lksj/einstein-puzzle say "GPL version 2 or any later version", or GPLv2 only? Which assets in `res/` have their own terms? Could code or assets ever be reused under this repo's GPLv3?

## Short answer

- **Inside the repo itself, the grant is unclear.** `LICENSE` is the unmodified GPL version 2 text. 67 of 68 `.cpp`/`.h` files have no licence header or copyright line. The one exception, `conf.h`, has a copyright line and no grant. No file in the repo says "or any later version".
- **The "or later" wording exists only outside the repo,** in Debian's packaging notes (secondary, a packager's statement): "GNU GPL version 2 or any later version". Upstream probably intended GPL-2.0-or-later, but this repo cannot prove it.
- **Under GPLv3, code reuse is only safe if "or later" holds.** GPLv2-only code cannot be combined into a GPLv3 work. GPLv2-or-later code can.
- **Assets are mixed.** The bitmaps are probably Flowix and Babichev's own work under the same GPL. Three fonts are third-party and not GPL. WAV provenance is undocumented.
- **Recommendation:** keep the map's design-only port. Reusing code or assets needs a primary source for the "or later" grant, which is not available here.

## Evidence

### Upstream repo (primary; local clone of lksj/einstein-puzzle)

| Item | Finding |
|---|---|
| `LICENSE` | Plain GPL "Version 2, June 1991" text. No "or later" statement. |
| Source headers | Of 68 root `*.cpp`/`*.h` files, 67 have no "Copyright" string. None contain "version 2", "any later" or "GNU". `mkres/` and the Makefiles have none either. |
| `conf.h` | Header reads `Configuration file parser / Copyright (c) 2002 Alexander Babichev`. No licence grant. |
| `mkres/main.cpp` | Prints `Copyright (c) 2003-2005 Alexander Babichev`, no licence. |
| `res/messages.txt` | `copyright = "Copyright (c) 2003-2005 Flowix Games"`, shown in the game menu. |
| `README`, `README.md` | Build note only. `README.md` says the project used to live at `games.flowix.com` (now only on web.archive.org) and names no licence. |
| History | First commits are "Initial commit", "Start" and ".gitignore". This is a mirror of a release, not the original VCS history. |

Legal effect: GPLv2 section 9 says that where a program specifies no version, the recipient may choose any version ever published. With no per-file notice, a bare GPLv2 `LICENSE` file is weak evidence for either reading. Treat the repo's own grant as ambiguous.

### Debian packaging (secondary)

From `debian/copyright` of `einstein` 2.0.dfsg.2-10: <https://metadata.ftp-master.debian.org/changelogs//main/e/einstein/einstein_2.0.dfsg.2-10_copyright>. The fetch tool summarised the file instead of returning it verbatim, so the points below are paraphrase.

- Upstream author Alexander Babichev, source `http://games.flowix.com/`. Copyright 2003-2005 Alexander Babichev and Flowix.
- Licence: GNU GPL version 2 or any later version.
- The icon was converted from the Windows package's `.ico`, which is also GPL.
- The package bundles DejaVu Sans (Bitstream Vera licence). The `dfsg` suffix means non-free content was stripped. That this was the Luxi font is my inference.
- The `einstein(6)` manpage also credits Babichev: <https://manpages.debian.org/testing/einstein/einstein.6.en.html>.
- A Rust reimplementation repeats the claim for the bitmaps ("credited to Alexander Babichev / Flowix under GPL-2-or-later"), citing Debian: <https://github.com/cyrilmhansen/einstein-puzzle-rs>. That is derivative evidence, not independent.

Caveat: Debian derived this from the upstream tarball, which may have carried headers the GitHub mirror lacks. That is plausible but unverified. I did not check web.archive.org for the original site's licence statement.

## Assets in `res/` (108 files)

| Asset | Finding |
|---|---|
| `*.bmp` (tiles, hints, buttons, patterns) | No embedded or adjacent attribution. Presumed Flowix or Babichev work under the project licence, per Debian. |
| `nova.ttf` | DS Nova Black. Font name table: `Copyright (c) Nikolay Dubina, 2002. All rights reserved.` plus `It is free!`. Not a GPL grant. Do not reuse. |
| `laudcn2.ttf` | LaudatioC. `Copyright (c) Friedrich Poppl (1982) | Fixed by Viktar Autushka ... 2001. All rights reserved.` No open licence. Do not reuse. |
| `luximb.ttf` | Luxi Mono Bold. `Copyright (c) 2001 by Bigelow & Holmes Inc. Instructions copyright (c) 2001 by URW++`, Luxi a registered trademark of Bigelow & Holmes. Luxi's licence is not free: <https://en.wikipedia.org/wiki/Luxi_fonts>. Do not reuse. |
| `*.wav` (`applause`, `click`, `glasbk2`, `laser`, `whizz`) | No metadata or attribution found. Provenance unknown. Do not reuse. |
| `messages*.txt`, `rules*.txt` | Flowix text with a Russian translation. Covered by the project licence if the grant holds. Not needed for a port. |

## Implications for this repo (GPLv3)

- **Design-only port (current plan):** rules and layout ideas are not copyrightable expression. New code and new art need no upstream permission.
- **Reusing code:** works only if the original is GPL-2.0-or-later. That is supported by Debian's packaging, not by the upstream repo. If it were GPLv2-only, it could not be combined with GPLv3 code.
- **Reusing assets:** only the bitmaps are plausible, with the same uncertainty as the code. The fonts and WAVs are off the table.

## Open items

1. Fetch the Debian orig tarball (`einstein_2.0.dfsg.2.orig.tar.gz`) or a web.archive.org copy of `games.flowix.com`, and check whether the headers there say "or later".
2. If sounds are wanted, record or synthesise new ones.
