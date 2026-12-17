# Visual identity and localization

The documentation portal in `docs/site` uses official spacelibre VI assets
from version 1.5.34. `docs/site/brand/provenance.json` pins the upstream commit
and SHA-256 values. STKCraft retains its approved albatross mark. Monochrome
spacelibre wordmarks retain their original ink and geometry.

Serve the portal locally:

```sh
python -m http.server 3106 --bind 127.0.0.1 --directory docs/site
```

Open `http://127.0.0.1:3106/`. The documentation workflow publishes the same
static files to <https://spacelibres.github.io/STKCraft-time/> after verification.
Deployment is a separate workflow outcome from crate publication.

## Presentation contract

- English and Simplified Chinese are available from the language selector.
  `?lang=en` and `?lang=zh-CN` override the stored selection.
- Language, dark/light mode and the selected official palette are persisted
  under `stkcraft.presentation.v1`. Invalid preferences fall back safely.
- Six official palettes supply all sixteen roles and contextual readable colors.
  Keyboard focus and reduced-motion preferences remain supported.
- Translation changes presentation only. Scientific values, leap-second labels,
  API names, source code and original evidence remain unchanged.
- English scientific contracts are authoritative. Chinese technical translations
  are explicitly pending native technical review.
- Translation resources may contain non-English text. Code comments, release
  records and scientific contract documents remain English.

## Verification

```sh
node --test docs/site/tests/presentation.test.mjs
python -m unittest discover -s tools/tests -p test_presentation_assets.py -v
```

The checks cover translation completeness, version links, exact numerical text,
palette provenance and SVG hashes. Browser checks additionally cover both themes,
language switching and narrow layouts. Screenshots are retained in
`docs/screenshots/vi`; they are captures of the identified development build.
