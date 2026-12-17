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

- 22 locales are available from the language selector.
  `?lang=en` and `?lang=zh-CN` override the stored selection.
- Language, dark/light mode and the selected official palette are persisted
  under `stkcraft.presentation.v1`. Invalid preferences fall back safely.
- Six official palettes supply all sixteen roles and contextual readable colors.
  Keyboard focus and reduced-motion preferences remain supported.
- Translation changes presentation only. Scientific values, leap-second labels,
  API names, source code and original evidence remain unchanged.
- English scientific contracts are authoritative. Localized technical translations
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

## Locale coverage

The language selector follows the [LEOPNT](https://leopnt.cn/) locale list
observed on 2026-12-18. The supported tags are
`zh-CN`, `zh-TW`, `en`, `ja`, `ko`, `es`, `fr`, `de`, `it`, `pt`, `ru`, `ar`, `fa`, `he`, `hi`, `id`, `nl`, `pl`, `th`, `tr`, `uk`, `vi`.

Use any listed tag in the URL, for example `?lang=ar` or `?lang=zh-TW`.
Arabic, Persian and Hebrew use right-to-left layouts. Code and raw data
retain their original order. Only the selected translation is loaded.
The additional catalogs use machine translation of public interface strings
and OpenCC for Traditional Chinese, with targeted terminology corrections.
Native technical review is pending. No user data is sent for translation.
