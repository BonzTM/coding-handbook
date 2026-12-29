# Localization

Every text that a player sees is a translation key, also in a game with one language. Adding keys later means a change to every screen.

## Default Approach

### Text In Code

Follow the [official guide](https://docs.godotengine.org/en/stable/tutorials/i18n/internationalizing_games.html).

- Use `tr("LEVEL_5_NAME")`. Pass only known keys. Never pass text from a player or text that you assembled.
- Use `tr_n(singular, plural, count)` for a count, never `if count == 1`. Some languages have more than two plural forms.
- Use named placeholders with `String.format()`, because translators can then change the order. Translate whole sentences. Never join translated parts.
- Give a context when one English text has two meanings: `tr("Close", "Actions")` and `tr("Close", "Distance")`.

### Sources

- Commit a [CSV](https://docs.godotengine.org/en/stable/tutorials/i18n/localization_using_spreadsheets.html), or [PO files](https://docs.godotengine.org/en/stable/tutorials/assets_pipeline/importing_translations.html) for a larger game. The import writes `*.translation` files, which Git ignores.
- The first CSV column is the key. The other headers are locale codes. A header that starts with `_` is a comment.
- For `tr_n()`, add the column `?plural`. Each further plural form is a row without a key. A row `?pluralrule` replaces the built-in rule of a language. For contexts, add the column `?context`. A control does not translate such a key by itself, so the script calls `tr_n()` or `tr()`.

  ```text
  key,?plural,?context,en,de
  COINS,COINS_PLURAL,,%d coin,%d Münze
  ,,,%d coins,%d Münzen
  CLOSE,,Actions,Close,Schließen
  CLOSE,,Distance,Near,Nah
  ```

- Save as UTF-8 without a byte order mark. Excel does not do this by default. Use LibreOffice or Google Sheets.
- Register each generated `.translation` file under Project Settings > Localization > Translations. The import does not do it, and `tr()` then returns the key. In a new clone, the first import reports each registered file as missing, because Git ignores it. `./verify.sh import` allows for that.
- Set the fallback locale. Change the language with `TranslationServer.set_locale()`, and store the choice in the [settings](save-and-load.md).

### Text In Controls

- `Label`, `Button` and similar controls translate their own text. Put the key into the scene, and keep the script free of text.
- Set Auto Translate > Mode to `Disabled` on each control that shows player names, chat, save titles or server messages. Otherwise a player whose name equals a key gets another name.

### Images, Fonts And Direction

- Replace speech, or images with text, for each locale under Localization > Remaps. The code loads the original path.
- Remaps do not work for fonts. Give the fonts of the [project theme](ui-and-theming.md) fallbacks that contain the script of each shipped language.
- For Arabic and Hebrew, Godot mirrors anchors, alignment and order. Override `text_direction`, `language` or `layout_direction` only when the result is wrong, and write down why.
- Emoji and complex scripts need [ICU data in the export](../operations/ci-and-release.md#per-platform-concerns).

### Pseudolocalization

[Pseudolocalization](https://docs.godotengine.org/en/stable/tutorials/i18n/pseudolocalization.html) finds problems before a translation exists. Enable it under Internationalization > Pseudolocalization, or with `TranslationServer.pseudolocalization_enabled`. It is off in every committed `project.godot`.

| Option | Shows |
|---|---|
| `override` | everything that is still readable is a text without a key |
| `replace_with_accents` | untranslated text and missing glyphs |
| `expansion_ratio` 0.3, `double_vowels` | text that does not fit when it grows |
| `fake_bidi` | right-to-left problems |
| `skip_placeholders` | keep it on, so that `%s` survives |

Repair clipped text with containers that grow, not with shorter English. For a real language, start the game with `godot --language <locale>`.

## Verification And Proof

```bash
git ls-files | grep -E '\.translation$'    # prints nothing
grep -n 'translations=' project.godot      # lists each generated file
```

- Each shipped language starts, and no key is visible.
- Walk through every screen with `override`, then with `expansion_ratio` 0.3 and `double_vowels`, then with `fake_bidi`. No English is readable, nothing is clipped, and the layout is mirrored.
- A scene test asserts that each control with text from a player has auto-translation off.
