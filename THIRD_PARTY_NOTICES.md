# Third-party notices

## Audio

TeXterity uses Rodio `0.22.2` and its CPAL audio backend for optional native
feedback tones. Rodio is licensed under MIT or Apache-2.0; CPAL is licensed
under Apache-2.0.

## Native renderer and math fonts

TeXterity uses RaTeX `0.1.14` parser, layout, font, renderer, and SVG crates
under the MIT license. The executable embeds `KaTeX_*.ttf` files distributed by
the `ratex-katex-fonts` crate. Those font binaries come from the KaTeX project
and are licensed under the SIL Open Font License 1.1:

> KaTeX font files (KaTeX_*.ttf) are taken from
> <https://github.com/KaTeX/KaTeX>. KaTeX's MIT license applies to its software;
> font licensing follows the OFL below.

## Native interface assets

TeXterity embeds IBM Plex Sans Regular, IBM Plex Sans Medium, and IBM Plex
Mono Regular from IBM Plex `v6.4.2` (commit
`242c4cccd37e87985a5337815c99b960ef13c65c`). Copyright © 2017 IBM Corp.;
"Plex" is a Reserved Font Name. The fonts are licensed under the SIL Open Font
License 1.1. The upstream license is also included at
`crates/tutor_app/assets/fonts/OFL.txt`.

The exact embedded IBM Plex font payloads have these SHA-256 digests:

- `IBMPlexSans-Regular.ttf`:
  `975dcda37d80f038dcd143c22e33ca2d97a0cc5a929aace1c749153b0fe1afa5`
- `IBMPlexSans-Medium.ttf`:
  `331c8639d7598b2cde62a911a71db195e30cb655cd6bdf2e324a7e984955f907`
- `IBMPlexMono-Regular.ttf`:
  `fe11304a5fe956d5744e9b6a246cc83d90425245e75a62230044966ca96a7f50`

TeXterity uses `lucide-icons` `1.28.0`, including its embedded Lucide icon
font, under MIT AND ISC. It uses `egui_extras` `0.36.0` under MIT OR
Apache-2.0 and `resvg` `0.45.1` under MIT OR Apache-2.0 to rasterize the
embedded TeXterity SVG logo without runtime network access.

The egui default fallback-font bundle includes fonts under the SIL Open Font
License 1.1 and Ubuntu Font Licence 1.0. On Windows, egui's clipboard support
also includes Boost Software License 1.0 components. The development-only fuzz
harness uses `libfuzzer-sys` under MIT OR Apache-2.0 together with the NCSA
license; it is not linked into release packages.

## SIL Open Font License 1.1

SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007

### Preamble

The goals of the Open Font License (OFL) are to stimulate worldwide
development of collaborative font projects, to support the font creation
efforts of academic and linguistic communities, and to provide a free and open
framework in which fonts may be shared and improved in partnership with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves. The fonts,
including any derivative works, can be bundled, embedded, redistributed and/or
sold with any software provided that any reserved names are not used by
derivative works. The fonts and derivatives, however, cannot be released under
any other type of license. The requirement for fonts to remain under this
license does not apply to any document created using the fonts or their
derivatives.

### Definitions

"Font Software" refers to the set of files released by the Copyright Holder(s)
under this license and clearly marked as such. This may include source files,
build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the copyright
statement(s).

"Original Version" refers to the collection of Font Software components as
distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting, or
substituting -- in part or in whole -- any of the components of the Original
Version, by changing formats or by porting the Font Software to a new
environment.

"Author" refers to any designer, engineer, programmer, technical writer or
other person who contributed to the Font Software.

### Permission and conditions

Permission is hereby granted, free of charge, to any person obtaining a copy of
the Font Software, to use, study, copy, merge, embed, modify, redistribute, and
sell modified and unmodified copies of the Font Software, subject to the
following conditions:

1. Neither the Font Software nor any of its individual components, in Original
   or Modified Versions, may be sold by itself.
2. Original or Modified Versions of the Font Software may be bundled,
   redistributed and/or sold with any software, provided that each copy
   contains the above copyright notice and this license. These can be included
   either as stand-alone text files, human-readable headers or in the
   appropriate machine-readable metadata fields within text or binary files as
   long as those fields can be easily viewed by the user.
3. No Modified Version of the Font Software may use the Reserved Font Name(s)
   unless explicit written permission is granted by the corresponding
   Copyright Holder. This restriction only applies to the primary font name as
   presented to the users.
4. The name(s) of the Copyright Holder(s) or the Author(s) of the Font Software
   shall not be used to promote, endorse or advertise any Modified Version,
   except to acknowledge the contribution(s) of the Copyright Holder(s) and the
   Author(s) or with their explicit written permission.
5. The Font Software, modified or unmodified, in part or in whole, must be
   distributed entirely under this license, and must not be distributed under
   any other license. The requirement for fonts to remain under this license
   does not apply to any document created using the Font Software.

### Termination

This license becomes null and void if any of the above conditions are not met.

### Disclaimer

THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF COPYRIGHT, PATENT,
TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE COPYRIGHT HOLDER BE LIABLE FOR
ANY CLAIM, DAMAGES OR OTHER LIABILITY, INCLUDING ANY GENERAL, SPECIAL,
INDIRECT, INCIDENTAL, OR CONSEQUENTIAL DAMAGES, WHETHER IN AN ACTION OF
CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF THE USE OR INABILITY TO USE
THE FONT SOFTWARE OR FROM OTHER DEALINGS IN THE FONT SOFTWARE.
